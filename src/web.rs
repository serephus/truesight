use crate::ch::ClickHouse;
use crate::hero_data;
use crate::period::Period;
use anyhow::Result;
use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderName, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use clickhouse::Row;
use clickhouse::sql::Identifier;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    future::IntoFuture,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;
use tower_http::{
    compression::CompressionLayer,
    set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer,
    trace::{DefaultOnRequest, DefaultOnResponse, TraceLayer},
};
use tracing::{Level, error, info, warn};

const INDEX_HTML: &str = include_str!("../assets/index.html");
const APP_JS: &str = include_str!("../assets/app.js");
const STYLE_CSS: &str = include_str!("../assets/style.css");
const PAIR_CACHE_TTL: Duration = Duration::from_secs(60);
const HERO_META_CACHE_TTL: Duration = Duration::from_secs(300);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_TRENDING_LIMIT: usize = 5;
const MAX_TRENDING_LIMIT: usize = 50;
const REQUEST_ID_HEADER: &str = "x-request-id";
static REQUEST_ID_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
pub struct AppState {
    pub ch: ClickHouse,
    pub started_at: u32,
    cache: Arc<RwLock<HashMap<Period, CachedPairs>>>,
    meta_cache: Arc<RwLock<Option<CachedHeroMeta>>>,
}

struct CachedPairs {
    at: Instant,
    window_start: u32,
    window_end: u32,
    pairs: Vec<PairRow>,
}

struct CachedHeroMeta {
    at: Instant,
    meta: Arc<HashMap<u16, HeroMeta>>,
}

impl AppState {
    pub fn new(ch: ClickHouse) -> Self {
        Self {
            ch,
            started_at: now(),
            cache: Arc::new(RwLock::new(HashMap::new())),
            meta_cache: Arc::new(RwLock::new(None)),
        }
    }
}

fn next_request_id() -> HeaderValue {
    let sequence = REQUEST_ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    HeaderValue::from_str(&format!("{millis:x}-{sequence:x}"))
        .expect("request ids are valid header values")
}

async fn add_request_id(mut request: Request, next: Next) -> Response {
    let request_id = next_request_id();
    let header_name = HeaderName::from_static(REQUEST_ID_HEADER);
    request
        .headers_mut()
        .insert(header_name.clone(), request_id.clone());
    let mut response = next.run(request).await;
    response.headers_mut().insert(header_name, request_id);
    response
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/static/app.js", get(app_js))
        .route("/static/style.css", get(style_css))
        .route("/api/health", get(health))
        .route("/api/heroes", get(heroes))
        .route("/api/trending", get(trending))
        .route("/api/heroes/{hero_id}", get(hero_detail))
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|request: &Request| {
                    let request_id = request
                        .headers()
                        .get(REQUEST_ID_HEADER)
                        .and_then(|value| value.to_str().ok())
                        .unwrap_or("-");
                    tracing::info_span!(
                        "http",
                        request_id = %request_id,
                        method = %request.method(),
                        path = %request.uri().path(),
                    )
                })
                .on_request(DefaultOnRequest::new().level(Level::TRACE))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' data: https://cdn.cloudflare.steamstatic.com; \
                 style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; \
                 frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
            ),
        ))
        .layer(middleware::from_fn(add_request_id))
        .with_state(state)
}

pub async fn serve(state: AppState, bind: SocketAddr, ct: CancellationToken) -> Result<()> {
    serve_with_timeout(state, bind, ct, SHUTDOWN_TIMEOUT).await
}

async fn serve_with_timeout(
    state: AppState,
    bind: SocketAddr,
    ct: CancellationToken,
    shutdown_timeout: Duration,
) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(bind).await?;
    info!(%bind, "web server listening");
    let shutdown = ct.clone();
    let server = axum::serve(listener, router(state))
        .with_graceful_shutdown(async move { shutdown.cancelled().await })
        .into_future();
    tokio::pin!(server);

    tokio::select! {
        result = &mut server => result?,
        _ = ct.cancelled() => {
            // The timeout starts here, not when the server starts, so a normal
            // long-running server is not killed after SHUTDOWN_TIMEOUT.
            match tokio::time::timeout(shutdown_timeout, &mut server).await {
                Ok(result) => result?,
                Err(_) => warn!("web server shutdown timed out; forcing exit"),
            }
        }
    }
    Ok(())
}

async fn index() -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-cache")], Html(INDEX_HTML))
}

async fn app_js() -> impl IntoResponse {
    (
        [
            (
                header::CONTENT_TYPE,
                "application/javascript; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        APP_JS,
    )
}

async fn style_css() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        STYLE_CSS,
    )
}

#[derive(Deserialize)]
struct PeriodQuery {
    period: Option<String>,
}

#[derive(Deserialize)]
struct HeroQuery {
    period: Option<String>,
    min_games: Option<u64>,
}

#[derive(Deserialize)]
struct TrendingQuery {
    period: Option<String>,
    limit: Option<usize>,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
    uptime_secs: u32,
    last_seq: Option<u64>,
    latest_match_time: u32,
    matches_stored: u64,
    heroes_loaded: u32,
    rankings: HashMap<String, u32>,
}

async fn health(State(state): State<AppState>) -> Result<Json<HealthResponse>, ApiError> {
    let matches_table = state.ch.table("matches");
    let matches: Vec<CountRow> = state
        .ch
        .query_with(
            "SELECT count() AS count, max(start_time) AS latest, max(match_seq_num) AS seq FROM ?",
            |query| query.bind(Identifier(&matches_table)),
        )
        .await
        .map_err(ApiError::internal)?;
    let row = matches.into_iter().next().unwrap_or_default();

    let state_table = state.ch.table("collector_state");
    let seq: Vec<StateValue> = state
        .ch
        .query_with(
            "SELECT value FROM ? WHERE key = ? ORDER BY updated_at DESC LIMIT 1",
            |query| query.bind(Identifier(&state_table)).bind("last_seq"),
        )
        .await
        .map_err(ApiError::internal)?;
    let last_seq = seq
        .first()
        .and_then(|v| v.value.parse::<u64>().ok())
        .or((row.seq > 0).then_some(row.seq));

    let models_table = state.ch.table("rating_models");
    let models: Vec<ModelTime> = state
        .ch
        .query_with(
            "SELECT period, max(computed_at) AS computed_at FROM ? GROUP BY period",
            |query| query.bind(Identifier(&models_table)),
        )
        .await
        .map_err(ApiError::internal)?;
    let rankings = models
        .into_iter()
        .map(|m| (m.period, m.computed_at))
        .collect();

    let heroes_table = state.ch.table("heroes");
    let db_heroes = state
        .ch
        .query_with::<HeroCount, _>("SELECT uniqExact(hero_id) AS heroes FROM ?", |query| {
            query.bind(Identifier(&heroes_table))
        })
        .await
        .map(|rows| rows.first().map(|row| row.heroes).unwrap_or(0))
        .unwrap_or_else(|error| {
            warn!(error = %format!("{error:#}"), "failed to count ClickHouse hero metadata; using hardcoded fallback");
            0
        });
    let heroes_loaded = db_heroes.max(hero_data::HEROES.len() as u64) as u32;

    Ok(Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        uptime_secs: now().saturating_sub(state.started_at),
        last_seq,
        latest_match_time: row.latest,
        matches_stored: row.count,
        heroes_loaded,
        rankings,
    }))
}

#[derive(Deserialize, Default, Row)]
struct CountRow {
    count: u64,
    latest: u32,
    seq: u64,
}

#[derive(Deserialize, Row)]
struct StateValue {
    value: String,
}

#[derive(Deserialize, Row)]
struct ModelTime {
    period: String,
    computed_at: u32,
}

#[derive(Deserialize, Row)]
struct HeroCount {
    heroes: u64,
}

#[derive(Serialize)]
struct HeroesResponse {
    period: &'static str,
    computed_at: u32,
    patch: String,
    window_start: u32,
    window_end: u32,
    matches: u64,
    converged: bool,
    radiant_advantage: f64,
    heroes: Vec<HeroDto>,
}

#[derive(Serialize, Clone)]
struct HeroDto {
    hero_id: u16,
    name: String,
    localized_name: String,
    icon: String,
    icon_url: String,
    primary_attr: String,
    attack_type: String,
    roles: Vec<String>,
    rating: f64,
    rating_se: f64,
    games: u64,
    wins: u64,
    win_rate: f64,
    prev_rating: f64,
    delta: f64,
    rank: u16,
}

#[derive(Deserialize, Row)]
struct RatingRow {
    hero_id: u16,
    rating: f64,
    rating_se: f64,
    games: u64,
    wins: u64,
    win_rate: f64,
    prev_rating: f64,
    delta: f64,
    rank: u16,
}

fn hero_dto(row: RatingRow, meta: Option<&HeroMeta>) -> HeroDto {
    let icon = meta.map(|m| m.icon.clone()).unwrap_or_default();
    let localized_name = meta
        .map(|m| m.localized_name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("#{}", row.hero_id));
    HeroDto {
        hero_id: row.hero_id,
        name: meta.map(|m| m.name.clone()).unwrap_or_default(),
        localized_name,
        icon_url: icon_url(&icon),
        icon,
        primary_attr: meta.map(|m| m.primary_attr.clone()).unwrap_or_default(),
        attack_type: meta.map(|m| m.attack_type.clone()).unwrap_or_default(),
        roles: meta.map(|m| m.roles.clone()).unwrap_or_default(),
        rating: row.rating,
        rating_se: row.rating_se,
        games: row.games,
        wins: row.wins,
        win_rate: row.win_rate,
        prev_rating: row.prev_rating,
        delta: row.delta,
        rank: row.rank,
    }
}

#[derive(Deserialize, Row)]
struct ModelRow {
    computed_at: u32,
    patch: String,
    window_start: u32,
    window_end: u32,
    matches: u64,
    converged: bool,
    radiant_advantage: f64,
}

async fn heroes(
    State(state): State<AppState>,
    Query(query): Query<PeriodQuery>,
) -> Result<Json<HeroesResponse>, ApiError> {
    let period = parse_period(query.period.as_deref())?;
    let Some(model) = latest_model(&state.ch, period)
        .await
        .map_err(ApiError::internal)?
    else {
        return Ok(Json(HeroesResponse {
            period: period.as_str(),
            computed_at: 0,
            patch: String::new(),
            window_start: 0,
            window_end: 0,
            matches: 0,
            converged: false,
            radiant_advantage: 0.0,
            heroes: Vec::new(),
        }));
    };
    let rows = latest_ratings(&state.ch, period, model.computed_at, &model.patch, None)
        .await
        .map_err(ApiError::internal)?;
    let meta = hero_meta(&state).await;
    let heroes = rows
        .into_iter()
        .map(|row| {
            let hero_id = row.hero_id;
            hero_dto(row, meta.get(&hero_id))
        })
        .collect();
    Ok(Json(HeroesResponse {
        period: period.as_str(),
        computed_at: model.computed_at,
        patch: model.patch.clone(),
        window_start: model.window_start,
        window_end: effective_window_end(&model),
        matches: model.matches,
        converged: model.converged,
        radiant_advantage: model.radiant_advantage,
        heroes,
    }))
}

#[derive(Serialize)]
struct TrendingResponse {
    period: &'static str,
    computed_at: u32,
    patch: String,
    window_start: u32,
    window_end: u32,
    heroes: Vec<HeroDto>,
}

async fn trending(
    State(state): State<AppState>,
    Query(query): Query<TrendingQuery>,
) -> Result<Json<TrendingResponse>, ApiError> {
    let period = parse_period(query.period.as_deref())?;
    let limit = query
        .limit
        .unwrap_or(DEFAULT_TRENDING_LIMIT)
        .clamp(1, MAX_TRENDING_LIMIT);
    let Some(model) = latest_model(&state.ch, period)
        .await
        .map_err(ApiError::internal)?
    else {
        return Ok(Json(TrendingResponse {
            period: period.as_str(),
            computed_at: 0,
            patch: String::new(),
            window_start: 0,
            window_end: 0,
            heroes: Vec::new(),
        }));
    };
    let rows = latest_ratings(&state.ch, period, model.computed_at, &model.patch, None)
        .await
        .map_err(ApiError::internal)?;
    let meta = hero_meta(&state).await;
    let heroes = select_trending(rows, limit)
        .into_iter()
        .map(|row| {
            let hero_id = row.hero_id;
            hero_dto(row, meta.get(&hero_id))
        })
        .collect();
    Ok(Json(TrendingResponse {
        period: period.as_str(),
        computed_at: model.computed_at,
        patch: model.patch.clone(),
        window_start: model.window_start,
        window_end: effective_window_end(&model),
        heroes,
    }))
}

#[derive(Serialize)]
struct HeroDetailResponse {
    period: &'static str,
    computed_at: u32,
    window_start: u32,
    window_end: u32,
    hero: HeroDto,
    history: Vec<HistoryPoint>,
    beats: Vec<Counter>,
    loses_to: Vec<Counter>,
}

#[derive(Serialize)]
struct HistoryPoint {
    computed_at: u32,
    rating: f64,
    rating_se: f64,
    games: u64,
    wins: u64,
}

#[derive(Deserialize, Row)]
struct HistoryRow {
    computed_at: u32,
    rating: f64,
    rating_se: f64,
    games: u64,
    wins: u64,
}

#[derive(Serialize, Clone)]
struct Counter {
    hero_id: u16,
    localized_name: String,
    icon: String,
    icon_url: String,
    games: u64,
    wins: u64,
    win_rate: f64,
}

#[derive(Deserialize, Clone, Row)]
struct PairRow {
    hero_lo: u16,
    hero_hi: u16,
    games: u64,
    lo_wins: u64,
}

#[derive(Deserialize, Clone, Row)]
struct HeroMeta {
    hero_id: u16,
    #[serde(default)]
    name: String,
    #[serde(default)]
    localized_name: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    primary_attr: String,
    #[serde(default)]
    attack_type: String,
    #[serde(default)]
    roles: Vec<String>,
}

async fn hero_detail(
    State(state): State<AppState>,
    Path(hero_id): Path<u16>,
    Query(query): Query<HeroQuery>,
) -> Result<Json<HeroDetailResponse>, ApiError> {
    let period = parse_period(query.period.as_deref())?;
    let model = latest_model(&state.ch, period)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("hero has no rating for this period"))?;
    let rows = latest_ratings(
        &state.ch,
        period,
        model.computed_at,
        &model.patch,
        Some(hero_id),
    )
    .await
    .map_err(ApiError::internal)?;
    let meta = hero_meta(&state).await;
    let hero = rows
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::not_found("hero has no rating for this period"))?;
    let computed_at = model.computed_at;
    let window_end = effective_window_end(&model);
    let hero_dto = hero_dto(hero, meta.get(&hero_id));

    let ratings_table = state.ch.table("hero_ratings");
    let history: Vec<HistoryPoint> = state
        .ch
        .query_with::<HistoryRow, _>(
            "SELECT computed_at, rating, rating_se, games, wins
             FROM ?
             WHERE period = ? AND patch = ? AND hero_id = ?
               AND computed_at <= ?
             ORDER BY computed_at DESC LIMIT 168",
            |query| {
                query
                    .bind(Identifier(&ratings_table))
                    .bind(period.as_str())
                    .bind(&model.patch)
                    .bind(hero_id)
                    .bind(computed_at)
            },
        )
        .await
        .map_err(ApiError::internal)?
        .into_iter()
        .map(|row| HistoryPoint {
            computed_at: row.computed_at,
            rating: row.rating,
            rating_se: row.rating_se,
            games: row.games,
            wins: row.wins,
        })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    let min_games = query.min_games.unwrap_or(20).max(1);
    let pairs = pair_rows(&state, period, model.window_start, window_end).await?;
    let mut counters = Vec::new();
    for pair in pairs.iter().filter(|p| p.games >= min_games) {
        let other = if pair.hero_lo == hero_id {
            pair.hero_hi
        } else if pair.hero_hi == hero_id {
            pair.hero_lo
        } else {
            continue;
        };
        let wins = if pair.hero_lo == hero_id {
            pair.lo_wins
        } else {
            pair.games.saturating_sub(pair.lo_wins)
        };
        let meta = meta.get(&other);
        let icon = meta.map(|m| m.icon.clone()).unwrap_or_default();
        counters.push(Counter {
            hero_id: other,
            localized_name: meta
                .map(|m| m.localized_name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("#{other}")),
            icon_url: icon_url(&icon),
            icon,
            games: pair.games,
            wins,
            win_rate: (wins as f64 + 1.0) / (pair.games as f64 + 2.0),
        });
    }

    counters.sort_by(|a, b| {
        b.win_rate
            .partial_cmp(&a.win_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let beats: Vec<Counter> = counters
        .iter()
        .filter(|counter| counter.win_rate > 0.5)
        .take(10)
        .cloned()
        .collect();
    let mut losing: Vec<Counter> = counters
        .iter()
        .filter(|counter| counter.win_rate < 0.5)
        .cloned()
        .collect();
    losing.sort_by(|a, b| {
        a.win_rate
            .partial_cmp(&b.win_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let loses_to: Vec<Counter> = losing.into_iter().take(10).collect();

    Ok(Json(HeroDetailResponse {
        period: period.as_str(),
        computed_at,
        window_start: model.window_start,
        window_end,
        hero: hero_dto,
        history,
        beats,
        loses_to,
    }))
}

fn effective_window_end(model: &ModelRow) -> u32 {
    if model.window_end == 0 {
        model.computed_at
    } else {
        model.window_end
    }
}

/// Picks the heroes with the largest positive rating change versus their
/// previous snapshot. Ties fall back to the higher current rating so the order
/// is deterministic.
fn select_trending(mut rows: Vec<RatingRow>, limit: usize) -> Vec<RatingRow> {
    rows.retain(|row| row.delta > 0.0 && row.delta.is_finite());
    rows.sort_by(|a, b| {
        b.delta
            .total_cmp(&a.delta)
            .then_with(|| b.rating.total_cmp(&a.rating))
    });
    rows.truncate(limit);
    rows
}

async fn latest_ratings(
    ch: &ClickHouse,
    period: Period,
    computed_at: u32,
    patch: &str,
    hero_id: Option<u16>,
) -> Result<Vec<RatingRow>> {
    let table = ch.table("hero_ratings");
    let hero_id = hero_id.unwrap_or(0);
    ch.query_with::<RatingRow, _>(
        "SELECT hero_id, rating, rating_se, games, wins,
                win_rate, prev_rating, delta, rank
         FROM ?
         WHERE period = ? AND patch = ? AND computed_at = ?
           AND (? = 0 OR hero_id = ?)
         ORDER BY rank ASC",
        |query| {
            query
                .bind(Identifier(&table))
                .bind(period.as_str())
                .bind(patch)
                .bind(computed_at)
                .bind(hero_id)
                .bind(hero_id)
        },
    )
    .await
}

async fn latest_model(ch: &ClickHouse, period: Period) -> Result<Option<ModelRow>> {
    let table = ch.table("rating_models");
    let rows: Vec<ModelRow> = ch
        .query_with(
            "SELECT computed_at, patch, window_start, window_end, matches, converged, radiant_advantage
             FROM ? WHERE period = ? ORDER BY computed_at DESC LIMIT 1",
            |query| query.bind(Identifier(&table)).bind(period.as_str()),
        )
        .await?;
    Ok(rows.into_iter().next())
}

async fn pair_rows(
    state: &AppState,
    period: Period,
    window_start: u32,
    window_end: u32,
) -> Result<Vec<PairRow>, ApiError> {
    if let Some(cached) = state.cache.read().await.get(&period)
        && cached.at.elapsed() < PAIR_CACHE_TTL
        && cached.window_start == window_start
        && cached.window_end == window_end
    {
        return Ok(cached.pairs.clone());
    }

    let since_hour = window_start / 3600 * 3600;
    let end_hour = window_end / 3600 * 3600;
    let table = state.ch.table("hero_matchups_hourly");
    let rows: Vec<PairRow> = state
        .ch
        .query_with(
            "SELECT hero_lo, hero_hi,
                    sum(games) AS games,
                    sum(lo_wins) AS lo_wins
             FROM ?
             WHERE hour >= ? AND hour <= ?
             GROUP BY hero_lo, hero_hi",
            |query| {
                query
                    .bind(Identifier(&table))
                    .bind(since_hour)
                    .bind(end_hour)
            },
        )
        .await
        .map_err(ApiError::internal)?;
    state.cache.write().await.insert(
        period,
        CachedPairs {
            at: Instant::now(),
            window_start,
            window_end,
            pairs: rows.clone(),
        },
    );
    Ok(rows)
}

fn icon_url(icon: &str) -> String {
    let slug: String = icon
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '_')
        .collect();
    if slug.is_empty() {
        String::new()
    } else {
        format!(
            "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/{slug}.png"
        )
    }
}

fn fallback_hero_meta() -> HashMap<u16, HeroMeta> {
    hero_data::HEROES
        .iter()
        .map(|hero| {
            (
                hero.id,
                HeroMeta {
                    hero_id: hero.id,
                    name: hero.name.to_owned(),
                    localized_name: hero.localized_name.to_owned(),
                    icon: hero.icon.to_owned(),
                    primary_attr: hero.primary_attr.to_owned(),
                    attack_type: hero.attack_type.to_owned(),
                    roles: hero.roles.iter().map(|role| (*role).to_owned()).collect(),
                },
            )
        })
        .collect()
}

fn merge_hero_meta(map: &mut HashMap<u16, HeroMeta>, row: HeroMeta) {
    if let Some(existing) = map.get_mut(&row.hero_id) {
        if !row.name.is_empty() {
            existing.name = row.name;
        }
        if !row.localized_name.is_empty() {
            existing.localized_name = row.localized_name;
        }
        if !row.icon.is_empty() {
            existing.icon = row.icon;
        }
        if !row.primary_attr.is_empty() {
            existing.primary_attr = row.primary_attr;
        }
        if !row.attack_type.is_empty() {
            existing.attack_type = row.attack_type;
        }
        if !row.roles.is_empty() {
            existing.roles = row.roles;
        }
    } else {
        map.insert(row.hero_id, row);
    }
}

async fn hero_meta(state: &AppState) -> Arc<HashMap<u16, HeroMeta>> {
    if let Some(cached) = state.meta_cache.read().await.as_ref()
        && cached.at.elapsed() < HERO_META_CACHE_TTL
    {
        return cached.meta.clone();
    }

    let mut heroes = fallback_hero_meta();
    let table = state.ch.table("heroes");
    match state
        .ch
        .query_with::<HeroMeta, _>(
            "SELECT hero_id, name, localized_name, icon, primary_attr, attack_type, roles
             FROM ? FINAL",
            |query| query.bind(Identifier(&table)),
        )
        .await
    {
        Ok(rows) => {
            for row in rows {
                merge_hero_meta(&mut heroes, row);
            }
        }
        Err(error) => {
            warn!(error = %format!("{error:#}"), "failed to load hero metadata from ClickHouse; using hardcoded fallback");
        }
    }
    let meta = Arc::new(heroes);
    *state.meta_cache.write().await = Some(CachedHeroMeta {
        at: Instant::now(),
        meta: meta.clone(),
    });
    meta
}

fn parse_period(value: Option<&str>) -> Result<Period, ApiError> {
    let value = value.unwrap_or("day");
    Period::parse(value).ok_or_else(|| ApiError::bad_request("period must be day, week, or month"))
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: String,
    source: Option<anyhow::Error>,
}

impl ApiError {
    fn internal(error: anyhow::Error) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: "internal server error".into(),
            source: Some(error),
        }
    }

    fn bad_request(message: &str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
            source: None,
        }
    }

    fn not_found(message: &str) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
            source: None,
        }
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let Some(source) = &self.source {
            error!(error = %source, "request failed");
        }
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}

fn now() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_icon_slugs() {
        assert_eq!(
            icon_url("antimage"),
            "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/antimage.png"
        );
        assert!(icon_url("bad\"slug").ends_with("/badslug.png"));
        assert!(!icon_url("bad\"slug").contains('"'));
        assert_eq!(icon_url(""), "");
    }

    fn rating_row(hero_id: u16, rating: f64, delta: f64) -> RatingRow {
        RatingRow {
            hero_id,
            rating,
            rating_se: 0.0,
            games: 100,
            wins: 50,
            win_rate: 0.5,
            prev_rating: rating - delta,
            delta,
            rank: 0,
        }
    }

    #[test]
    fn trending_keeps_positive_risers_in_delta_order() {
        let rows = vec![
            rating_row(1, 1600.0, 0.0),
            rating_row(2, 1550.0, 30.0),
            rating_row(3, 1500.0, 50.0),
            rating_row(4, 1500.0, -10.0),
            rating_row(5, 1500.0, f64::NAN),
            rating_row(6, 1510.0, 50.0),
        ];
        let ids: Vec<u16> = select_trending(rows, 10)
            .into_iter()
            .map(|row| row.hero_id)
            .collect();
        assert_eq!(ids, vec![6, 3, 2]);
    }

    #[test]
    fn trending_truncates_to_the_limit() {
        let rows = vec![rating_row(1, 1500.0, 10.0), rating_row(2, 1500.0, 20.0)];
        assert_eq!(select_trending(rows, 1).len(), 1);
    }

    #[test]
    fn trending_is_empty_without_risers() {
        let rows = vec![rating_row(1, 1500.0, 0.0), rating_row(2, 1500.0, -5.0)];
        assert!(select_trending(rows, 5).is_empty());
    }

    #[test]
    fn old_models_fall_back_to_computed_at_as_window_end() {
        let model = ModelRow {
            computed_at: 2_000,
            patch: "7.40".into(),
            window_start: 1_000,
            window_end: 0,
            matches: 10,
            converged: true,
            radiant_advantage: 0.5,
        };
        assert_eq!(effective_window_end(&model), 2_000);
    }

    fn test_state() -> AppState {
        AppState::new(
            ClickHouse::new(
                "http://127.0.0.1:1",
                "test",
                "",
                "",
                Duration::from_millis(100),
            )
            .unwrap(),
        )
    }

    async fn response_request_id(app: Router) -> String {
        use tower::ServiceExt;

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        response
            .headers()
            .get(REQUEST_ID_HEADER)
            .expect("missing x-request-id response header")
            .to_str()
            .unwrap()
            .to_owned()
    }

    #[tokio::test]
    async fn requests_get_unique_ids_and_echo_them() {
        let app = router(test_state());
        let first = response_request_id(app.clone()).await;
        let second = response_request_id(app).await;
        assert!(!first.is_empty());
        assert_ne!(first, second);
    }

    #[derive(Clone)]
    struct TestWriter(Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for TestWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for TestWriter {
        type Writer = TestWriter;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    static LOG_BUFFER: std::sync::LazyLock<Arc<std::sync::Mutex<Vec<u8>>>> =
        std::sync::LazyLock::new(|| Arc::new(std::sync::Mutex::new(Vec::new())));
    static LOG_INIT: std::sync::Once = std::sync::Once::new();

    fn init_log_capture() {
        LOG_INIT.call_once(|| {
            let subscriber = tracing_subscriber::fmt()
                .with_writer(TestWriter(LOG_BUFFER.clone()))
                .with_ansi(false)
                .with_max_level(Level::INFO)
                .finish();
            let _ = tracing::subscriber::set_global_default(subscriber);
        });
    }

    #[tokio::test]
    async fn access_log_includes_request_id_and_status() {
        use tower::ServiceExt;

        init_log_capture();
        LOG_BUFFER.lock().unwrap().clear();

        let response = router(test_state())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let request_id = response
            .headers()
            .get(REQUEST_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let logs = String::from_utf8(LOG_BUFFER.lock().unwrap().clone()).unwrap();
        let line = logs
            .lines()
            .find(|line| line.contains(&format!("request_id={request_id}")))
            .unwrap_or_else(|| panic!("access log is missing the request id: {logs}"));

        assert!(
            line.contains("status=200"),
            "access log is missing the status: {line}"
        );
        assert!(
            line.contains("path=/"),
            "access log is missing the path: {line}"
        );
    }

    #[tokio::test]
    async fn server_lifetime_is_not_limited_by_the_shutdown_timeout() {
        let ct = CancellationToken::new();
        let handle = tokio::spawn(serve_with_timeout(
            test_state(),
            "127.0.0.1:0".parse().unwrap(),
            ct.clone(),
            Duration::from_millis(50),
        ));

        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !handle.is_finished(),
            "web server exited before shutdown was requested"
        );

        ct.cancel();
        let result = tokio::time::timeout(Duration::from_secs(2), handle)
            .await
            .expect("web server did not stop after cancellation")
            .expect("web server task panicked");
        assert!(result.is_ok());
    }
}
