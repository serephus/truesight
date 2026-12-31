use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub const RANKED_LOBBY: u8 = 7;
pub const RANKED_ALL_PICK: u8 = 22;
pub const MIN_RATED_DURATION: u32 = 600;

#[derive(Debug, Clone)]
pub struct Match {
    pub start_time: u32,
    pub duration: u32,
    pub lobby_type: u8,
    pub game_mode: u8,
    pub radiant_win: bool,
    pub players: Vec<Player>,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub player_slot: u8,
    pub hero_id: u16,
    pub leaver_status: u8,
}

impl Player {
    pub fn is_radiant(&self) -> bool {
        self.player_slot < 128
    }

    fn from_value(value: &Value) -> Option<Self> {
        let hero_id = uint(value, "hero_id") as u16;
        if hero_id == 0 {
            return None;
        }
        Some(Self {
            player_slot: uint(value, "player_slot") as u8,
            hero_id,
            leaver_status: uint(value, "leaver_status") as u8,
        })
    }
}

impl Match {
    pub fn from_value(value: &Value) -> Result<Self> {
        let match_id = value
            .get("match_id")
            .and_then(Value::as_u64)
            .context("match is missing match_id")?;
        if value.get("match_seq_num").and_then(Value::as_u64).is_none() {
            bail!("match {match_id} is missing match_seq_num");
        }
        let start_time = uint(value, "start_time") as u32;
        if start_time == 0 {
            bail!("match {match_id} is missing start_time");
        }
        let radiant_win = value
            .get("radiant_win")
            .and_then(Value::as_bool)
            .with_context(|| format!("match {match_id} is missing radiant_win"))?;

        let players = value
            .get("players")
            .and_then(Value::as_array)
            .map(|players| players.iter().filter_map(Player::from_value).collect())
            .unwrap_or_default();

        Ok(Self {
            start_time,
            duration: uint(value, "duration") as u32,
            lobby_type: uint(value, "lobby_type") as u8,
            game_mode: uint(value, "game_mode") as u8,
            radiant_win,
            players,
        })
    }

    pub fn is_ranked(&self) -> bool {
        self.lobby_type == RANKED_LOBBY && self.game_mode == RANKED_ALL_PICK
    }

    pub fn hour(&self) -> u32 {
        self.start_time / 3600 * 3600
    }

    pub fn radiant_heroes(&self) -> Vec<u16> {
        self.players
            .iter()
            .filter(|p| p.is_radiant() && p.hero_id != 0)
            .map(|p| p.hero_id)
            .collect()
    }

    pub fn dire_heroes(&self) -> Vec<u16> {
        self.players
            .iter()
            .filter(|p| !p.is_radiant() && p.hero_id != 0)
            .map(|p| p.hero_id)
            .collect()
    }

    /// Matches suitable for the rating model. Everything is still aggregated.
    pub fn rateable(&self) -> bool {
        self.is_ranked()
            && self.duration >= MIN_RATED_DURATION
            && self.players.len() >= 10
            && self.players.iter().all(|p| p.leaver_status < 2)
            && self.radiant_heroes().len() == 5
            && self.dire_heroes().len() == 5
    }
}

#[derive(Debug, Clone)]
pub struct Hero {
    pub id: u16,
    pub name: String,
    pub localized_name: String,
    pub primary_attr: String,
    pub attack_type: String,
    pub roles: Vec<String>,
}

impl Hero {
    pub fn from_value(value: &Value) -> Result<Self> {
        let id = value
            .get("id")
            .and_then(Value::as_u64)
            .context("hero is missing id")? as u16;
        if id == 0 {
            bail!("hero has id 0");
        }
        let name = value
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let localized_name = value
            .get("localized_name")
            .and_then(Value::as_str)
            .unwrap_or(&name)
            .to_owned();
        let roles = value
            .get("roles")
            .and_then(Value::as_array)
            .map(|roles| {
                roles
                    .iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            id,
            name,
            localized_name,
            primary_attr: value
                .get("primary_attr")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            attack_type: value
                .get("attack_type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            roles,
        })
    }

    pub fn icon(&self) -> String {
        self.name
            .strip_prefix("npc_dota_hero_")
            .unwrap_or(&self.name)
            .to_owned()
    }

    pub fn row(&self, updated_at: u32) -> HeroRow {
        HeroRow {
            name: self.name.clone(),
            localized_name: self.localized_name.clone(),
            icon: self.icon(),
            primary_attr: self.primary_attr.clone(),
            attack_type: self.attack_type.clone(),
            roles: self.roles.clone(),
            updated_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeroRow {
    pub name: String,
    pub localized_name: String,
    pub icon: String,
    pub primary_attr: String,
    pub attack_type: String,
    pub roles: Vec<String>,
    pub updated_at: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MatchupCounts {
    pub games: u64,
    pub lo_wins: u64,
    pub lo_radiant_games: u64,
    pub lo_radiant_wins: u64,
}

impl MatchupCounts {
    pub fn add(&mut self, other: Self) {
        self.games = self.games.saturating_add(other.games);
        self.lo_wins = self.lo_wins.saturating_add(other.lo_wins);
        self.lo_radiant_games = self.lo_radiant_games.saturating_add(other.lo_radiant_games);
        self.lo_radiant_wins = self.lo_radiant_wins.saturating_add(other.lo_radiant_wins);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HeroStatCounts {
    pub games: u64,
    pub wins: u64,
}

impl HeroStatCounts {
    pub fn add(&mut self, other: Self) {
        self.games = self.games.saturating_add(other.games);
        self.wins = self.wins.saturating_add(other.wins);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SynergyCounts {
    pub games: u64,
    pub wins: u64,
}

impl SynergyCounts {
    pub fn add(&mut self, other: Self) {
        self.games = self.games.saturating_add(other.games);
        self.wins = self.wins.saturating_add(other.wins);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MatchupRow {
    pub hour: u32,
    pub hero_lo: u16,
    pub hero_hi: u16,
    pub counts: MatchupCounts,
}

#[derive(Debug, Clone, Copy)]
pub struct SynergyRow {
    pub hour: u32,
    pub hero_lo: u16,
    pub hero_hi: u16,
    pub counts: SynergyCounts,
}

#[derive(Debug, Clone, Copy)]
pub struct HeroStatRow {
    pub hour: u32,
    pub hero_id: u16,
    pub counts: HeroStatCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HourlyGameStats {
    pub all_matches: u64,
    pub ranked_ap_matches: u64,
    pub ranked_ap_duration_secs: u64,
    pub ranked_ap_hero_picks: u64,
}

impl HourlyGameStats {
    pub fn add(&mut self, other: Self) {
        self.all_matches = self.all_matches.saturating_add(other.all_matches);
        self.ranked_ap_matches = self
            .ranked_ap_matches
            .saturating_add(other.ranked_ap_matches);
        self.ranked_ap_duration_secs = self
            .ranked_ap_duration_secs
            .saturating_add(other.ranked_ap_duration_secs);
        self.ranked_ap_hero_picks = self
            .ranked_ap_hero_picks
            .saturating_add(other.ranked_ap_hero_picks);
    }
}

#[derive(Default)]
pub struct Accumulator {
    matchups: HashMap<(u32, u16, u16), MatchupCounts>,
    synergy: HashMap<(u32, u16, u16), SynergyCounts>,
    heroes: HashMap<(u32, u16), HeroStatCounts>,
    hourly_stats: HashMap<u32, HourlyGameStats>,
    game_modes: HashMap<(u32, u8, u8), u64>,
    ranked_heroes: HashMap<(u32, u16), HeroStatCounts>,
    pub matches: u64,
}

pub struct AccumulatedRows {
    pub matchups: Vec<MatchupRow>,
    pub synergy: Vec<SynergyRow>,
    pub hero_rows: Vec<HeroStatRow>,
    pub hourly_stats: Vec<(u32, HourlyGameStats)>,
    pub game_modes: Vec<(u32, u8, u8, u64)>,
    pub ranked_hero_rows: Vec<HeroStatRow>,
}

impl Accumulator {
    pub fn add(&mut self, game: &Match) {
        let hour = game.hour();
        let stats = self.hourly_stats.entry(hour).or_default();
        stats.all_matches = stats.all_matches.saturating_add(1);
        let mode_games = self
            .game_modes
            .entry((hour, game.lobby_type, game.game_mode))
            .or_default();
        *mode_games = mode_games.saturating_add(1);

        let radiant = game.radiant_heroes();
        let dire = game.dire_heroes();

        if game.is_ranked() {
            stats.ranked_ap_matches = stats.ranked_ap_matches.saturating_add(1);
            stats.ranked_ap_duration_secs = stats
                .ranked_ap_duration_secs
                .saturating_add(game.duration as u64);
            for (hero, is_radiant) in radiant
                .iter()
                .map(|h| (*h, true))
                .chain(dire.iter().map(|h| (*h, false)))
            {
                stats.ranked_ap_hero_picks = stats.ranked_ap_hero_picks.saturating_add(1);
                let entry = self.ranked_heroes.entry((hour, hero)).or_default();
                entry.games = entry.games.saturating_add(1);
                let won = (is_radiant && game.radiant_win) || (!is_radiant && !game.radiant_win);
                if won {
                    entry.wins = entry.wins.saturating_add(1);
                }
            }
        }

        if !game.rateable() {
            return;
        }
        self.matches += 1;

        for &r in &radiant {
            for &d in &dire {
                if r == d {
                    continue;
                }
                let lo = r.min(d);
                let hi = r.max(d);
                let entry = self.matchups.entry((hour, lo, hi)).or_default();
                entry.games += 1;
                if lo == r {
                    entry.lo_radiant_games += 1;
                    if game.radiant_win {
                        entry.lo_radiant_wins += 1;
                        entry.lo_wins += 1;
                    }
                } else if !game.radiant_win {
                    entry.lo_wins += 1;
                }
            }
        }

        for (team, won) in [
            (radiant.as_slice(), game.radiant_win),
            (dire.as_slice(), !game.radiant_win),
        ] {
            for (index, &hero_a) in team.iter().enumerate() {
                for &hero_b in &team[index + 1..] {
                    if hero_a == hero_b {
                        continue;
                    }
                    let lo = hero_a.min(hero_b);
                    let hi = hero_a.max(hero_b);
                    let entry = self.synergy.entry((hour, lo, hi)).or_default();
                    entry.games += 1;
                    if won {
                        entry.wins += 1;
                    }
                }
            }
        }

        for (hero, is_radiant) in radiant
            .iter()
            .map(|h| (*h, true))
            .chain(dire.iter().map(|h| (*h, false)))
        {
            let entry = self.heroes.entry((hour, hero)).or_default();
            entry.games += 1;
            let won = (is_radiant && game.radiant_win) || (!is_radiant && !game.radiant_win);
            if won {
                entry.wins += 1;
            }
        }
    }

    pub fn into_rows(self) -> AccumulatedRows {
        let mut matchups: Vec<MatchupRow> = self
            .matchups
            .into_iter()
            .map(|((hour, hero_lo, hero_hi), counts)| MatchupRow {
                hour,
                hero_lo,
                hero_hi,
                counts,
            })
            .collect();
        matchups.sort_by_key(|r| (r.hour, r.hero_lo, r.hero_hi));

        let mut synergy: Vec<SynergyRow> = self
            .synergy
            .into_iter()
            .map(|((hour, hero_lo, hero_hi), counts)| SynergyRow {
                hour,
                hero_lo,
                hero_hi,
                counts,
            })
            .collect();
        synergy.sort_by_key(|r| (r.hour, r.hero_lo, r.hero_hi));

        let mut hero_rows: Vec<HeroStatRow> = self
            .heroes
            .into_iter()
            .map(|((hour, hero_id), counts)| HeroStatRow {
                hour,
                hero_id,
                counts,
            })
            .collect();
        hero_rows.sort_by_key(|r| (r.hour, r.hero_id));

        let mut hourly_stats: Vec<(u32, HourlyGameStats)> = self.hourly_stats.into_iter().collect();
        hourly_stats.sort_by_key(|(hour, _)| *hour);

        let mut game_modes: Vec<(u32, u8, u8, u64)> = self
            .game_modes
            .into_iter()
            .map(|((hour, lobby_type, game_mode), games)| (hour, lobby_type, game_mode, games))
            .collect();
        game_modes.sort_by_key(|(hour, lobby_type, game_mode, _)| (*hour, *lobby_type, *game_mode));

        let mut ranked_hero_rows: Vec<HeroStatRow> = self
            .ranked_heroes
            .into_iter()
            .map(|((hour, hero_id), counts)| HeroStatRow {
                hour,
                hero_id,
                counts,
            })
            .collect();
        ranked_hero_rows.sort_by_key(|r| (r.hour, r.hero_id));

        AccumulatedRows {
            matchups,
            synergy,
            hero_rows,
            hourly_stats,
            game_modes,
            ranked_hero_rows,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CollectorStats {
    pub matches_stored: u64,
    pub latest_match_time: u32,
    pub latest_ingest_time: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CollectorState {
    pub cursor: Option<u64>,
    pub stats: CollectorStats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackfillState {
    /// Exclusive upper sequence boundary; backfill never stores at or above it.
    pub ceiling_seq: u64,
    /// Next exclusive upper boundary to process. `None` means complete.
    pub next_hi: Option<u64>,
    /// Oldest match start time that may be stored by backfill.
    pub min_start_time: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadSample {
    pub at_ms: u64,
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelRecord {
    pub computed_at: u32,
    pub patch: String,
    pub window_start: u32,
    pub window_end: u32,
    pub matches: u64,
    pub heroes: u32,
    pub radiant_advantage: f64,
    pub iterations: u8,
    pub converged: bool,
    pub log_likelihood: f64,
    pub lambda: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RatingRecord {
    pub hero_id: u16,
    pub rating: f64,
    pub rating_se: f64,
    pub games: u64,
    pub wins: u64,
    pub win_rate: f64,
    pub prev_rating: f64,
    pub delta: f64,
    pub rank: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotRecord {
    pub model: ModelRecord,
    pub ratings: Vec<RatingRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryRecord {
    pub rating: f64,
    pub rating_se: f64,
    pub games: u64,
    pub wins: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HistoryPoint {
    pub computed_at: u32,
    pub rating: f64,
    pub rating_se: f64,
    pub games: u64,
    pub wins: u64,
}

fn uint(value: &Value, field: &str) -> u64 {
    value
        .get(field)
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub fn fixture_match(match_id: u64, radiant_win: bool) -> Value {
        let mut players = Vec::new();
        for slot in 0..5u8 {
            players.push(json!({
                "account_id": 1000 + slot as u64,
                "player_slot": slot,
                "hero_id": slot + 1,
                "leaver_status": 0,
            }));
        }
        for slot in 0..5u8 {
            players.push(json!({
                "account_id": 2000 + slot as u64,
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
    fn parses_full_match() {
        let value = fixture_match(123, true);
        let game = Match::from_value(&value).unwrap();
        assert_eq!(game.duration, 2400);
        assert!(game.is_ranked());
        assert!(game.rateable());
        assert_eq!(game.radiant_heroes(), vec![1, 2, 3, 4, 5]);
        assert_eq!(game.dire_heroes(), vec![6, 7, 8, 9, 10]);
    }

    #[test]
    fn rejects_short_or_unranked_games() {
        let mut value = fixture_match(1, true);
        value["duration"] = json!(300);
        assert!(!Match::from_value(&value).unwrap().rateable());

        let mut value = fixture_match(2, true);
        value["lobby_type"] = json!(0);
        assert!(!Match::from_value(&value).unwrap().rateable());
    }

    #[test]
    fn rejects_match_without_result() {
        let mut value = fixture_match(1, true);
        value.as_object_mut().unwrap().remove("radiant_win");
        assert!(Match::from_value(&value).is_err());
    }

    #[test]
    fn accumulates_matchups_and_heroes() {
        let value = fixture_match(1, true);
        let game = Match::from_value(&value).unwrap();
        let mut acc = Accumulator::default();
        acc.add(&game);
        assert_eq!(acc.matches, 1);
        let (matchups, synergy, heroes) = {
            let rows = acc.into_rows();
            (rows.matchups, rows.synergy, rows.hero_rows)
        };
        assert_eq!(matchups.len(), 25);
        assert_eq!(synergy.len(), 20);
        assert_eq!(heroes.len(), 10);
        assert!(matchups.iter().all(|m| m.counts.games == 1));
        assert!(synergy.iter().all(|s| s.counts.games == 1));
        // Hero 1 and 2 are radiant teammates and won together.
        let radiant_pair = synergy
            .iter()
            .find(|s| s.hero_lo == 1 && s.hero_hi == 2)
            .unwrap();
        assert_eq!(radiant_pair.counts.wins, 1);
        // Hero 6 and 7 are dire teammates and lost together.
        let dire_pair = synergy
            .iter()
            .find(|s| s.hero_lo == 6 && s.hero_hi == 7)
            .unwrap();
        assert_eq!(dire_pair.counts.wins, 0);
        // Hero 1 is radiant and won all five cross-team pairs.
        let hero1 = matchups
            .iter()
            .find(|m| m.hero_lo == 1 && m.hero_hi == 6)
            .unwrap();
        assert_eq!(hero1.counts.lo_wins, 1);
        assert_eq!(hero1.counts.lo_radiant_games, 1);
        assert_eq!(hero1.counts.lo_radiant_wins, 1);
        let stat1 = heroes.iter().find(|h| h.hero_id == 1).unwrap();
        assert_eq!(stat1.counts.wins, 1);
        let stat6 = heroes.iter().find(|h| h.hero_id == 6).unwrap();
        assert_eq!(stat6.counts.wins, 0);
    }
}
