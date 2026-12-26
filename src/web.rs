use crate::hero_assets;
use crate::hero_data;
use crate::model::{HistoryPoint, HourlyGameStats, ModelRecord, RatingRecord, SnapshotRecord};
use crate::period::RatingPeriod;
use crate::rating::ELO_SCALE;
use crate::storage::{PairTotal, Store, SynergyTotal};
use anyhow::Result;
use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderName, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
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
const EDGE_PRIOR_GAMES: f64 = 20.0;
const EDGE_FDR: f64 = 0.05;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(15);
const MODE_SERIES_LIMIT: usize = 5;
const REQUEST_ID_HEADER: &str = "x-request-id";
static REQUEST_ID_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub started_at: u32,
    cache: Arc<RwLock<HashMap<RatingPeriod, CachedPairs>>>,
    graph_cache: Arc<RwLock<HashMap<RatingPeriod, CachedGraph>>>,
    meta_cache: Arc<RwLock<Option<CachedHeroMeta>>>,
}

struct CachedPairs {
    at: Instant,
    window_start: u32,
    window_end: u32,
    pairs: Vec<PairTotal>,
}

struct CachedGraph {
    at: Instant,
    window_start: u32,
    window_end: u32,
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
}

struct CachedHeroMeta {
    at: Instant,
    meta: Arc<HashMap<u16, HeroMeta>>,
}

impl AppState {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            started_at: now(),
            cache: Arc::new(RwLock::new(HashMap::new())),
            graph_cache: Arc::new(RwLock::new(HashMap::new())),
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
        .route("/hero-icons/{file}", get(hero_icon))
        .route("/hero-portraits/{file}", get(hero_portrait))
        .route("/api/health", get(health))
        .route("/api/heroes", get(heroes))
        .route("/api/graph", get(graph))
        .route("/api/stats", get(game_stats))
        .route("/api/stats/heroes/{hero_id}", get(stats_hero))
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

async fn hero_icon(Path(file): Path<String>) -> Response {
    serve_hero_asset(&file, "icons", hero_assets::hero_icon)
}

async fn hero_portrait(Path(file): Path<String>) -> Response {
    serve_hero_asset(&file, "", hero_assets::hero_portrait)
}

fn serve_hero_asset(
    file: &str,
    remote_subdir: &str,
    lookup: fn(&str) -> Option<&'static [u8]>,
) -> Response {
    let Some(slug) = file.strip_suffix(".png") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if slug.is_empty()
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(bytes) = lookup(slug) {
        return (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "public, max-age=86400"),
            ],
            bytes,
        )
            .into_response();
    }
    let prefix = if remote_subdir.is_empty() {
        String::new()
    } else {
        format!("{remote_subdir}/")
    };
    Redirect::temporary(&format!(
        "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/{prefix}{slug}.png"
    ))
    .into_response()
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
struct GraphQuery {
    period: Option<String>,
    min_games: Option<u64>,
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
    let stats = state.store.load_stats().map_err(ApiError::internal)?;
    let last_seq = state.store.load_cursor().map_err(ApiError::internal)?;
    let rankings = state.store.snapshot_times().map_err(ApiError::internal)?;
    let db_heroes = state.store.hero_count().unwrap_or_else(|error| {
        warn!(
            error = %format!("{error:#}"),
            "failed to count stored hero metadata; using hardcoded fallback"
        );
        0
    });
    let heroes_loaded = db_heroes.max(hero_data::HEROES.len() as u64) as u32;

    Ok(Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        uptime_secs: now().saturating_sub(state.started_at),
        last_seq,
        latest_match_time: stats.latest_match_time,
        matches_stored: stats.matches_stored,
        heroes_loaded,
        rankings,
    }))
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

fn hero_dto(row: RatingRecord, meta: Option<&HeroMeta>) -> HeroDto {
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

fn load_snapshot(
    state: &AppState,
    period: RatingPeriod,
) -> Result<Option<SnapshotRecord>, ApiError> {
    state
        .store
        .load_snapshot(period)
        .map_err(ApiError::internal)
}

async fn heroes(
    State(state): State<AppState>,
    Query(query): Query<PeriodQuery>,
) -> Result<Json<HeroesResponse>, ApiError> {
    let period = parse_period(query.period.as_deref())?;
    let Some(snapshot) = load_snapshot(&state, period)? else {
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
    let model = snapshot.model;
    let meta = hero_meta(&state).await;
    let heroes = snapshot
        .ratings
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

#[derive(Serialize, Clone)]
struct GraphNode {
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
    delta: f64,
    rank: u16,
    games: u64,
    wins: u64,
    win_rate: f64,
    pick_rate: f64,
}

#[derive(Serialize, Clone)]
struct GraphEdge {
    kind: &'static str,
    a: u16,
    b: u16,
    games: u64,
    observed: f64,
    expected: f64,
    lift: f64,
    confidence: f64,
    z: f64,
    p_value: f64,
    significant: bool,
}

#[derive(Serialize)]
struct GraphResponse {
    period: &'static str,
    computed_at: u32,
    window_start: u32,
    window_end: u32,
    min_games: u64,
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
}

async fn graph(
    State(state): State<AppState>,
    Query(query): Query<GraphQuery>,
) -> Result<Json<GraphResponse>, ApiError> {
    let period = parse_period(query.period.as_deref())?;
    let min_games = query.min_games.unwrap_or(100).max(1);
    let Some(snapshot) = load_snapshot(&state, period)? else {
        return Ok(Json(GraphResponse {
            period: period.as_str(),
            computed_at: 0,
            window_start: 0,
            window_end: 0,
            min_games,
            nodes: Vec::new(),
            edges: Vec::new(),
        }));
    };
    let model = snapshot.model;
    let computed_at = model.computed_at;
    let window_start = model.window_start;
    let window_end = effective_window_end(&model);

    if let Some(cached) = state.graph_cache.read().await.get(&period)
        && cached.at.elapsed() < PAIR_CACHE_TTL
        && cached.window_start == window_start
        && cached.window_end == window_end
    {
        let mut edges: Vec<GraphEdge> = cached
            .edges
            .iter()
            .filter(|edge| edge.games >= min_games)
            .cloned()
            .collect();
        mark_significant(&mut edges, EDGE_FDR);
        return Ok(Json(GraphResponse {
            period: period.as_str(),
            computed_at,
            window_start,
            window_end,
            min_games,
            nodes: cached.nodes.clone(),
            edges,
        }));
    }

    let meta = hero_meta(&state).await;
    let since_hour = window_start / 3600 * 3600;
    let end_hour = window_end / 3600 * 3600;
    let hero_rows = state
        .store
        .ranked_hero_stats_range(since_hour, end_hour)
        .map_err(ApiError::internal)?;
    let mut pick_counts: HashMap<u16, u64> = HashMap::new();
    let mut total_picks = 0u64;
    for (_, hero_id, counts) in hero_rows {
        let entry = pick_counts.entry(hero_id).or_default();
        *entry = entry.saturating_add(counts.games);
        total_picks = total_picks.saturating_add(counts.games);
    }

    let pairs = pair_rows(&state, period, window_start, window_end).await?;
    let synergy = state
        .store
        .synergy_totals(since_hour, end_hour)
        .map_err(ApiError::internal)?;

    let ratings: HashMap<u16, f64> = snapshot
        .ratings
        .iter()
        .map(|row| (row.hero_id, row.rating))
        .collect();
    let win_rates: HashMap<u16, f64> = snapshot
        .ratings
        .iter()
        .map(|row| (row.hero_id, row.win_rate))
        .collect();
    let nodes: Vec<GraphNode> = snapshot
        .ratings
        .iter()
        .map(|row| {
            let hero = meta.get(&row.hero_id);
            let icon = hero.map(|m| m.icon.clone()).unwrap_or_default();
            let localized_name = hero
                .map(|m| m.localized_name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("#{}", row.hero_id));
            GraphNode {
                hero_id: row.hero_id,
                name: hero.map(|m| m.name.clone()).unwrap_or_default(),
                localized_name,
                icon_url: icon_url(&icon),
                icon,
                primary_attr: hero.map(|m| m.primary_attr.clone()).unwrap_or_default(),
                attack_type: hero.map(|m| m.attack_type.clone()).unwrap_or_default(),
                roles: hero.map(|m| m.roles.clone()).unwrap_or_default(),
                rating: row.rating,
                rating_se: row.rating_se,
                delta: row.delta,
                rank: row.rank,
                games: row.games,
                wins: row.wins,
                win_rate: row.win_rate,
                pick_rate: if total_picks > 0 {
                    pick_counts.get(&row.hero_id).copied().unwrap_or(0) as f64 / total_picks as f64
                } else {
                    0.0
                },
            }
        })
        .collect();
    let edges = build_graph_edges(&ratings, &win_rates, &pairs, &synergy, EDGE_PRIOR_GAMES);

    state.graph_cache.write().await.insert(
        period,
        CachedGraph {
            at: Instant::now(),
            window_start,
            window_end,
            nodes: nodes.clone(),
            edges: edges.clone(),
        },
    );

    let mut response_edges: Vec<GraphEdge> = edges
        .into_iter()
        .filter(|edge| edge.games >= min_games)
        .collect();
    mark_significant(&mut response_edges, EDGE_FDR);

    Ok(Json(GraphResponse {
        period: period.as_str(),
        computed_at,
        window_start,
        window_end,
        min_games,
        nodes,
        edges: response_edges,
    }))
}

fn build_graph_edges(
    ratings: &HashMap<u16, f64>,
    win_rates: &HashMap<u16, f64>,
    pairs: &[PairTotal],
    synergy: &[SynergyTotal],
    prior: f64,
) -> Vec<GraphEdge> {
    let mut edges = Vec::new();
    for pair in pairs {
        let (Some(&rating_a), Some(&rating_b)) =
            (ratings.get(&pair.hero_lo), ratings.get(&pair.hero_hi))
        else {
            continue;
        };
        if pair.games == 0 {
            continue;
        }
        let expected = clamp_probability(logistic((rating_a - rating_b) / ELO_SCALE));
        let wins = pair.lo_wins.min(pair.games);
        let observed = wins as f64 / pair.games as f64;
        let z = edge_z(wins, pair.games, expected);
        edges.push(GraphEdge {
            kind: "against",
            a: pair.hero_lo,
            b: pair.hero_hi,
            games: pair.games,
            observed,
            expected,
            lift: shrunk_lift(wins, pair.games, expected, prior),
            confidence: edge_confidence(pair.games, prior),
            z,
            p_value: normal_two_sided_p(z),
            significant: false,
        });
    }
    for row in synergy {
        let (Some(&wr_a), Some(&wr_b)) = (win_rates.get(&row.hero_lo), win_rates.get(&row.hero_hi))
        else {
            continue;
        };
        if row.games == 0 {
            continue;
        }
        let expected = clamp_probability(logistic(
            (logit(clamp_probability(wr_a)) + logit(clamp_probability(wr_b))) / 2.0,
        ));
        let wins = row.wins.min(row.games);
        let observed = wins as f64 / row.games as f64;
        let z = edge_z(wins, row.games, expected);
        edges.push(GraphEdge {
            kind: "with",
            a: row.hero_lo,
            b: row.hero_hi,
            games: row.games,
            observed,
            expected,
            lift: shrunk_lift(wins, row.games, expected, prior),
            confidence: edge_confidence(row.games, prior),
            z,
            p_value: normal_two_sided_p(z),
            significant: false,
        });
    }
    edges.sort_by(|a, b| {
        a.kind
            .cmp(b.kind)
            .then_with(|| a.a.cmp(&b.a))
            .then_with(|| a.b.cmp(&b.b))
    });
    edges
}

fn logistic(value: f64) -> f64 {
    1.0 / (1.0 + (-value).exp())
}

fn logit(probability: f64) -> f64 {
    let probability = clamp_probability(probability);
    (probability / (1.0 - probability)).ln()
}

fn clamp_probability(probability: f64) -> f64 {
    probability.clamp(0.01, 0.99)
}

fn shrunk_lift(wins: u64, games: u64, expected: f64, prior: f64) -> f64 {
    if games == 0 {
        return 0.0;
    }
    let expected = clamp_probability(expected);
    let posterior = (wins as f64 + prior * expected) / (games as f64 + prior);
    logit(posterior) - logit(expected)
}

fn edge_confidence(games: u64, prior: f64) -> f64 {
    games as f64 / (games as f64 + prior)
}

fn edge_z(wins: u64, games: u64, expected: f64) -> f64 {
    if games == 0 {
        return 0.0;
    }
    let expected = clamp_probability(expected);
    let standard_error = (expected * (1.0 - expected) / games as f64).sqrt();
    if standard_error <= f64::EPSILON {
        0.0
    } else {
        (wins as f64 / games as f64 - expected) / standard_error
    }
}

/// Two-sided normal-approximation p-value using the Abramowitz–Stegun erfc
/// approximation (max error ~1.5e-7).
fn normal_two_sided_p(z: f64) -> f64 {
    let x = z.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let polynomial = (1.061405429 * t - 1.453152027) * t + 1.421413741;
    let polynomial = polynomial * t - 0.284496736;
    let polynomial = (polynomial * t + 0.254829592) * t;
    (polynomial * (-x * x).exp()).clamp(0.0, 1.0)
}

/// Benjamini–Hochberg step-up procedure at false discovery rate `fdr`.
fn mark_significant(edges: &mut [GraphEdge], fdr: f64) {
    for edge in edges.iter_mut() {
        edge.significant = false;
    }
    let count = edges.len();
    if count == 0 {
        return;
    }
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by(|&a, &b| edges[a].p_value.total_cmp(&edges[b].p_value));
    let mut cutoff = None;
    for (rank, &index) in order.iter().enumerate() {
        if edges[index].p_value <= fdr * (rank + 1) as f64 / count as f64 {
            cutoff = Some(rank);
        }
    }
    if let Some(last) = cutoff {
        for &index in &order[..=last] {
            edges[index].significant = true;
        }
    }
}

#[derive(Serialize)]
struct GameStatsResponse {
    period: &'static str,
    interval: &'static str,
    window_start: u32,
    window_end: u32,
    total_games: u64,
    ranked_ap_matches: u64,
    average_duration_secs: Option<f64>,
    buckets: Vec<GameStatsBucket>,
    game_modes: Vec<GameModeShare>,
    mode_series: Vec<GameModeSeries>,
    heroes: Vec<HeroGameStats>,
}

#[derive(Serialize)]
struct GameStatsBucket {
    start: u32,
    total_games: u64,
    ranked_ap_matches: u64,
    average_duration_secs: Option<f64>,
}

#[derive(Serialize)]
struct GameModeShare {
    lobby_type: u8,
    game_mode: u8,
    games: u64,
    share: f64,
}

#[derive(Serialize)]
struct GameModeSeries {
    lobby_type: u8,
    game_mode: u8,
    games: u64,
    share: f64,
    values: Vec<f64>,
}

#[derive(Serialize)]
struct HeroGameStats {
    hero_id: u16,
    name: String,
    localized_name: String,
    icon: String,
    icon_url: String,
    picks: u64,
    wins: u64,
    pick_rate: f64,
    win_rate: f64,
}

#[derive(Serialize)]
struct HeroStatsResponse {
    period: &'static str,
    interval: &'static str,
    hero_id: u16,
    window_start: u32,
    window_end: u32,
    buckets: Vec<HeroStatsBucket>,
}

#[derive(Serialize)]
struct HeroStatsBucket {
    start: u32,
    picks: u64,
    pick_rate: f64,
    wins: u64,
    win_rate: Option<f64>,
}

struct StatsWindow {
    window_start: u32,
    window_end: u32,
    interval_secs: u32,
    query_since_hour: u32,
    query_end_hour: u32,
}

fn parse_stats_period(value: Option<&str>) -> Result<RatingPeriod, ApiError> {
    let period = parse_period(value)?;
    match period {
        RatingPeriod::Day | RatingPeriod::Month => Ok(period),
        RatingPeriod::Week => Err(ApiError::bad_request("period must be day or month")),
    }
}

fn stats_window(anchor: u32, period: RatingPeriod) -> Option<StatsWindow> {
    let interval_secs = match period {
        RatingPeriod::Month => 86_400,
        _ => 3_600,
    };
    // Only expose buckets whose full interval has elapsed by `anchor`.
    // The bucket starting at `window_end` is still in progress, so the
    // complete-bucket window ends at the last aligned boundary <= anchor.
    let window_end = bucket_key(anchor, interval_secs);
    if anchor == 0 || window_end == 0 {
        return None;
    }
    let window_start = window_end.saturating_sub(period.seconds());
    let query_since_hour = window_start / 3600 * 3600;
    let query_end_hour = window_end.saturating_sub(3600);
    Some(StatsWindow {
        window_start,
        window_end,
        interval_secs,
        query_since_hour,
        query_end_hour,
    })
}

fn stats_interval_label(period: RatingPeriod) -> &'static str {
    match period {
        RatingPeriod::Month => "day",
        _ => "hour",
    }
}

fn bucket_key(timestamp: u32, interval_secs: u32) -> u32 {
    timestamp / interval_secs * interval_secs
}

fn bucket_starts(start: u32, end_exclusive: u32, interval_secs: u32) -> Vec<u32> {
    let mut starts = Vec::new();
    if start >= end_exclusive || interval_secs == 0 {
        return starts;
    }
    let mut start = start;
    while start < end_exclusive {
        starts.push(start);
        start = start.saturating_add(interval_secs);
    }
    starts
}

async fn game_stats(
    State(state): State<AppState>,
    Query(query): Query<PeriodQuery>,
) -> Result<Json<GameStatsResponse>, ApiError> {
    let period = parse_stats_period(query.period.as_deref())?;
    let collector = state.store.load_stats().map_err(ApiError::internal)?;
    let Some(window) = stats_window(collector.latest_match_time, period) else {
        return Ok(Json(GameStatsResponse {
            period: period.as_str(),
            interval: stats_interval_label(period),
            window_start: 0,
            window_end: 0,
            total_games: 0,
            ranked_ap_matches: 0,
            average_duration_secs: None,
            buckets: Vec::new(),
            game_modes: Vec::new(),
            mode_series: Vec::new(),
            heroes: Vec::new(),
        }));
    };

    let starts = bucket_starts(window.window_start, window.window_end, window.interval_secs);
    let mut summaries: HashMap<u32, HourlyGameStats> = HashMap::new();
    for (hour, stats) in state
        .store
        .game_stats_range(window.query_since_hour, window.query_end_hour)
        .map_err(ApiError::internal)?
    {
        let key = bucket_key(hour, window.interval_secs);
        summaries.entry(key).or_default().add(stats);
    }
    let mode_rows = state
        .store
        .game_modes_range(window.query_since_hour, window.query_end_hour)
        .map_err(ApiError::internal)?;
    let hero_rows = state
        .store
        .ranked_hero_stats_range(window.query_since_hour, window.query_end_hour)
        .map_err(ApiError::internal)?;

    let mut total_games = 0u64;
    let mut ranked_ap_matches = 0u64;
    let mut ranked_ap_duration = 0u64;
    let mut bucket_points = Vec::with_capacity(starts.len());
    for start in &starts {
        let stats = summaries.get(start).copied().unwrap_or_default();
        total_games = total_games.saturating_add(stats.all_matches);
        ranked_ap_matches = ranked_ap_matches.saturating_add(stats.ranked_ap_matches);
        ranked_ap_duration = ranked_ap_duration.saturating_add(stats.ranked_ap_duration_secs);
        bucket_points.push(GameStatsBucket {
            start: *start,
            total_games: stats.all_matches,
            ranked_ap_matches: stats.ranked_ap_matches,
            average_duration_secs: (stats.ranked_ap_matches > 0)
                .then_some(stats.ranked_ap_duration_secs as f64 / stats.ranked_ap_matches as f64),
        });
    }

    let mut mode_totals: HashMap<(u8, u8), u64> = HashMap::new();
    let mut mode_buckets: HashMap<(u8, u8), HashMap<u32, u64>> = HashMap::new();
    for (hour, lobby_type, game_mode, games) in mode_rows {
        let key = (lobby_type, game_mode);
        let total = mode_totals.entry(key).or_default();
        *total = total.saturating_add(games);
        let bucket = bucket_key(hour, window.interval_secs);
        let buckets = mode_buckets.entry(key).or_default();
        let value = buckets.entry(bucket).or_default();
        *value = value.saturating_add(games);
    }
    let mut game_modes: Vec<GameModeShare> = mode_totals
        .iter()
        .map(|(&(lobby_type, game_mode), &games)| GameModeShare {
            lobby_type,
            game_mode,
            games,
            share: if total_games > 0 {
                games as f64 / total_games as f64
            } else {
                0.0
            },
        })
        .collect();
    game_modes.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then_with(|| (a.lobby_type, a.game_mode).cmp(&(b.lobby_type, b.game_mode)))
    });
    let mode_series = game_modes
        .iter()
        .take(MODE_SERIES_LIMIT)
        .map(|mode| {
            let key = (mode.lobby_type, mode.game_mode);
            let values = bucket_points
                .iter()
                .map(|point| {
                    if point.total_games == 0 {
                        0.0
                    } else {
                        let games = mode_buckets
                            .get(&key)
                            .and_then(|buckets| buckets.get(&point.start))
                            .copied()
                            .unwrap_or(0);
                        games as f64 / point.total_games as f64
                    }
                })
                .collect();
            GameModeSeries {
                lobby_type: mode.lobby_type,
                game_mode: mode.game_mode,
                games: mode.games,
                share: mode.share,
                values,
            }
        })
        .collect();

    let mut hero_totals: HashMap<u16, (u64, u64)> = HashMap::new();
    for (_, hero_id, counts) in hero_rows {
        let entry = hero_totals.entry(hero_id).or_default();
        entry.0 = entry.0.saturating_add(counts.games);
        entry.1 = entry.1.saturating_add(counts.wins);
    }
    let total_picks: u64 = hero_totals.values().map(|(picks, _)| *picks).sum();
    let meta = hero_meta(&state).await;
    let mut heroes: Vec<HeroGameStats> = hero_totals
        .into_iter()
        .map(|(hero_id, (picks, wins))| {
            let hero = meta.get(&hero_id);
            let icon = hero.map(|m| m.icon.clone()).unwrap_or_default();
            let localized_name = hero
                .map(|m| m.localized_name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("#{hero_id}"));
            HeroGameStats {
                hero_id,
                name: hero.map(|m| m.name.clone()).unwrap_or_default(),
                localized_name,
                icon_url: icon_url(&icon),
                icon,
                picks,
                wins,
                pick_rate: if total_picks > 0 {
                    picks as f64 / total_picks as f64
                } else {
                    0.0
                },
                win_rate: if picks > 0 {
                    wins as f64 / picks as f64
                } else {
                    0.0
                },
            }
        })
        .collect();
    heroes.sort_by(|a, b| {
        b.picks
            .cmp(&a.picks)
            .then_with(|| a.hero_id.cmp(&b.hero_id))
    });

    Ok(Json(GameStatsResponse {
        period: period.as_str(),
        interval: stats_interval_label(period),
        window_start: window.window_start,
        window_end: window.window_end,
        total_games,
        ranked_ap_matches,
        average_duration_secs: (ranked_ap_matches > 0)
            .then_some(ranked_ap_duration as f64 / ranked_ap_matches as f64),
        buckets: bucket_points,
        game_modes,
        mode_series,
        heroes,
    }))
}

async fn stats_hero(
    State(state): State<AppState>,
    Path(hero_id): Path<u16>,
    Query(query): Query<PeriodQuery>,
) -> Result<Json<HeroStatsResponse>, ApiError> {
    let period = parse_stats_period(query.period.as_deref())?;
    let collector = state.store.load_stats().map_err(ApiError::internal)?;
    let Some(window) = stats_window(collector.latest_match_time, period) else {
        return Ok(Json(HeroStatsResponse {
            period: period.as_str(),
            interval: stats_interval_label(period),
            hero_id,
            window_start: 0,
            window_end: 0,
            buckets: Vec::new(),
        }));
    };

    let starts = bucket_starts(window.window_start, window.window_end, window.interval_secs);
    let mut summaries: HashMap<u32, u64> = HashMap::new();
    for (hour, stats) in state
        .store
        .game_stats_range(window.query_since_hour, window.query_end_hour)
        .map_err(ApiError::internal)?
    {
        let key = bucket_key(hour, window.interval_secs);
        let entry = summaries.entry(key).or_default();
        *entry = entry.saturating_add(stats.ranked_ap_hero_picks);
    }
    let hero_rows = state
        .store
        .ranked_hero_stats_range(window.query_since_hour, window.query_end_hour)
        .map_err(ApiError::internal)?;
    let mut counts: HashMap<u32, (u64, u64)> = HashMap::new();
    for (hour, row_hero_id, row_counts) in hero_rows {
        if row_hero_id != hero_id {
            continue;
        }
        let key = bucket_key(hour, window.interval_secs);
        let entry = counts.entry(key).or_default();
        entry.0 = entry.0.saturating_add(row_counts.games);
        entry.1 = entry.1.saturating_add(row_counts.wins);
    }

    let points = starts
        .into_iter()
        .map(|start| {
            let (picks, wins) = counts.get(&start).copied().unwrap_or_default();
            let total_picks = summaries.get(&start).copied().unwrap_or(0);
            HeroStatsBucket {
                start,
                picks,
                pick_rate: if total_picks > 0 {
                    picks as f64 / total_picks as f64
                } else {
                    0.0
                },
                wins,
                win_rate: (picks > 0).then_some(wins as f64 / picks as f64),
            }
        })
        .collect();

    Ok(Json(HeroStatsResponse {
        period: period.as_str(),
        interval: stats_interval_label(period),
        hero_id,
        window_start: window.window_start,
        window_end: window.window_end,
        buckets: points,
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

#[derive(Clone)]
struct HeroMeta {
    hero_id: u16,
    name: String,
    localized_name: String,
    icon: String,
    primary_attr: String,
    attack_type: String,
    roles: Vec<String>,
}

async fn hero_detail(
    State(state): State<AppState>,
    Path(hero_id): Path<u16>,
    Query(query): Query<HeroQuery>,
) -> Result<Json<HeroDetailResponse>, ApiError> {
    let period = parse_period(query.period.as_deref())?;
    let snapshot = load_snapshot(&state, period)?
        .ok_or_else(|| ApiError::not_found("hero has no rating for this period"))?;
    let model = snapshot.model;
    let meta = hero_meta(&state).await;
    let hero = snapshot
        .ratings
        .into_iter()
        .find(|row| row.hero_id == hero_id)
        .ok_or_else(|| ApiError::not_found("hero has no rating for this period"))?;
    let computed_at = model.computed_at;
    let window_end = effective_window_end(&model);
    let hero_dto = hero_dto(hero, meta.get(&hero_id));

    let history = state
        .store
        .load_history(period, &model.patch, hero_id, computed_at, 168)
        .map_err(ApiError::internal)?;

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

fn effective_window_end(model: &ModelRecord) -> u32 {
    if model.window_end == 0 {
        model.computed_at
    } else {
        model.window_end
    }
}

async fn pair_rows(
    state: &AppState,
    period: RatingPeriod,
    window_start: u32,
    window_end: u32,
) -> Result<Vec<PairTotal>, ApiError> {
    if let Some(cached) = state.cache.read().await.get(&period)
        && cached.at.elapsed() < PAIR_CACHE_TTL
        && cached.window_start == window_start
        && cached.window_end == window_end
    {
        return Ok(cached.pairs.clone());
    }

    let since_hour = window_start / 3600 * 3600;
    let end_hour = window_end / 3600 * 3600;
    let rows = state
        .store
        .pair_totals(since_hour, end_hour)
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
    match state.store.load_heroes() {
        Ok(rows) => {
            for (hero_id, row) in rows {
                merge_hero_meta(
                    &mut heroes,
                    HeroMeta {
                        hero_id,
                        name: row.name,
                        localized_name: row.localized_name,
                        icon: row.icon,
                        primary_attr: row.primary_attr,
                        attack_type: row.attack_type,
                        roles: row.roles,
                    },
                );
            }
        }
        Err(error) => {
            warn!(
                error = %format!("{error:#}"),
                "failed to load hero metadata from redb; using hardcoded fallback"
            );
        }
    }
    let meta = Arc::new(heroes);
    *state.meta_cache.write().await = Some(CachedHeroMeta {
        at: Instant::now(),
        meta: meta.clone(),
    });
    meta
}

fn parse_period(value: Option<&str>) -> Result<RatingPeriod, ApiError> {
    let value = value.unwrap_or("day");
    RatingPeriod::parse(value)
        .ok_or_else(|| ApiError::bad_request("period must be day, week, or month"))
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

    #[test]
    fn game_stats_periods_and_buckets_follow_interval() {
        assert!(parse_stats_period(Some("week")).is_err());
        assert!(parse_stats_period(Some("day")).is_ok());
        assert!(parse_stats_period(Some("month")).is_ok());

        let anchor = 1_800_001_800;
        let day = stats_window(anchor, RatingPeriod::Day).unwrap();
        assert_eq!(day.interval_secs, 3_600);
        assert_eq!(day.window_end, anchor / 3_600 * 3_600);
        let day_starts = bucket_starts(day.window_start, day.window_end, day.interval_secs);
        assert_eq!(day_starts.len(), 24);
        assert!(
            day_starts
                .iter()
                .all(|start| start + day.interval_secs <= day.window_end)
        );

        let month = stats_window(anchor, RatingPeriod::Month).unwrap();
        assert_eq!(month.interval_secs, 86_400);
        assert_eq!(month.window_end, anchor / 86_400 * 86_400);
        let month_starts = bucket_starts(month.window_start, month.window_end, month.interval_secs);
        assert_eq!(month_starts.len(), 30);
        assert!(month_starts.iter().all(|start| start % 86_400 == 0));
        assert!(
            month_starts
                .iter()
                .all(|start| start + month.interval_secs <= month.window_end)
        );
    }

    #[test]
    fn graph_edge_lift_is_shrunk_and_signed() {
        assert!(shrunk_lift(50, 100, 0.5, 20.0).abs() < 1e-12);
        assert!(shrunk_lift(60, 100, 0.5, 20.0) > 0.0);
        assert!(shrunk_lift(40, 100, 0.5, 20.0) < 0.0);
        let small = shrunk_lift(6, 10, 0.5, 20.0);
        let large = shrunk_lift(600, 1000, 0.5, 20.0);
        assert!(large > small);
        assert!((edge_confidence(80, 20.0) - 0.8).abs() < 1e-12);
    }

    #[test]
    fn graph_significance_controls_false_discovery_rate() {
        assert!((normal_two_sided_p(0.0) - 1.0).abs() < 1e-6);
        assert!((normal_two_sided_p(1.959964) - 0.05).abs() < 1e-4);
        assert!((normal_two_sided_p(3.0) - 0.0027).abs() < 1e-4);

        let edge = |p_value: f64| GraphEdge {
            kind: "with",
            a: 1,
            b: 2,
            games: 100,
            observed: 0.5,
            expected: 0.5,
            lift: 0.0,
            confidence: 0.8,
            z: 0.0,
            p_value,
            significant: false,
        };
        let mut edges = vec![edge(0.001), edge(0.01), edge(0.02), edge(0.5)];
        mark_significant(&mut edges, 0.05);
        assert_eq!(
            edges
                .iter()
                .map(|edge| edge.significant)
                .collect::<Vec<_>>(),
            vec![true, true, true, false]
        );
    }

    #[test]
    fn graph_edges_compare_against_rating_expectation() {
        let ratings = HashMap::from([(1u16, 1600.0), (2u16, 1400.0)]);
        let win_rates = HashMap::from([(1u16, 0.6), (2u16, 0.4)]);
        let pairs = vec![
            PairTotal {
                hero_lo: 1,
                hero_hi: 2,
                games: 100,
                lo_wins: 65,
            },
            PairTotal {
                hero_lo: 2,
                hero_hi: 3,
                games: 100,
                lo_wins: 50,
            },
        ];
        let synergy = vec![SynergyTotal {
            hero_lo: 1,
            hero_hi: 2,
            games: 100,
            wins: 60,
        }];
        let edges = build_graph_edges(&ratings, &win_rates, &pairs, &synergy, 20.0);
        assert_eq!(edges.len(), 2);
        let against = edges.iter().find(|e| e.kind == "against").unwrap();
        assert_eq!((against.a, against.b), (1, 2));
        assert!(against.expected > 0.7);
        assert!(against.lift < 0.0);
        let with = edges.iter().find(|e| e.kind == "with").unwrap();
        assert_eq!((with.a, with.b), (1, 2));
        assert!((with.expected - 0.5).abs() < 1e-9);
        assert!(with.lift > 0.0);
    }

    #[tokio::test]
    async fn graph_endpoint_returns_nodes_and_relationship_edges() {
        use tower::ServiceExt;

        let store = Store::in_memory().unwrap();
        let mut players = Vec::new();
        for slot in 0..5u8 {
            players.push(serde_json::json!({
                "player_slot": slot,
                "hero_id": slot + 1,
                "leaver_status": 0,
            }));
        }
        for slot in 0..5u8 {
            players.push(serde_json::json!({
                "player_slot": 128 + slot,
                "hero_id": slot + 6,
                "leaver_status": 0,
            }));
        }
        let value = serde_json::json!({
            "match_id": 1,
            "match_seq_num": 2,
            "start_time": 1_700_000_000u32,
            "duration": 2400,
            "lobby_type": 7,
            "game_mode": 22,
            "radiant_win": true,
            "players": players,
        });
        let game = crate::model::Match::from_value(&value).unwrap();
        let hour = game.hour();
        store.store_games(&[game], 1, hour + 10).unwrap();
        let rating = |hero_id: u16, rating: f64, win_rate: f64| RatingRecord {
            hero_id,
            rating,
            rating_se: 10.0,
            games: 10,
            wins: (10.0 * win_rate).round() as u64,
            win_rate,
            prev_rating: rating,
            delta: 0.0,
            rank: 1,
        };
        let snapshot = SnapshotRecord {
            model: ModelRecord {
                computed_at: hour + 60,
                patch: "7.40".into(),
                window_start: hour,
                window_end: hour + 60,
                matches: 1,
                heroes: 3,
                radiant_advantage: 0.0,
                iterations: 1,
                converged: true,
                log_likelihood: 0.0,
                lambda: 1.0,
            },
            ratings: vec![
                rating(1, 1600.0, 0.65),
                rating(2, 1550.0, 0.55),
                rating(6, 1400.0, 0.35),
            ],
        };
        store.save_snapshot(RatingPeriod::Day, &snapshot).unwrap();

        let response = router(AppState::new(store))
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/graph?period=day&min_games=1")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let nodes = payload["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 3);
        assert!(
            nodes
                .iter()
                .all(|node| node["pick_rate"].as_f64().unwrap() > 0.0)
        );
        let edges = payload["edges"].as_array().unwrap();
        assert!(edges.iter().any(|edge| {
            edge["kind"] == "with" && edge["a"] == 1 && edge["b"] == 2 && edge["games"] == 1
        }));
        assert!(edges.iter().any(|edge| {
            edge["kind"] == "against" && edge["a"] == 1 && edge["b"] == 6 && edge["games"] == 1
        }));
        assert!(edges.iter().all(|edge| edge["significant"] == false));
        assert!(
            edges
                .iter()
                .all(|edge| edge["z"].is_number() && edge["p_value"].is_number())
        );
    }

    #[test]
    fn old_models_fall_back_to_computed_at_as_window_end() {
        let model = ModelRecord {
            computed_at: 2_000,
            patch: "7.40".into(),
            window_start: 1_000,
            window_end: 0,
            matches: 10,
            heroes: 1,
            radiant_advantage: 0.5,
            iterations: 1,
            converged: true,
            log_likelihood: 0.0,
            lambda: 1.0,
        };
        assert_eq!(effective_window_end(&model), 2_000);
    }

    fn test_state() -> AppState {
        AppState::new(Store::in_memory().unwrap())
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
    async fn hero_assets_are_served_locally_with_cdn_fallback() {
        use tower::ServiceExt;

        let app = router(test_state());
        let icon_response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/hero-icons/antimage.png")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(icon_response.status(), StatusCode::OK);
        assert_eq!(
            icon_response.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/png"
        );
        assert!(
            !axum::body::to_bytes(icon_response.into_body(), usize::MAX)
                .await
                .unwrap()
                .is_empty()
        );

        let portrait_response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/hero-portraits/antimage.png")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(portrait_response.status(), StatusCode::OK);

        let fallback_response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/hero-icons/future_hero.png")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(fallback_response.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(
            fallback_response.headers().get(header::LOCATION).unwrap(),
            "https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/icons/future_hero.png"
        );

        let invalid_response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/hero-icons/bad!slug.png")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalid_response.status(), StatusCode::NOT_FOUND);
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
