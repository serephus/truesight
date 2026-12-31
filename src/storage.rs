use crate::model::{
    BackfillState, CollectorState, CollectorStats, HeadSample, HeroRow, HeroStatCounts,
    HeroStatRow, HistoryPoint, HistoryRecord, HourlyGameStats, Match, MatchupCounts, MatchupRow,
    SnapshotRecord, SynergyCounts, SynergyRow,
};
use crate::period::RatingPeriod;
use anyhow::{Context, Result};
use redb::{Database, ReadableDatabase, ReadableTable, ReadableTableMetadata, TableDefinition};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const COLLECTOR_STATE_TABLE: TableDefinition<(), CollectorState> =
    TableDefinition::new("collector_state");
const BACKFILL_STATE_TABLE: TableDefinition<(), BackfillState> =
    TableDefinition::new("backfill_state");
const HEAD_SAMPLES_TABLE: TableDefinition<u64, u64> = TableDefinition::new("head_samples");
const HEROES_TABLE: TableDefinition<u16, HeroRow> = TableDefinition::new("heroes");
const MATCHUPS_TABLE: TableDefinition<(u32, u16, u16), MatchupCounts> =
    TableDefinition::new("hero_matchups_hourly");
const SYNERGY_TABLE: TableDefinition<(u32, u16, u16), SynergyCounts> =
    TableDefinition::new("hero_synergy_hourly");
const HERO_STATS_TABLE: TableDefinition<(u32, u16), HeroStatCounts> =
    TableDefinition::new("hero_stats_hourly");
const GAME_STATS_TABLE: TableDefinition<u32, HourlyGameStats> =
    TableDefinition::new("game_stats_hourly");
const GAME_MODES_TABLE: TableDefinition<(u32, u8, u8), u64> =
    TableDefinition::new("game_modes_hourly");
const RANKED_HERO_STATS_TABLE: TableDefinition<(u32, u16), HeroStatCounts> =
    TableDefinition::new("ranked_hero_stats_hourly");
const SNAPSHOTS_TABLE: TableDefinition<RatingPeriod, SnapshotRecord> =
    TableDefinition::new("ratings");
const HISTORY_TABLE: TableDefinition<(RatingPeriod, &str, u16, u32), HistoryRecord> =
    TableDefinition::new("rating_history");

#[derive(Clone)]
pub struct Store {
    db: Arc<Database>,
}

#[derive(Debug, Clone, Copy)]
pub struct PairAggregate {
    pub hero_lo: u16,
    pub hero_hi: u16,
    pub games: f64,
    pub lo_wins: f64,
    pub lo_radiant_games: f64,
    pub lo_radiant_wins: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct PairTotal {
    pub hero_lo: u16,
    pub hero_hi: u16,
    pub games: u64,
    pub lo_wins: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct SynergyTotal {
    pub hero_lo: u16,
    pub hero_hi: u16,
    pub games: u64,
    pub wins: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct HeroAggregate {
    pub hero_id: u16,
    pub games: u64,
    pub wins: u64,
}

enum StoreProgress {
    Live(u64),
    Backfill(Option<u64>),
}

impl Store {
    pub fn open(path: impl AsRef<Path>, cache_bytes: usize) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("failed to create database directory {}", parent.display())
            })?;
        }
        let db = Database::builder()
            .set_cache_size(cache_bytes)
            .create(path)
            .with_context(|| format!("failed to open redb database {}", path.display()))?;
        let store = Self { db: Arc::new(db) };
        store.initialize()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        let db = Database::builder()
            .set_cache_size(8 * 1024 * 1024)
            .create_with_backend(redb::backends::InMemoryBackend::new())
            .context("failed to create in-memory redb database")?;
        let store = Self { db: Arc::new(db) };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> Result<()> {
        let write = self.db.begin_write()?;
        {
            write.open_table(COLLECTOR_STATE_TABLE)?;
            write.open_table(BACKFILL_STATE_TABLE)?;
            write.open_table(HEAD_SAMPLES_TABLE)?;
            write.open_table(HEROES_TABLE)?;
            write.open_table(MATCHUPS_TABLE)?;
            write.open_table(SYNERGY_TABLE)?;
            write.open_table(HERO_STATS_TABLE)?;
            write.open_table(GAME_STATS_TABLE)?;
            write.open_table(GAME_MODES_TABLE)?;
            write.open_table(RANKED_HERO_STATS_TABLE)?;
            write.open_table(SNAPSHOTS_TABLE)?;
            write.open_table(HISTORY_TABLE)?;
        }
        write.commit()?;
        Ok(())
    }

    pub fn load_collector_state(&self) -> Result<CollectorState> {
        let read = self.db.begin_read()?;
        let table = read.open_table(COLLECTOR_STATE_TABLE)?;
        Ok(table
            .get(())?
            .map(|guard| guard.value())
            .unwrap_or_default())
    }

    pub fn load_cursor(&self) -> Result<Option<u64>> {
        Ok(self.load_collector_state()?.cursor)
    }

    pub fn save_cursor(&self, cursor: u64) -> Result<()> {
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(COLLECTOR_STATE_TABLE)?;
            let mut state = table
                .get(())?
                .map(|guard| guard.value())
                .unwrap_or_default();
            state.cursor = Some(cursor);
            table.insert((), state)?;
        }
        write.commit()?;
        Ok(())
    }

    pub fn load_stats(&self) -> Result<CollectorStats> {
        Ok(self.load_collector_state()?.stats)
    }

    pub fn load_backfill_state(&self) -> Result<Option<BackfillState>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(BACKFILL_STATE_TABLE)?;
        Ok(table.get(())?.map(|guard| guard.value()))
    }

    /// Persist backfill state only when storage has no existing record. Returns
    /// the stored record, either the existing one or the newly seeded one.
    pub fn init_backfill_state(
        &self,
        ceiling_seq: u64,
        min_start_time: u32,
    ) -> Result<BackfillState> {
        let write = self.db.begin_write()?;
        let state = {
            let mut table = write.open_table(BACKFILL_STATE_TABLE)?;
            let existing = table.get(())?.map(|guard| guard.value());
            match existing {
                Some(state) => state,
                None => {
                    let state = BackfillState {
                        ceiling_seq,
                        next_hi: Some(ceiling_seq),
                        min_start_time,
                    };
                    table.insert((), state)?;
                    state
                }
            }
        };
        write.commit()?;
        Ok(state)
    }

    pub fn load_head_samples(&self) -> Result<Vec<HeadSample>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(HEAD_SAMPLES_TABLE)?;
        let mut samples = Vec::new();
        for entry in table.iter()? {
            let (key, value) = entry?;
            samples.push(HeadSample {
                at_ms: value.value(),
                seq: key.value(),
            });
        }
        Ok(samples)
    }

    pub fn save_head_samples(&self, samples: &[HeadSample]) -> Result<()> {
        if samples.is_empty() {
            return Ok(());
        }
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(HEAD_SAMPLES_TABLE)?;
            let keep: HashMap<u64, u64> = samples
                .iter()
                .map(|sample| (sample.seq, sample.at_ms))
                .collect();
            table.retain(|seq, at_ms| keep.get(&seq) == Some(&at_ms))?;
            for sample in samples {
                table.insert(sample.seq, sample.at_ms)?;
            }
        }
        write.commit()?;
        Ok(())
    }

    /// Store hourly aggregates and collector metadata, and advance the live
    /// cursor in the same transaction so crash replay cannot double count a
    /// batch.
    pub fn store_games(&self, games: &[Match], cursor: u64, ingested_at: u32) -> Result<usize> {
        self.store_games_with_progress(games, StoreProgress::Live(cursor), ingested_at)
    }

    /// Store backfilled hourly aggregates and advance the backfill boundary in
    /// the same transaction without touching the live collector cursor.
    pub fn store_backfill_games(
        &self,
        games: &[Match],
        next_hi: Option<u64>,
        ingested_at: u32,
    ) -> Result<usize> {
        self.store_games_with_progress(games, StoreProgress::Backfill(next_hi), ingested_at)
    }

    fn store_games_with_progress(
        &self,
        games: &[Match],
        progress: StoreProgress,
        ingested_at: u32,
    ) -> Result<usize> {
        let mut accumulator = crate::model::Accumulator::default();
        for game in games {
            accumulator.add(game);
        }
        let rated = accumulator.matches as usize;
        let rows = accumulator.into_rows();

        let write = self.db.begin_write()?;
        let mut collector_state = {
            let table = write.open_table(COLLECTOR_STATE_TABLE)?;
            table
                .get(())?
                .map(|guard| guard.value())
                .unwrap_or_default()
        };

        if !games.is_empty() {
            collector_state.stats.matches_stored = collector_state
                .stats
                .matches_stored
                .saturating_add(games.len() as u64);
            for game in games {
                collector_state.stats.latest_match_time =
                    collector_state.stats.latest_match_time.max(game.start_time);
            }
            collector_state.stats.latest_ingest_time =
                collector_state.stats.latest_ingest_time.max(ingested_at);

            {
                let mut table = write.open_table(MATCHUPS_TABLE)?;
                for row in &rows.matchups {
                    upsert_matchup(&mut table, row)?;
                }
            }
            {
                let mut table = write.open_table(SYNERGY_TABLE)?;
                for row in &rows.synergy {
                    upsert_synergy(&mut table, row)?;
                }
            }
            {
                let mut table = write.open_table(HERO_STATS_TABLE)?;
                for row in &rows.hero_rows {
                    upsert_hero_stat(&mut table, row)?;
                }
            }
            {
                let mut table = write.open_table(GAME_STATS_TABLE)?;
                for (hour, stats) in &rows.hourly_stats {
                    let mut total = table
                        .get(*hour)?
                        .map(|guard| guard.value())
                        .unwrap_or_default();
                    total.add(*stats);
                    table.insert(*hour, total)?;
                }
            }
            {
                let mut table = write.open_table(GAME_MODES_TABLE)?;
                for (hour, lobby_type, game_mode, games) in &rows.game_modes {
                    let key = (*hour, *lobby_type, *game_mode);
                    let total = table
                        .get(key)?
                        .map(|guard| guard.value())
                        .unwrap_or_default()
                        .saturating_add(*games);
                    table.insert(key, total)?;
                }
            }
            {
                let mut table = write.open_table(RANKED_HERO_STATS_TABLE)?;
                for row in &rows.ranked_hero_rows {
                    upsert_hero_stat(&mut table, row)?;
                }
            }
        }

        match progress {
            StoreProgress::Live(cursor) => {
                collector_state.cursor = Some(cursor);
            }
            StoreProgress::Backfill(next_hi) => {
                let mut table = write.open_table(BACKFILL_STATE_TABLE)?;
                let mut state = table
                    .get(())?
                    .context("backfill state is not initialized")?
                    .value();
                state.next_hi = next_hi;
                table.insert((), state)?;
            }
        }
        {
            let mut table = write.open_table(COLLECTOR_STATE_TABLE)?;
            table.insert((), collector_state)?;
        }
        write.commit()?;
        Ok(rated)
    }

    pub fn load_heroes(&self) -> Result<Vec<(u16, HeroRow)>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(HEROES_TABLE)?;
        let mut heroes = Vec::new();
        for entry in table.iter()? {
            let (key, value) = entry?;
            heroes.push((key.value(), value.value()));
        }
        Ok(heroes)
    }

    pub fn upsert_heroes(&self, heroes: &[(u16, HeroRow)]) -> Result<()> {
        if heroes.is_empty() {
            return Ok(());
        }
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(HEROES_TABLE)?;
            for (hero_id, hero) in heroes {
                table.insert(*hero_id, hero)?;
            }
        }
        write.commit()?;
        Ok(())
    }

    pub fn hero_count(&self) -> Result<u64> {
        let read = self.db.begin_read()?;
        let table = read.open_table(HEROES_TABLE)?;
        Ok(table.len()?)
    }

    pub fn load_snapshot(&self, period: RatingPeriod) -> Result<Option<SnapshotRecord>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(SNAPSHOTS_TABLE)?;
        match table.get(period)? {
            Some(guard) => Ok(Some(guard.value())),
            None => Ok(None),
        }
    }

    pub fn snapshot_times(&self) -> Result<HashMap<String, u32>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(SNAPSHOTS_TABLE)?;
        let mut rankings = HashMap::new();
        for entry in table.iter()? {
            let (key, value) = entry?;
            let snapshot = value.value();
            rankings.insert(key.value().as_str().to_owned(), snapshot.model.computed_at);
        }
        Ok(rankings)
    }

    pub fn save_snapshot(&self, period: RatingPeriod, snapshot: &SnapshotRecord) -> Result<()> {
        let model = &snapshot.model;
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(SNAPSHOTS_TABLE)?;
            table.insert(period, snapshot)?;
        }
        {
            let mut table = write.open_table(HISTORY_TABLE)?;
            for rating in &snapshot.ratings {
                let record = HistoryRecord {
                    rating: rating.rating,
                    rating_se: rating.rating_se,
                    games: rating.games,
                    wins: rating.wins,
                };
                let key = (
                    period,
                    model.patch.as_str(),
                    rating.hero_id,
                    model.computed_at,
                );
                table.insert(key, record)?;
            }
        }
        write.commit()?;
        Ok(())
    }

    pub fn load_history(
        &self,
        period: RatingPeriod,
        patch: &str,
        hero_id: u16,
        up_to: u32,
        limit: usize,
    ) -> Result<Vec<HistoryPoint>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(HISTORY_TABLE)?;
        let start = (period, patch, hero_id, 0u32);
        let end = (period, patch, hero_id, up_to);
        let mut points = Vec::new();
        for entry in table.range(start..=end)?.rev().take(limit) {
            let (key, value) = entry?;
            let (_, _, _, computed_at) = key.value();
            let record = value.value();
            points.push(HistoryPoint {
                computed_at,
                rating: record.rating,
                rating_se: record.rating_se,
                games: record.games,
                wins: record.wins,
            });
        }
        points.reverse();
        Ok(points)
    }

    /// Delete rating history entries older than `retention_days`. 0 keeps all.
    pub fn prune_history(&self, retention_days: u32) -> Result<u64> {
        if retention_days == 0 {
            return Ok(0);
        }
        let cutoff = now_secs().saturating_sub(retention_days.saturating_mul(86_400));
        let write = self.db.begin_write()?;
        let removed = {
            let mut table = write.open_table(HISTORY_TABLE)?;
            let before = table.len()?;
            table.retain(|(_, _, _, computed_at), _| computed_at >= cutoff)?;
            before.saturating_sub(table.len()?)
        };
        write.commit()?;
        Ok(removed)
    }

    /// Delete hourly aggregate entries older than `retention_days`. 0 keeps all.
    pub fn prune_aggregates(&self, retention_days: u32) -> Result<u64> {
        if retention_days == 0 {
            return Ok(0);
        }
        let cutoff = now_secs().saturating_sub(retention_days.saturating_mul(86_400));
        let cutoff_hour = cutoff / 3600 * 3600;
        let write = self.db.begin_write()?;
        let removed = {
            let mut removed = 0u64;
            let mut matchups = write.open_table(MATCHUPS_TABLE)?;
            let before = matchups.len()?;
            matchups.retain_in(..(cutoff_hour, u16::MIN, u16::MIN), |_, _| false)?;
            removed = removed.saturating_add(before.saturating_sub(matchups.len()?));

            let mut synergy = write.open_table(SYNERGY_TABLE)?;
            let before = synergy.len()?;
            synergy.retain_in(..(cutoff_hour, u16::MIN, u16::MIN), |_, _| false)?;
            removed = removed.saturating_add(before.saturating_sub(synergy.len()?));

            let mut hero_stats = write.open_table(HERO_STATS_TABLE)?;
            let before = hero_stats.len()?;
            hero_stats.retain_in(..(cutoff_hour, u16::MIN), |_, _| false)?;
            removed = removed.saturating_add(before.saturating_sub(hero_stats.len()?));

            let mut game_stats = write.open_table(GAME_STATS_TABLE)?;
            let before = game_stats.len()?;
            game_stats.retain_in(..cutoff_hour, |_, _| false)?;
            removed = removed.saturating_add(before.saturating_sub(game_stats.len()?));

            let mut game_modes = write.open_table(GAME_MODES_TABLE)?;
            let before = game_modes.len()?;
            game_modes.retain_in(..(cutoff_hour, u8::MIN, u8::MIN), |_, _| false)?;
            removed = removed.saturating_add(before.saturating_sub(game_modes.len()?));

            let mut ranked_hero_stats = write.open_table(RANKED_HERO_STATS_TABLE)?;
            let before = ranked_hero_stats.len()?;
            ranked_hero_stats.retain_in(..(cutoff_hour, u16::MIN), |_, _| false)?;
            removed = removed.saturating_add(before.saturating_sub(ranked_hero_stats.len()?));
            removed
        };
        write.commit()?;
        Ok(removed)
    }

    pub fn weighted_pairs<F>(
        &self,
        since_hour: u32,
        end_hour: u32,
        weight: F,
    ) -> Result<Vec<PairAggregate>>
    where
        F: Fn(u32) -> f64,
    {
        if since_hour > end_hour {
            return Ok(Vec::new());
        }
        let read = self.db.begin_read()?;
        let table = read.open_table(MATCHUPS_TABLE)?;
        let start = (since_hour, u16::MIN, u16::MIN);
        let end = (end_hour, u16::MAX, u16::MAX);
        let mut totals: HashMap<(u16, u16), PairAggregate> = HashMap::new();
        for entry in table.range(start..=end)? {
            let (key, value) = entry?;
            let (hour, hero_lo, hero_hi) = key.value();
            let counts = value.value();
            let weight = weight(hour);
            let aggregate = totals.entry((hero_lo, hero_hi)).or_insert(PairAggregate {
                hero_lo,
                hero_hi,
                games: 0.0,
                lo_wins: 0.0,
                lo_radiant_games: 0.0,
                lo_radiant_wins: 0.0,
            });
            aggregate.games += counts.games as f64 * weight;
            aggregate.lo_wins += counts.lo_wins as f64 * weight;
            aggregate.lo_radiant_games += counts.lo_radiant_games as f64 * weight;
            aggregate.lo_radiant_wins += counts.lo_radiant_wins as f64 * weight;
        }
        let mut rows: Vec<PairAggregate> = totals.into_values().collect();
        rows.sort_by_key(|row| (row.hero_lo, row.hero_hi));
        Ok(rows)
    }

    pub fn pair_totals(&self, since_hour: u32, end_hour: u32) -> Result<Vec<PairTotal>> {
        let rows = self.weighted_pairs(since_hour, end_hour, |_| 1.0)?;
        Ok(rows
            .into_iter()
            .map(|row| PairTotal {
                hero_lo: row.hero_lo,
                hero_hi: row.hero_hi,
                games: row.games.round() as u64,
                lo_wins: row.lo_wins.round() as u64,
            })
            .collect())
    }

    pub fn synergy_totals(&self, since_hour: u32, end_hour: u32) -> Result<Vec<SynergyTotal>> {
        if since_hour > end_hour {
            return Ok(Vec::new());
        }
        let read = self.db.begin_read()?;
        let table = read.open_table(SYNERGY_TABLE)?;
        let start = (since_hour, u16::MIN, u16::MIN);
        let end = (end_hour, u16::MAX, u16::MAX);
        let mut totals: HashMap<(u16, u16), (u64, u64)> = HashMap::new();
        for entry in table.range(start..=end)? {
            let (key, value) = entry?;
            let (_, hero_lo, hero_hi) = key.value();
            let counts = value.value();
            let aggregate = totals.entry((hero_lo, hero_hi)).or_default();
            aggregate.0 = aggregate.0.saturating_add(counts.games);
            aggregate.1 = aggregate.1.saturating_add(counts.wins);
        }
        let mut rows: Vec<SynergyTotal> = totals
            .into_iter()
            .map(|((hero_lo, hero_hi), (games, wins))| SynergyTotal {
                hero_lo,
                hero_hi,
                games,
                wins,
            })
            .collect();
        rows.sort_by_key(|row| (row.hero_lo, row.hero_hi));
        Ok(rows)
    }

    pub fn game_stats_range(
        &self,
        since_hour: u32,
        end_hour: u32,
    ) -> Result<Vec<(u32, HourlyGameStats)>> {
        if since_hour > end_hour {
            return Ok(Vec::new());
        }
        let read = self.db.begin_read()?;
        let table = read.open_table(GAME_STATS_TABLE)?;
        let mut rows = Vec::new();
        for entry in table.range(since_hour..=end_hour)? {
            let (key, value) = entry?;
            rows.push((key.value(), value.value()));
        }
        Ok(rows)
    }

    pub fn game_modes_range(
        &self,
        since_hour: u32,
        end_hour: u32,
    ) -> Result<Vec<(u32, u8, u8, u64)>> {
        if since_hour > end_hour {
            return Ok(Vec::new());
        }
        let read = self.db.begin_read()?;
        let table = read.open_table(GAME_MODES_TABLE)?;
        let start = (since_hour, u8::MIN, u8::MIN);
        let end = (end_hour, u8::MAX, u8::MAX);
        let mut rows = Vec::new();
        for entry in table.range(start..=end)? {
            let (key, value) = entry?;
            let (hour, lobby_type, game_mode) = key.value();
            rows.push((hour, lobby_type, game_mode, value.value()));
        }
        Ok(rows)
    }

    pub fn ranked_hero_stats_range(
        &self,
        since_hour: u32,
        end_hour: u32,
    ) -> Result<Vec<(u32, u16, HeroStatCounts)>> {
        if since_hour > end_hour {
            return Ok(Vec::new());
        }
        let read = self.db.begin_read()?;
        let table = read.open_table(RANKED_HERO_STATS_TABLE)?;
        let start = (since_hour, u16::MIN);
        let end = (end_hour, u16::MAX);
        let mut rows = Vec::new();
        for entry in table.range(start..=end)? {
            let (key, value) = entry?;
            let (hour, hero_id) = key.value();
            rows.push((hour, hero_id, value.value()));
        }
        Ok(rows)
    }

    pub fn hero_totals(&self, since_hour: u32, end_hour: u32) -> Result<Vec<HeroAggregate>> {
        if since_hour > end_hour {
            return Ok(Vec::new());
        }
        let read = self.db.begin_read()?;
        let table = read.open_table(HERO_STATS_TABLE)?;
        let start = (since_hour, u16::MIN);
        let end = (end_hour, u16::MAX);
        let mut totals: HashMap<u16, (u64, u64)> = HashMap::new();
        for entry in table.range(start..=end)? {
            let (key, value) = entry?;
            let (_, hero_id) = key.value();
            let counts = value.value();
            let aggregate = totals.entry(hero_id).or_default();
            aggregate.0 = aggregate.0.saturating_add(counts.games);
            aggregate.1 = aggregate.1.saturating_add(counts.wins);
        }
        let mut rows: Vec<HeroAggregate> = totals
            .into_iter()
            .map(|(hero_id, (games, wins))| HeroAggregate {
                hero_id,
                games,
                wins,
            })
            .collect();
        rows.sort_by_key(|row| row.hero_id);
        Ok(rows)
    }
}

fn upsert_matchup(
    table: &mut redb::Table<(u32, u16, u16), MatchupCounts>,
    row: &MatchupRow,
) -> Result<()> {
    let key = (row.hour, row.hero_lo, row.hero_hi);
    let existing = table.get(key)?.map(|guard| guard.value());
    let counts = match existing {
        Some(mut counts) => {
            counts.add(row.counts);
            counts
        }
        None => row.counts,
    };
    table.insert(key, counts)?;
    Ok(())
}

fn upsert_synergy(
    table: &mut redb::Table<(u32, u16, u16), SynergyCounts>,
    row: &SynergyRow,
) -> Result<()> {
    let key = (row.hour, row.hero_lo, row.hero_hi);
    let existing = table.get(key)?.map(|guard| guard.value());
    let counts = match existing {
        Some(mut counts) => {
            counts.add(row.counts);
            counts
        }
        None => row.counts,
    };
    table.insert(key, counts)?;
    Ok(())
}

fn upsert_hero_stat(
    table: &mut redb::Table<(u32, u16), HeroStatCounts>,
    row: &HeroStatRow,
) -> Result<()> {
    let key = (row.hour, row.hero_id);
    let existing = table.get(key)?.map(|guard| guard.value());
    let counts = match existing {
        Some(mut counts) => {
            counts.add(row.counts);
            counts
        }
        None => row.counts,
    };
    table.insert(key, counts)?;
    Ok(())
}

fn now_secs() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ModelRecord, RatingRecord};
    use serde_json::json;

    fn fixture_match(match_id: u64, radiant_win: bool) -> serde_json::Value {
        let mut players = Vec::new();
        for slot in 0..5u8 {
            players.push(json!({
                "player_slot": slot,
                "hero_id": slot + 1,
                "leaver_status": 0,
            }));
        }
        for slot in 0..5u8 {
            players.push(json!({
                "player_slot": 128 + slot,
                "hero_id": slot + 6,
                "leaver_status": 0,
            }));
        }
        json!({
            "match_id": match_id,
            "match_seq_num": match_id * 2,
            "start_time": 1_700_000_000u32,
            "duration": 2400,
            "lobby_type": 7,
            "game_mode": 22,
            "radiant_win": radiant_win,
            "players": players,
        })
    }

    #[test]
    fn stores_games_checkpoint_and_stats_together() {
        let store = Store::in_memory().unwrap();
        let game = Match::from_value(&fixture_match(1, true)).unwrap();
        let hour = game.hour();
        assert_eq!(
            store.store_games(&[game.clone(), game], 42, 1_000).unwrap(),
            2
        );
        assert_eq!(store.load_cursor().unwrap(), Some(42));
        let stats = store.load_stats().unwrap();
        assert_eq!(stats.matches_stored, 2);
        assert_eq!(stats.latest_match_time, 1_700_000_000);
        assert_eq!(stats.latest_ingest_time, 1_000);

        let pairs = store.weighted_pairs(hour, hour, |_| 1.0).unwrap();
        assert_eq!(pairs.len(), 25);
        assert!(pairs.iter().all(|p| p.games == 2.0));
        let synergy = store.synergy_totals(hour, hour).unwrap();
        assert_eq!(synergy.len(), 20);
        assert!(synergy.iter().all(|s| s.games == 2));
        let radiant_pair = synergy
            .iter()
            .find(|s| s.hero_lo == 1 && s.hero_hi == 2)
            .unwrap();
        assert_eq!(radiant_pair.wins, 2);
        let dire_pair = synergy
            .iter()
            .find(|s| s.hero_lo == 6 && s.hero_hi == 7)
            .unwrap();
        assert_eq!(dire_pair.wins, 0);
        let heroes = store.hero_totals(hour, hour).unwrap();
        assert_eq!(heroes.len(), 10);
        let hero1 = heroes.iter().find(|h| h.hero_id == 1).unwrap();
        assert_eq!(hero1.games, 2);
        assert_eq!(hero1.wins, 2);
    }

    #[test]
    fn backfill_state_is_seeded_once_and_advances_without_live_cursor() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.load_backfill_state().unwrap(), None);
        let seeded = store.init_backfill_state(500, 1_000).unwrap();
        assert_eq!(seeded.ceiling_seq, 500);
        assert_eq!(seeded.next_hi, Some(500));
        assert_eq!(seeded.min_start_time, 1_000);

        let existing = store.init_backfill_state(999, 9_999).unwrap();
        assert_eq!(existing, seeded);

        let game = Match::from_value(&fixture_match(1, true)).unwrap();
        store
            .store_games(std::slice::from_ref(&game), 42, 1_000)
            .unwrap();
        assert_eq!(store.load_cursor().unwrap(), Some(42));

        store
            .store_backfill_games(&[game], Some(400), 1_100)
            .unwrap();
        let state = store.load_backfill_state().unwrap().unwrap();
        assert_eq!(state.next_hi, Some(400));
        assert_eq!(state.ceiling_seq, 500);
        assert_eq!(store.load_cursor().unwrap(), Some(42));
        let stats = store.load_stats().unwrap();
        assert_eq!(stats.matches_stored, 2);
        assert_eq!(stats.latest_ingest_time, 1_100);

        store.store_backfill_games(&[], None, 1_200).unwrap();
        let done = store.load_backfill_state().unwrap().unwrap();
        assert_eq!(done.next_hi, None);
        assert_eq!(store.load_cursor().unwrap(), Some(42));
        assert_eq!(store.load_stats().unwrap().latest_ingest_time, 1_100);
    }

    #[test]
    fn snapshots_and_history_round_trip() {
        let store = Store::in_memory().unwrap();
        let model = ModelRecord {
            computed_at: 2_000,
            patch: "7.40".into(),
            window_start: 1_000,
            window_end: 2_000,
            matches: 10,
            heroes: 1,
            radiant_advantage: 30.0,
            iterations: 4,
            converged: true,
            log_likelihood: -1.0,
            lambda: 1.0,
        };
        let rating = RatingRecord {
            hero_id: 7,
            rating: 1_550.0,
            rating_se: 12.0,
            games: 10,
            wins: 6,
            win_rate: 0.6,
            prev_rating: 1_540.0,
            delta: 10.0,
            rank: 1,
        };
        let snapshot = SnapshotRecord {
            model: model.clone(),
            ratings: vec![rating.clone()],
        };
        store.save_snapshot(RatingPeriod::Day, &snapshot).unwrap();
        let loaded = store.load_snapshot(RatingPeriod::Day).unwrap().unwrap();
        assert_eq!(loaded.model.computed_at, 2_000);
        assert_eq!(loaded.ratings[0].hero_id, 7);
        assert_eq!(store.snapshot_times().unwrap().get("day"), Some(&2_000));

        store
            .save_snapshot(
                RatingPeriod::Day,
                &SnapshotRecord {
                    model: ModelRecord {
                        computed_at: 2_300,
                        ..model
                    },
                    ratings: vec![RatingRecord {
                        rating: 1_560.0,
                        prev_rating: 1_550.0,
                        delta: 10.0,
                        ..rating
                    }],
                },
            )
            .unwrap();
        let history = store
            .load_history(RatingPeriod::Day, "7.40", 7, 2_300, 168)
            .unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].computed_at, 2_000);
        assert_eq!(history[1].rating, 1_560.0);
        let recent = store
            .load_history(RatingPeriod::Day, "7.40", 7, 2_300, 1)
            .unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].computed_at, 2_300);
    }

    #[test]
    fn heroes_round_trip() {
        let store = Store::in_memory().unwrap();
        let hero = HeroRow {
            name: "npc_dota_hero_antimage".into(),
            localized_name: "Anti-Mage".into(),
            icon: "antimage".into(),
            primary_attr: "agi".into(),
            attack_type: "Melee".into(),
            roles: vec!["Carry".into()],
            updated_at: 42,
        };
        store.upsert_heroes(&[(1, hero)]).unwrap();
        assert_eq!(store.hero_count().unwrap(), 1);
        let loaded = store.load_heroes().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].0, 1);
        assert_eq!(loaded[0].1.localized_name, "Anti-Mage");
        assert_eq!(loaded[0].1.updated_at, 42);
    }

    #[test]
    fn head_samples_round_trip_and_replace() {
        let store = Store::in_memory().unwrap();
        let samples = vec![
            HeadSample {
                at_ms: 1_000,
                seq: 10,
            },
            HeadSample {
                at_ms: 2_000,
                seq: 20,
            },
        ];
        store.save_head_samples(&samples).unwrap();
        assert_eq!(store.load_head_samples().unwrap(), samples);

        let updated = vec![HeadSample {
            at_ms: 3_000,
            seq: 20,
        }];
        store.save_head_samples(&updated).unwrap();
        assert_eq!(store.load_head_samples().unwrap(), updated);
    }

    #[test]
    fn aggregate_stats_separate_all_matches_from_ranked_ap() {
        let store = Store::in_memory().unwrap();
        let ranked = Match::from_value(&fixture_match(1, true)).unwrap();
        let mut other_value = fixture_match(2, false);
        other_value["lobby_type"] = json!(0);
        other_value["game_mode"] = json!(23);
        other_value["duration"] = json!(1200);
        let other = Match::from_value(&other_value).unwrap();
        let hour = ranked.hour();
        assert_eq!(store.store_games(&[ranked, other], 7, 1_000).unwrap(), 1);

        let stats = store.game_stats_range(hour, hour).unwrap();
        assert_eq!(stats.len(), 1);
        let (_, hourly) = stats[0];
        assert_eq!(hourly.all_matches, 2);
        assert_eq!(hourly.ranked_ap_matches, 1);
        assert_eq!(hourly.ranked_ap_duration_secs, 2400);
        assert_eq!(hourly.ranked_ap_hero_picks, 10);

        let modes = store.game_modes_range(hour, hour).unwrap();
        assert_eq!(modes, vec![(hour, 0, 23, 1), (hour, 7, 22, 1),]);

        let ranked_heroes = store.ranked_hero_stats_range(hour, hour).unwrap();
        assert_eq!(ranked_heroes.len(), 10);
        assert_eq!(
            ranked_heroes
                .iter()
                .map(|(_, _, counts)| counts.games)
                .sum::<u64>(),
            10
        );
    }

    #[test]
    fn prune_aggregates_removes_only_old_hours() {
        let store = Store::in_memory().unwrap();
        let game = Match::from_value(&fixture_match(1, true)).unwrap();
        let hour = game.hour();
        store.store_games(&[game], 1, 1_000).unwrap();

        assert_eq!(store.prune_aggregates(0).unwrap(), 0);
        assert_eq!(store.weighted_pairs(hour, hour, |_| 1.0).unwrap().len(), 25);
        assert_eq!(store.prune_aggregates(20_000).unwrap(), 0);
        assert_eq!(store.weighted_pairs(hour, hour, |_| 1.0).unwrap().len(), 25);

        assert_eq!(store.prune_aggregates(1).unwrap(), 67);
        assert!(
            store
                .weighted_pairs(hour, hour, |_| 1.0)
                .unwrap()
                .is_empty()
        );
        assert!(store.synergy_totals(hour, hour).unwrap().is_empty());
        assert!(store.hero_totals(hour, hour).unwrap().is_empty());
    }
}
