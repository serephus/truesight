use crate::model::{
    CollectorStats, HeroRow, HeroStatCounts, HeroStatRow, HistoryPoint, Match, MatchupCounts,
    MatchupRow, SnapshotRecord,
};
use crate::period::Period;
use anyhow::{Context, Result};
use redb::{Database, ReadableDatabase, ReadableTable, ReadableTableMetadata, TableDefinition};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const STATE_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("state");
const HEROES_TABLE: TableDefinition<u16, &[u8]> = TableDefinition::new("heroes");
const MATCHUPS_TABLE: TableDefinition<(u32, u16, u16), &[u8]> =
    TableDefinition::new("hero_matchups_hourly");
const HERO_STATS_TABLE: TableDefinition<(u32, u16), &[u8]> =
    TableDefinition::new("hero_stats_hourly");
const SNAPSHOTS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("ratings");
const HISTORY_TABLE: TableDefinition<(&str, &str, u16, u32), &[u8]> =
    TableDefinition::new("rating_history");

const LAST_SEQ_KEY: &str = "last_seq";
const COLLECTOR_STATS_KEY: &str = "collector_stats";
pub const HEAD_SAMPLES_KEY: &str = "head_samples";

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
pub struct HeroAggregate {
    pub hero_id: u16,
    pub games: u64,
    pub wins: u64,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("failed to create database directory {}", parent.display())
            })?;
        }
        let db = Database::create(path)
            .with_context(|| format!("failed to open redb database {}", path.display()))?;
        let store = Self { db: Arc::new(db) };
        store.initialize()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        let db = Database::builder()
            .create_with_backend(redb::backends::InMemoryBackend::new())
            .context("failed to create in-memory redb database")?;
        let store = Self { db: Arc::new(db) };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> Result<()> {
        let write = self.db.begin_write()?;
        {
            write.open_table(STATE_TABLE)?;
            write.open_table(HEROES_TABLE)?;
            write.open_table(MATCHUPS_TABLE)?;
            write.open_table(HERO_STATS_TABLE)?;
            write.open_table(SNAPSHOTS_TABLE)?;
            write.open_table(HISTORY_TABLE)?;
        }
        write.commit()?;
        Ok(())
    }

    pub fn load_cursor(&self) -> Result<Option<u64>> {
        self.get_state(LAST_SEQ_KEY)
    }

    pub fn save_cursor(&self, cursor: u64) -> Result<()> {
        self.set_state(LAST_SEQ_KEY, &cursor)
    }

    pub fn load_stats(&self) -> Result<CollectorStats> {
        Ok(self.get_state(COLLECTOR_STATS_KEY)?.unwrap_or_default())
    }

    pub fn get_state<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(STATE_TABLE)?;
        match table.get(key)? {
            Some(guard) => Ok(Some(decode(guard.value())?)),
            None => Ok(None),
        }
    }

    pub fn set_state<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let bytes = encode(value)?;
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(STATE_TABLE)?;
            table.insert(key, bytes.as_slice())?;
        }
        write.commit()?;
        Ok(())
    }

    /// Store hourly aggregates and collector metadata, and advance the cursor
    /// in the same transaction so crash replay cannot double count a batch.
    pub fn store_games(&self, games: &[Match], cursor: u64, ingested_at: u32) -> Result<usize> {
        let mut accumulator = crate::model::Accumulator::default();
        for game in games {
            accumulator.add(game);
        }
        let rated = accumulator.matches as usize;
        let (matchups, hero_rows) = accumulator.into_rows();

        let write = self.db.begin_write()?;
        let mut stats: CollectorStats = {
            let table = write.open_table(STATE_TABLE)?;
            match table.get(COLLECTOR_STATS_KEY)? {
                Some(guard) => decode(guard.value())?,
                None => CollectorStats::default(),
            }
        };

        if !games.is_empty() {
            stats.matches_stored = stats.matches_stored.saturating_add(games.len() as u64);
            for game in games {
                stats.latest_match_time = stats.latest_match_time.max(game.start_time);
            }
            stats.latest_ingest_time = stats.latest_ingest_time.max(ingested_at);

            {
                let mut table = write.open_table(MATCHUPS_TABLE)?;
                for row in &matchups {
                    upsert_matchup(&mut table, row)?;
                }
            }
            {
                let mut table = write.open_table(HERO_STATS_TABLE)?;
                for row in &hero_rows {
                    upsert_hero_stat(&mut table, row)?;
                }
            }
        }

        {
            let mut table = write.open_table(STATE_TABLE)?;
            let stats_bytes = encode(&stats)?;
            table.insert(COLLECTOR_STATS_KEY, stats_bytes.as_slice())?;
            let cursor_bytes = encode(&cursor)?;
            table.insert(LAST_SEQ_KEY, cursor_bytes.as_slice())?;
        }
        write.commit()?;
        Ok(rated)
    }

    pub fn load_heroes(&self) -> Result<Vec<HeroRow>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(HEROES_TABLE)?;
        let mut heroes = Vec::new();
        for entry in table.iter()? {
            let (_, value) = entry?;
            heroes.push(decode(value.value())?);
        }
        Ok(heroes)
    }

    pub fn upsert_heroes(&self, heroes: &[HeroRow]) -> Result<()> {
        if heroes.is_empty() {
            return Ok(());
        }
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(HEROES_TABLE)?;
            for hero in heroes {
                let bytes = encode(hero)?;
                table.insert(hero.hero_id, bytes.as_slice())?;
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

    pub fn load_snapshot(&self, period: Period) -> Result<Option<SnapshotRecord>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(SNAPSHOTS_TABLE)?;
        match table.get(period.as_str())? {
            Some(guard) => Ok(Some(decode(guard.value())?)),
            None => Ok(None),
        }
    }

    pub fn snapshot_times(&self) -> Result<HashMap<String, u32>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(SNAPSHOTS_TABLE)?;
        let mut rankings = HashMap::new();
        for entry in table.iter()? {
            let (key, value) = entry?;
            let snapshot: SnapshotRecord = decode(value.value())?;
            rankings.insert(key.value().to_owned(), snapshot.model.computed_at);
        }
        Ok(rankings)
    }

    pub fn save_snapshot(&self, snapshot: &SnapshotRecord) -> Result<()> {
        let model = &snapshot.model;
        let snapshot_bytes = encode(snapshot)?;
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(SNAPSHOTS_TABLE)?;
            table.insert(model.period.as_str(), snapshot_bytes.as_slice())?;
        }
        {
            let mut table = write.open_table(HISTORY_TABLE)?;
            for rating in &snapshot.ratings {
                let point = HistoryPoint {
                    computed_at: model.computed_at,
                    rating: rating.rating,
                    rating_se: rating.rating_se,
                    games: rating.games,
                    wins: rating.wins,
                };
                let bytes = encode(&point)?;
                let key = (
                    model.period.as_str(),
                    model.patch.as_str(),
                    rating.hero_id,
                    model.computed_at,
                );
                table.insert(key, bytes.as_slice())?;
            }
        }
        write.commit()?;
        Ok(())
    }

    pub fn load_history(
        &self,
        period: Period,
        patch: &str,
        hero_id: u16,
        up_to: u32,
        limit: usize,
    ) -> Result<Vec<HistoryPoint>> {
        let read = self.db.begin_read()?;
        let table = read.open_table(HISTORY_TABLE)?;
        let start = (period.as_str(), patch, hero_id, 0u32);
        let end = (period.as_str(), patch, hero_id, up_to);
        let mut points = Vec::new();
        for entry in table.range(start..=end)?.rev().take(limit) {
            let (_, value) = entry?;
            points.push(decode::<HistoryPoint>(value.value())?);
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
        let mut removed = 0u64;
        {
            let mut table = write.open_table(HISTORY_TABLE)?;
            let mut stale = Vec::new();
            for entry in table.iter()? {
                let (key, _) = entry?;
                let (period, patch, hero_id, computed_at) = key.value();
                if computed_at < cutoff {
                    stale.push((period.to_owned(), patch.to_owned(), hero_id, computed_at));
                }
            }
            for (period, patch, hero_id, computed_at) in stale {
                let key = (period.as_str(), patch.as_str(), hero_id, computed_at);
                if table.remove(key)?.is_some() {
                    removed += 1;
                }
            }
        }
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
            let counts: MatchupCounts = decode(value.value())?;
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
            let counts: HeroStatCounts = decode(value.value())?;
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

fn upsert_matchup(table: &mut redb::Table<(u32, u16, u16), &[u8]>, row: &MatchupRow) -> Result<()> {
    let key = (row.hour, row.hero_lo, row.hero_hi);
    let existing = match table.get(key)? {
        Some(guard) => Some(decode::<MatchupCounts>(guard.value())?),
        None => None,
    };
    let counts = match existing {
        Some(mut counts) => {
            counts.add(row.counts);
            counts
        }
        None => row.counts,
    };
    let bytes = encode(&counts)?;
    table.insert(key, bytes.as_slice())?;
    Ok(())
}

fn upsert_hero_stat(table: &mut redb::Table<(u32, u16), &[u8]>, row: &HeroStatRow) -> Result<()> {
    let key = (row.hour, row.hero_id);
    let existing = match table.get(key)? {
        Some(guard) => Some(decode::<HeroStatCounts>(guard.value())?),
        None => None,
    };
    let counts = match existing {
        Some(mut counts) => {
            counts.add(row.counts);
            counts
        }
        None => row.counts,
    };
    let bytes = encode(&counts)?;
    table.insert(key, bytes.as_slice())?;
    Ok(())
}

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(value).context("failed to encode storage value")
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).context("failed to decode storage value")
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
        let heroes = store.hero_totals(hour, hour).unwrap();
        assert_eq!(heroes.len(), 10);
        let hero1 = heroes.iter().find(|h| h.hero_id == 1).unwrap();
        assert_eq!(hero1.games, 2);
        assert_eq!(hero1.wins, 2);
    }

    #[test]
    fn snapshots_and_history_round_trip() {
        let store = Store::in_memory().unwrap();
        let model = ModelRecord {
            computed_at: 2_000,
            period: "day".into(),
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
        store.save_snapshot(&snapshot).unwrap();
        let loaded = store.load_snapshot(Period::Day).unwrap().unwrap();
        assert_eq!(loaded.model.computed_at, 2_000);
        assert_eq!(loaded.ratings[0].hero_id, 7);
        assert_eq!(store.snapshot_times().unwrap().get("day"), Some(&2_000));

        store
            .save_snapshot(&SnapshotRecord {
                model: ModelRecord {
                    computed_at: 2_300,
                    ..model
                },
                ratings: vec![RatingRecord {
                    rating: 1_560.0,
                    ..rating
                }],
            })
            .unwrap();
        let history = store
            .load_history(Period::Day, "7.40", 7, 2_300, 168)
            .unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].computed_at, 2_000);
        assert_eq!(history[1].rating, 1_560.0);
        let recent = store
            .load_history(Period::Day, "7.40", 7, 2_300, 1)
            .unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].computed_at, 2_300);
    }

    #[test]
    fn heroes_round_trip() {
        let store = Store::in_memory().unwrap();
        let hero = HeroRow {
            hero_id: 1,
            name: "npc_dota_hero_antimage".into(),
            localized_name: "Anti-Mage".into(),
            icon: "antimage".into(),
            primary_attr: "agi".into(),
            attack_type: "Melee".into(),
            roles: vec!["Carry".into()],
            updated_at: 42,
        };
        store.upsert_heroes(std::slice::from_ref(&hero)).unwrap();
        assert_eq!(store.hero_count().unwrap(), 1);
        let loaded = store.load_heroes().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].localized_name, "Anti-Mage");
        assert_eq!(loaded[0].updated_at, 42);
    }
}
