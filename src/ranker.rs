use crate::config::RankerConfig;
use crate::model::{ModelRecord, RatingRecord, SnapshotRecord, TrendingRecord};
use crate::period::RatingPeriod;
use crate::rating::{self, FitOptions, HeroCounts, PairCounts};
use crate::storage::Store;
use anyhow::Result;
use std::cmp::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

const LN_2: f64 = std::f64::consts::LN_2;
const MAX_TRENDING_HEROES: usize = 50;

pub async fn run(
    store: Store,
    cfg: RankerConfig,
    snapshot_retention_days: u32,
    aggregate_retention_days: u32,
    ct: CancellationToken,
) -> Result<()> {
    let mut interval = tokio::time::interval(cfg.interval.max(Duration::from_secs(5)));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let prune_enabled = snapshot_retention_days > 0 || aggregate_retention_days > 0;
    let mut last_prune_day = prune_enabled.then(|| u64::from(now() / 86_400));

    loop {
        tokio::select! {
            _ = ct.cancelled() => break,
            _ = interval.tick() => {
                let now_secs = now();
                if prune_enabled {
                    let day = u64::from(now_secs / 86_400);
                    if last_prune_day != Some(day) {
                        prune(&store, snapshot_retention_days, aggregate_retention_days);
                        last_prune_day = Some(day);
                    }
                }
                match latest_match_time(&store) {
                    Ok(Some(anchor)) => {
                        for period in RatingPeriod::ALL {
                            if let Err(error) = rank_period(&store, &cfg, period, anchor) {
                                warn!(error = %format!("{error:#}"), period = period.as_str(), "ranking failed");
                            }
                        }
                    }
                    Ok(None) => info!("no collected matches yet, skipping ranking"),
                    Err(error) => warn!(error = %format!("{error:#}"), "failed to determine ranking anchor"),
                }
            }
        }
    }
    info!("ranker stopped");
    Ok(())
}

fn prune(store: &Store, snapshot_retention_days: u32, aggregate_retention_days: u32) {
    if snapshot_retention_days > 0 {
        match store.prune_history(snapshot_retention_days) {
            Ok(removed) => {
                if removed > 0 {
                    info!(removed, "pruned old rating history");
                }
            }
            Err(error) => warn!(
                error = %format!("{error:#}"),
                "failed to prune old rating history"
            ),
        }
    }
    if aggregate_retention_days > 0 {
        match store.prune_aggregates(aggregate_retention_days) {
            Ok(removed) => {
                if removed > 0 {
                    info!(removed, "pruned old hourly aggregates");
                }
            }
            Err(error) => warn!(
                error = %format!("{error:#}"),
                "failed to prune old hourly aggregates"
            ),
        }
    }
}

fn rank_period(store: &Store, cfg: &RankerConfig, period: RatingPeriod, anchor: u32) -> Result<()> {
    let now = now().max(anchor);
    let Some((window_start, window_end)) =
        window_bounds(period, anchor, cfg.patch.as_ref().map(|patch| patch.start))
    else {
        info!(
            period = period.as_str(),
            anchor, "no complete window yet, skipping ranking"
        );
        return Ok(());
    };

    let patch = cfg
        .patch
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let previous_snapshot = store.load_snapshot(period)?;
    let latest_ingest = latest_ingest_time(store)?;
    if let Some(previous) = previous_snapshot.as_ref().map(|snapshot| &snapshot.model)
        && snapshot_is_current(previous, &patch, window_start, window_end, latest_ingest)
    {
        info!(
            period = period.as_str(),
            computed_at = previous.computed_at,
            window_start,
            window_end,
            "ratings are already current, skipping fit"
        );
        return Ok(());
    }

    let since_hour = window_start / 3600 * 3600;
    let end_hour = window_end / 3600 * 3600;
    let half_life_hours = (period.seconds() as f64 / 2.0) / 3600.0;
    let pairs = store.weighted_pairs(since_hour, end_hour, |hour| {
        (-LN_2 * (window_end as f64 - hour as f64) / 3600.0 / half_life_hours).exp()
    })?;
    let heroes = store.hero_totals(since_hour, end_hour)?;
    if pairs.is_empty() || heroes.is_empty() {
        info!(period = period.as_str(), "not enough data for ranking yet");
        return Ok(());
    }

    let pair_counts: Vec<PairCounts> = pairs
        .iter()
        .filter(|p| p.games > 0.0)
        .map(|p| PairCounts {
            lo: p.hero_lo,
            hi: p.hero_hi,
            games: p.games,
            lo_wins: p.lo_wins,
            lo_radiant_games: p.lo_radiant_games,
            lo_radiant_wins: p.lo_radiant_wins,
        })
        .collect();
    let hero_counts: Vec<HeroCounts> = heroes
        .iter()
        .map(|h| HeroCounts {
            hero_id: h.hero_id,
            games: h.games,
            wins: h.wins.min(h.games),
        })
        .collect();

    let options = FitOptions {
        lambda: cfg.lambda,
        gamma_prior: 1.0,
        max_iterations: 50,
    };
    let fit = rating::fit(&pair_counts, &hero_counts, options);
    if fit.ratings.is_empty() {
        info!(period = period.as_str(), "fit produced no ratings");
        return Ok(());
    }

    let last_computed_at = previous_snapshot
        .as_ref()
        .map(|snapshot| snapshot.model.computed_at)
        .unwrap_or(0);
    let computed_at = now.max(last_computed_at.saturating_add(1));

    let mut rated: Vec<_> = fit
        .ratings
        .into_iter()
        .filter(|rating| rating.games >= cfg.min_games)
        .collect();
    rated.sort_by(|a, b| b.rating.partial_cmp(&a.rating).unwrap_or(Ordering::Equal));

    let previous_ratings: &[RatingRecord] = match previous_snapshot.as_ref() {
        Some(snapshot)
            if snapshot.model.patch == patch && snapshot.model.computed_at < computed_at =>
        {
            &snapshot.ratings
        }
        _ => &[],
    };

    let rows: Vec<RatingRecord> = rated
        .iter()
        .enumerate()
        .map(|(index, rating)| {
            let previous = previous_ratings
                .iter()
                .find(|p| p.hero_id == rating.hero_id)
                .map(|p| p.rating)
                .unwrap_or(rating.rating);
            RatingRecord {
                hero_id: rating.hero_id,
                rating: rating.rating,
                rating_se: rating.rating_se,
                games: rating.games,
                wins: rating.wins,
                win_rate: rating.win_rate,
                prev_rating: previous,
                delta: rating.rating - previous,
                rank: (index + 1).min(u16::MAX as usize) as u16,
            }
        })
        .collect();

    let total_matches = (heroes.iter().map(|h| h.games).sum::<u64>() as f64 / 10.0).round() as u64;
    let model = ModelRecord {
        computed_at,
        patch,
        window_start,
        window_end,
        matches: total_matches,
        heroes: rows.len() as u32,
        radiant_advantage: fit.radiant_advantage,
        iterations: fit.iterations.min(u8::MAX as usize) as u8,
        converged: fit.converged,
        log_likelihood: fit.log_likelihood,
        lambda: options.lambda,
    };
    let snapshot = SnapshotRecord {
        model,
        ratings: rows,
    };
    let previous_trending = store.load_trending(period)?;
    let trending = trending_due(
        previous_trending.as_ref(),
        &snapshot.model.patch,
        computed_at,
        period,
    )
    .then(|| TrendingRecord {
        updated_at: computed_at,
        patch: snapshot.model.patch.clone(),
        window_start,
        window_end,
        heroes: select_trending(&snapshot.ratings, MAX_TRENDING_HEROES),
    });
    let trending_updated = trending.is_some();
    let trending_count = trending.as_ref().map_or(0, |t| t.heroes.len());
    let hero_count = snapshot.ratings.len();
    store.save_snapshot(period, &snapshot, trending.as_ref())?;

    if trending_updated {
        info!(
            period = period.as_str(),
            computed_at,
            heroes = trending_count,
            "updated trending heroes"
        );
    }

    if !fit.converged {
        warn!(
            period = period.as_str(),
            iterations = fit.iterations,
            "rating fit did not fully converge"
        );
    }
    info!(
        period = period.as_str(),
        computed_at,
        window_start,
        window_end,
        matches = total_matches,
        heroes = hero_count,
        radiant_advantage = fit.radiant_advantage,
        iterations = fit.iterations,
        converged = fit.converged,
        "computed hero ratings"
    );
    Ok(())
}

/// A period's trending list is refreshed at most once per period. A patch
/// change invalidates it immediately so the new patch does not inherit the
/// previous patch's trending heroes.
fn trending_due(
    previous: Option<&TrendingRecord>,
    patch: &str,
    computed_at: u32,
    period: RatingPeriod,
) -> bool {
    match previous {
        None => true,
        Some(previous) => {
            previous.patch != patch
                || computed_at >= previous.updated_at.saturating_add(period.seconds())
        }
    }
}

/// Picks the heroes with the largest positive rating change versus their
/// previous snapshot. Ties fall back to the higher current rating so the order
/// is deterministic.
fn select_trending(rows: &[RatingRecord], limit: usize) -> Vec<RatingRecord> {
    let mut rows: Vec<RatingRecord> = rows
        .iter()
        .filter(|row| row.delta > 0.0 && row.delta.is_finite())
        .cloned()
        .collect();
    rows.sort_by(|a, b| {
        b.delta
            .total_cmp(&a.delta)
            .then_with(|| b.rating.total_cmp(&a.rating))
    });
    rows.truncate(limit);
    rows
}

fn window_bounds(
    period: RatingPeriod,
    anchor: u32,
    patch_start: Option<u32>,
) -> Option<(u32, u32)> {
    if anchor == 0 {
        return None;
    }
    let mut start = anchor.saturating_sub(period.seconds());
    if let Some(patch_start) = patch_start {
        start = start.max(patch_start);
    }
    if start >= anchor {
        None
    } else {
        Some((start, anchor))
    }
}

fn latest_match_time(store: &Store) -> Result<Option<u32>> {
    let stats = store.load_stats()?;
    Ok((stats.latest_match_time > 0).then_some(stats.latest_match_time))
}

fn latest_ingest_time(store: &Store) -> Result<Option<u32>> {
    let stats = store.load_stats()?;
    Ok((stats.latest_ingest_time > 0).then_some(stats.latest_ingest_time))
}

fn snapshot_is_current(
    previous: &ModelRecord,
    patch: &str,
    window_start: u32,
    window_end: u32,
    latest_ingest: Option<u32>,
) -> bool {
    previous.patch == patch
        && previous.window_start == window_start
        && previous.window_end == window_end
        && latest_ingest.is_some_and(|ingested_at| ingested_at < previous.computed_at)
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
    fn day_window_ends_at_the_anchor() {
        let anchor = 1_800_000_000;
        assert_eq!(
            window_bounds(RatingPeriod::Day, anchor, None),
            Some((anchor - 86_400, anchor))
        );
    }

    #[test]
    fn patch_clips_the_window_start() {
        let anchor = 1_800_000_000;
        let patch_start = anchor - 3_600;
        assert_eq!(
            window_bounds(RatingPeriod::Day, anchor, Some(patch_start)),
            Some((patch_start, anchor))
        );
    }

    #[test]
    fn patch_at_or_after_the_anchor_skips_ranking() {
        let anchor = 1_800_000_000;
        assert_eq!(window_bounds(RatingPeriod::Day, anchor, Some(anchor)), None);
        assert_eq!(
            window_bounds(RatingPeriod::Day, anchor, Some(anchor + 1)),
            None
        );
    }

    #[test]
    fn empty_anchor_skips_ranking() {
        assert_eq!(window_bounds(RatingPeriod::Day, 0, None), None);
    }

    fn model(patch: &str, window_start: u32, window_end: u32) -> ModelRecord {
        ModelRecord {
            computed_at: 2_000,
            patch: patch.into(),
            window_start,
            window_end,
            matches: 10,
            heroes: 1,
            radiant_advantage: 0.0,
            iterations: 1,
            converged: true,
            log_likelihood: 0.0,
            lambda: 1.0,
        }
    }

    #[test]
    fn skips_only_unchanged_snapshots_without_new_data() {
        let previous = model("7.40", 1_000, 2_000);
        assert!(snapshot_is_current(
            &previous,
            "7.40",
            1_000,
            2_000,
            Some(1_999)
        ));
        assert!(!snapshot_is_current(
            &previous,
            "7.40",
            1_000,
            2_000,
            Some(2_000)
        ));
        assert!(!snapshot_is_current(
            &previous,
            "7.41",
            1_000,
            2_000,
            Some(1_999)
        ));
        assert!(!snapshot_is_current(
            &previous,
            "7.40",
            1_001,
            2_000,
            Some(1_999)
        ));
        assert!(!snapshot_is_current(&previous, "7.40", 1_000, 2_000, None));
    }

    fn rating_row(hero_id: u16, rating: f64, delta: f64) -> RatingRecord {
        RatingRecord {
            hero_id,
            rating,
            rating_se: 10.0,
            games: 100,
            wins: 55,
            win_rate: 0.55,
            prev_rating: rating - delta,
            delta,
            rank: 1,
        }
    }

    #[test]
    fn trending_updates_once_per_period() {
        let previous = TrendingRecord {
            updated_at: 10_000,
            patch: "7.40".into(),
            window_start: 1_000,
            window_end: 10_000,
            heroes: Vec::new(),
        };
        assert!(trending_due(None, "7.40", 10_000, RatingPeriod::Day));
        assert!(trending_due(
            Some(&previous),
            "7.41",
            10_001,
            RatingPeriod::Day
        ));
        assert!(!trending_due(
            Some(&previous),
            "7.40",
            10_000 + 86_399,
            RatingPeriod::Day
        ));
        assert!(trending_due(
            Some(&previous),
            "7.40",
            10_000 + 86_400,
            RatingPeriod::Day
        ));
        assert!(!trending_due(
            Some(&previous),
            "7.40",
            10_000 + 604_799,
            RatingPeriod::Week
        ));
        assert!(trending_due(
            Some(&previous),
            "7.40",
            10_000 + 604_800,
            RatingPeriod::Week
        ));
    }

    #[test]
    fn trending_selects_largest_positive_deltas() {
        let rows = vec![
            rating_row(1, 1_500.0, 10.0),
            rating_row(2, 1_510.0, 30.0),
            rating_row(3, 1_520.0, -5.0),
            rating_row(4, 1_530.0, 30.0),
            rating_row(5, 1_540.0, 0.0),
        ];
        let selected = select_trending(&rows, 2);
        let ids: Vec<u16> = selected.iter().map(|row| row.hero_id).collect();
        assert_eq!(ids, vec![4, 2]);
        assert!(select_trending(&rows, 0).is_empty());
    }
}
