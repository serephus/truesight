use crate::ch::ClickHouse;
use crate::config::CollectorConfig;
use crate::model::{Accumulator, Match, RawMatchRow, StateRow};
use crate::steam::{Head, SteamClient, Throttle};
use crate::telegram::TelegramClient;
use anyhow::{Context, Result};
use clickhouse::Row;
use clickhouse::sql::Identifier;
use serde::Deserialize;
use serde::Serialize;
use std::collections::VecDeque;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

#[derive(Deserialize, Row)]
struct StateValue {
    value: String,
}

const HEAD_REFRESH: Duration = Duration::from_secs(600);
const HEAD_EXTRAPOLATION_LIMIT: Duration = Duration::from_secs(30 * 60);
const HEAD_RATE_SMOOTHING_SECS: f64 = 300.0;
const HEAD_HISTORY_RETENTION: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const HEAD_SAMPLES_KEY: &str = "head_samples";
const RATE_LIMIT_COOLDOWN: Duration = Duration::from_secs(30);
const RATE_LIMIT_RETRY: Duration = Duration::from_secs(10);
const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(300);
const GLOBAL_LIMIT_COOLDOWN: Duration = Duration::from_secs(60);
const RATE_PROBE_FACTOR: f64 = 1.10;
const RATE_LIMIT_RATE_FACTOR: f64 = 0.75;
const RATE_LIMIT_SAFE_FRACTION: f64 = 0.90;
const RATE_CAP_RECOVERY_DELAY: Duration = Duration::from_secs(60);
const RATE_CAP_RECOVERY_PERIOD: Duration = Duration::from_secs(60);
const RATE_CAP_RECOVERY_FACTOR: f64 = 1.05;
const CATCH_UP_HORIZON: Duration = Duration::from_secs(2 * 60 * 60);
const MIN_ERROR_BACKOFF: Duration = Duration::from_secs(5);
const MAX_ERROR_BACKOFF: Duration = Duration::from_secs(30);
const DEFAULT_STREAM_RATE_MPS: f64 = 1000.0 / 60.0;
const LAG_REPORT_RETRY: Duration = Duration::from_secs(600);

/// Discovers a request-rate ceiling that does not trigger Valve 429s.
///
/// The rate is in requests per second. Global 429 evidence gently reduces the
/// current rate and durable cap; while behind and outside the cooldown the rate
/// probes upward toward a lag-aware target. The cap also recovers quickly after
/// a quiet minute, so occasional global throttle events do not permanently
/// depress throughput. The interval safety clamps define the absolute
/// floor/ceiling.
#[derive(Debug, Clone)]
struct RateGovernor {
    rate: f64,
    min_rate: f64,
    max_rate: f64,
    absolute_max_rate: f64,
    last_rate_limit: Option<Instant>,
    last_cap_recovery: Option<Instant>,
}

impl RateGovernor {
    fn new(initial_interval: Duration, min_interval: Duration, max_interval: Duration) -> Self {
        let min_rate = 1.0 / max_interval.as_secs_f64().max(0.001);
        let max_rate = 1.0 / min_interval.as_secs_f64().max(0.001);
        let requested = 1.0 / initial_interval.as_secs_f64().max(0.001);
        Self {
            rate: requested.clamp(min_rate, max_rate),
            min_rate,
            max_rate,
            absolute_max_rate: max_rate,
            last_rate_limit: None,
            last_cap_recovery: None,
        }
    }

    fn rate(&self) -> f64 {
        self.rate
    }

    fn rate_cap(&self) -> f64 {
        self.max_rate
    }

    /// Only call this on global 429 evidence. A single per-key 429 is handled
    /// by the key pool and must not slow every other key down.
    fn on_rate_limit(&mut self, now: Instant) {
        // A 429 while running well below the cap is usually bursty retries or
        // a per-key quota, not evidence that the sustainable ceiling is low.
        // Only cut the durable cap when we were actually using it.
        let at_cap = self.rate >= self.max_rate * 0.85;
        if at_cap {
            let cap = (self.rate * RATE_LIMIT_SAFE_FRACTION).max(self.min_rate);
            self.max_rate = self.max_rate.min(cap);
        }
        self.rate = (self.rate * RATE_LIMIT_RATE_FACTOR)
            .max(self.min_rate)
            .min(self.max_rate);
        self.last_rate_limit = Some(now);
        self.last_cap_recovery = Some(now);
    }

    fn on_success(&mut self, behind: bool, target: f64, now: Instant) {
        self.recover_cap(now);

        let target = target.clamp(self.min_rate, self.max_rate);
        let cooling_down = self
            .last_rate_limit
            .map(|last| now.saturating_duration_since(last) < RATE_LIMIT_COOLDOWN)
            .unwrap_or(false);
        if cooling_down || !behind {
            // Never jump back up during the global 429 cooldown, and don't
            // raise the ceiling while already caught up.
            self.rate = self.rate.min(target);
            return;
        }
        if self.rate < target {
            self.rate = (self.rate * RATE_PROBE_FACTOR)
                .min(target)
                .min(self.max_rate);
        } else if self.rate > target {
            // The backlog no longer justifies extra pressure; settle down.
            self.rate = target;
        }
    }

    /// Request rate needed to keep up with the stream and drain the backlog
    /// over [`CATCH_UP_HORIZON`]. The durable cap remains the hard ceiling.
    fn target_rate(&self, stream_mps: f64, lag_matches: u64, batch_size: u32) -> f64 {
        let batch = batch_size.max(1) as f64;
        let catch_up = lag_matches as f64 / CATCH_UP_HORIZON.as_secs_f64();
        ((stream_mps.max(0.0) + catch_up) / batch).clamp(self.min_rate, self.max_rate)
    }

    fn recover_cap(&mut self, now: Instant) {
        let Some(last) = self.last_rate_limit else {
            return;
        };
        if now.saturating_duration_since(last) < RATE_CAP_RECOVERY_DELAY
            || self.max_rate >= self.absolute_max_rate
        {
            return;
        }

        // Recover 5% per quiet minute, all the way back to the interval-derived
        // maximum. The stricter global-429 classification below keeps this from
        // turning a sustained limit into a 429 storm.
        if self
            .last_cap_recovery
            .map(|last| now.saturating_duration_since(last) >= RATE_CAP_RECOVERY_PERIOD)
            .unwrap_or(true)
        {
            self.max_rate = (self.max_rate * RATE_CAP_RECOVERY_FACTOR).min(self.absolute_max_rate);
            self.last_cap_recovery = Some(now);
        }
    }

    fn mpm(&self, batch_size: u32) -> f64 {
        self.rate * batch_size as f64 * 60.0
    }
}

/// Serializes all Steam requests at the current rate and supports cooldowns.
#[derive(Debug)]
struct RequestGate {
    next: Instant,
    rate: f64,
}

impl RequestGate {
    fn new(rate: f64) -> Self {
        Self {
            next: Instant::now(),
            rate: rate.max(0.0001),
        }
    }

    fn set_rate(&mut self, rate: f64) {
        self.rate = rate.max(0.0001);
    }

    fn defer(&mut self, delay: Duration) {
        self.next = self.next.max(Instant::now() + delay);
    }

    async fn wait(&mut self, ct: &CancellationToken) -> bool {
        let now = Instant::now();
        if self.next > now && !sleep_until_or_cancel(ct, self.next).await {
            return false;
        }
        let now = Instant::now();
        self.next = now + Duration::from_secs_f64(1.0 / self.rate);
        true
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct HeadSample {
    at_ms: u64,
    seq: u64,
}

#[derive(Debug, Clone)]
struct HeadState {
    seq: Option<u64>,
    rate_mps: f64,
    sampled_at: Option<Instant>,
    /// Observed head positions, oldest first. Used to recover when the head
    /// actually reached the current cursor, which is the true wall-clock lag.
    history: VecDeque<HeadSample>,
}

impl HeadState {
    fn new(seq: Option<u64>) -> Self {
        Self {
            seq,
            rate_mps: DEFAULT_STREAM_RATE_MPS,
            sampled_at: None,
            history: VecDeque::new(),
        }
    }

    fn update(&mut self, head: Head, now: Instant, now_ms: u64) {
        if let Some(previous_seq) = self.seq
            && let Some(previous_at) = self.sampled_at
        {
            let elapsed = now.saturating_duration_since(previous_at).as_secs_f64();
            if elapsed > 1.0 && head.seq >= previous_seq {
                let instant_rate = (head.seq - previous_seq) as f64 / elapsed;
                let weight = (elapsed / (elapsed + HEAD_RATE_SMOOTHING_SECS)).clamp(0.1, 0.9);
                self.rate_mps = (1.0 - weight) * self.rate_mps + weight * instant_rate;
            }
        }
        self.seq = Some(self.seq.map_or(head.seq, |previous| previous.max(head.seq)));
        self.sampled_at = Some(now);
        self.remember(head.seq, now_ms);
    }

    /// Extrapolate the head between refreshes so the lag estimate does not go
    /// stale during the 10-minute sampling interval.
    fn estimated_seq(&self, now: Instant) -> Option<u64> {
        let seq = self.seq?;
        let sampled_at = self.sampled_at?;
        let elapsed = now.saturating_duration_since(sampled_at);
        if elapsed > HEAD_EXTRAPOLATION_LIMIT {
            // The head sample is too old to trust; report unknown so the
            // collector errs on the side of catching up.
            return None;
        }
        Some(seq.saturating_add((elapsed.as_secs_f64() * self.rate_mps) as u64))
    }

    /// Snap the head to a known-good sequence. Used when the history stream
    /// returns repeated empty batches, which is stronger evidence than a stale
    /// extrapolated head.
    fn anchor(&mut self, seq: u64, now: Instant, now_ms: u64) {
        // Drop any samples at or beyond the anchored sequence; they came from
        // the stale extrapolation that just proved wrong.
        self.history.retain(|sample| sample.seq < seq);
        self.remember(seq, now_ms);
        self.seq = Some(seq);
        self.sampled_at = Some(now);
    }

    fn lag_matches(&self, cursor: u64, now: Instant) -> Option<u64> {
        self.estimated_seq(now)
            .map(|seq| seq.saturating_sub(cursor))
    }

    /// Wall-clock lag with no dependence on the current stream rate.
    ///
    /// When the cursor is covered by the observed head history, find when the
    /// head was at that sequence and subtract from `now`. This stays stable
    /// across the day/night change in stream rate. The rate-based estimate is
    /// only used when the cursor predates the retained history (for example
    /// immediately after a restart).
    fn lag_seconds(&self, cursor: u64, now: Instant, now_ms: u64) -> Option<f64> {
        if let Some(lag) = self.true_lag_seconds(cursor, now_ms) {
            return Some(lag);
        }
        let lag_matches = self.lag_matches(cursor, now)? as f64;
        let rate = self.history_rate_mps().unwrap_or(self.rate_mps);
        (rate > 0.0).then_some(lag_matches / rate)
    }

    fn true_lag_seconds(&self, cursor: u64, now_ms: u64) -> Option<f64> {
        let first = self.history.front()?;
        if cursor < first.seq {
            return None;
        }

        let mut previous: Option<HeadSample> = None;
        for sample in &self.history {
            if sample.seq >= cursor {
                let Some(previous) = previous else {
                    // Cursor is exactly the oldest retained sample.
                    return Some(now_ms.saturating_sub(sample.at_ms) as f64 / 1000.0);
                };
                let span = sample.seq - previous.seq;
                let offset = cursor - previous.seq;
                let elapsed_ms = sample.at_ms.saturating_sub(previous.at_ms);
                let reached_ms =
                    previous.at_ms as f64 + elapsed_ms as f64 * (offset as f64 / span as f64);
                return Some((now_ms as f64 - reached_ms).max(0.0) / 1000.0);
            }
            previous = Some(*sample);
        }
        None
    }

    fn history_rate_mps(&self) -> Option<f64> {
        let first = self.history.front()?;
        let last = self.history.back()?;
        if last.seq <= first.seq {
            return None;
        }
        let elapsed = last.at_ms.saturating_sub(first.at_ms) as f64 / 1000.0;
        (elapsed > 0.0).then_some((last.seq - first.seq) as f64 / elapsed)
    }

    /// Keep only strictly advancing samples; a stale head response must not
    /// make the history look like the stream moved backwards.
    fn remember(&mut self, seq: u64, now_ms: u64) {
        if self.history.back().is_some_and(|last| seq <= last.seq) {
            return;
        }
        self.history.push_back(HeadSample { at_ms: now_ms, seq });
        let retention_ms = HEAD_HISTORY_RETENTION.as_millis() as u64;
        while self
            .history
            .front()
            .is_some_and(|first| now_ms.saturating_sub(first.at_ms) > retention_ms)
        {
            self.history.pop_front();
        }
    }

    fn snapshot(&self) -> Vec<HeadSample> {
        self.history.iter().copied().collect()
    }

    /// Restore persisted samples after a restart so the lag calculation can use
    /// wall-clock head history immediately instead of falling back to a
    /// rate-based estimate.
    fn restore(&mut self, mut rows: Vec<HeadSample>, now_ms: u64) {
        rows.sort_by_key(|row| row.at_ms);
        self.history.clear();
        let retention_ms = HEAD_HISTORY_RETENTION.as_millis() as u64;
        for row in rows {
            if row.at_ms > now_ms {
                continue;
            }
            if now_ms - row.at_ms > retention_ms {
                continue;
            }
            if self.history.back().is_some_and(|last| row.seq <= last.seq) {
                continue;
            }
            self.history.push_back(row);
        }
    }

    fn rate_mps(&self) -> f64 {
        self.rate_mps
    }
}

/// Tracks individual key 429 hits across logical calls.
#[derive(Debug)]
struct ThrottleTracker {
    hits: Vec<(Instant, u64, usize)>,
    next_call: u64,
    last_global_limit: Option<Instant>,
    key_count: usize,
}

impl ThrottleTracker {
    fn new(key_count: usize) -> Self {
        Self {
            hits: Vec::new(),
            next_call: 0,
            last_global_limit: None,
            key_count,
        }
    }

    /// A single logical call is one piece of evidence, even if its internal
    /// retries happen to hit multiple keys. Global evidence requires every
    /// configured key to be throttled within the window across repeated calls.
    /// Isolated hits on one weak key stay per-key and are handled by the pool.
    fn observe(&mut self, throttle: &Throttle, now: Instant) -> bool {
        if !throttle.is_limited() {
            return false;
        }
        let call = self.next_call;
        self.next_call = self.next_call.wrapping_add(1);
        for key in throttle.keys() {
            self.hits.push((now, call, *key));
        }
        self.hits
            .retain(|(at, _, _)| now.saturating_duration_since(*at) <= RATE_LIMIT_WINDOW);

        let evidence: Vec<(Instant, u64, usize)> = self
            .hits
            .iter()
            .filter(|(at, _, _)| self.last_global_limit.is_none_or(|last| *at > last))
            .copied()
            .collect();
        let mut calls: Vec<u64> = evidence.iter().map(|(_, call, _)| *call).collect();
        calls.sort_unstable();
        calls.dedup();
        let mut keys: Vec<usize> = evidence.iter().map(|(_, _, key)| *key).collect();
        keys.sort_unstable();
        keys.dedup();

        let all_keys = calls.len() >= 2 && self.key_count > 0 && keys.len() >= self.key_count;
        let allowed = self
            .last_global_limit
            .map(|last| now.saturating_duration_since(last) >= GLOBAL_LIMIT_COOLDOWN)
            .unwrap_or(true);

        if all_keys && allowed {
            self.last_global_limit = Some(now);
            true
        } else {
            false
        }
    }

    fn recent_keys(&self, now: Instant) -> Vec<usize> {
        let mut keys: Vec<usize> = self
            .hits
            .iter()
            .filter(|(at, _, _)| now.saturating_duration_since(*at) <= RATE_LIMIT_WINDOW)
            .map(|(_, _, key)| *key)
            .collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}

fn error_backoff(consecutive_errors: u32) -> Duration {
    let seconds = MIN_ERROR_BACKOFF
        .as_secs()
        .saturating_mul(1u64 << consecutive_errors.min(4));
    Duration::from_secs(seconds.min(MAX_ERROR_BACKOFF.as_secs()))
}

/// Applies 429 evidence from one Steam call.
///
/// Global/repeated evidence lowers the governor cap. A single key being
/// throttled while another key completes the call does not slow the whole
/// collector; only a failed call gets a short retry delay in that case.
fn assess_throttle(
    throttle: &Throttle,
    succeeded: bool,
    tracker: &mut ThrottleTracker,
    governor: &mut RateGovernor,
    gate: &mut RequestGate,
    now: Instant,
) -> bool {
    if !throttle.is_limited() {
        return false;
    }
    let global = tracker.observe(throttle, now);
    debug!(
        call_keys = ?throttle.keys(),
        tracked_keys = ?tracker.recent_keys(now),
        global,
        "assessed throttle evidence"
    );
    if global {
        governor.on_rate_limit(now);
    }
    if !succeeded {
        gate.defer(if global {
            RATE_LIMIT_COOLDOWN
        } else {
            RATE_LIMIT_RETRY
        });
    }
    global
}

/// Accumulates lag samples between scheduled daily Telegram reports.
#[derive(Debug)]
struct LagReportState {
    interval: Duration,
    next_report: Instant,
    max_lag_seconds: Option<f64>,
    max_lag_matches: Option<u64>,
    max_lag_at: Option<u64>,
    current_lag_seconds: Option<f64>,
    current_lag_matches: Option<u64>,
    observed: u64,
    unknown: u64,
    cursor: u64,
}

impl LagReportState {
    fn new(interval: Duration, now: Instant) -> Self {
        Self {
            interval,
            next_report: now + interval,
            max_lag_seconds: None,
            max_lag_matches: None,
            max_lag_at: None,
            current_lag_seconds: None,
            current_lag_matches: None,
            observed: 0,
            unknown: 0,
            cursor: 0,
        }
    }

    fn observe(&mut self, lag_matches: Option<u64>, lag_seconds: Option<f64>, cursor: u64) {
        self.cursor = cursor;
        self.current_lag_matches = lag_matches;
        self.current_lag_seconds = lag_seconds;
        let (Some(matches), Some(seconds)) = (lag_matches, lag_seconds) else {
            self.unknown = self.unknown.saturating_add(1);
            return;
        };
        self.observed = self.observed.saturating_add(1);
        if self.max_lag_matches.is_none_or(|max| matches > max) {
            self.max_lag_matches = Some(matches);
        }
        if self.max_lag_seconds.is_none_or(|max| seconds > max) {
            self.max_lag_seconds = Some(seconds);
            self.max_lag_at = Some(now_secs() as u64);
        }
    }

    fn is_due(&self, now: Instant) -> bool {
        now >= self.next_report
    }

    fn message(&self) -> String {
        let mut message = String::from("Truesight collector lag report\n");
        match self.max_lag_seconds {
            Some(seconds) => {
                message.push_str(&format!(
                    "Max time lag: {} ({} matches)\n",
                    format_duration(seconds.round() as u64),
                    self.max_lag_matches.unwrap_or(0)
                ));
                if let Some(at) = self.max_lag_at {
                    message.push_str(&format!("Observed at: unix {at}\n"));
                }
            }
            None => message.push_str("Max time lag: unknown (no head sample in the window)\n"),
        }
        match self.current_lag_seconds {
            Some(seconds) => message.push_str(&format!(
                "Current time lag: {} ({} matches)\n",
                format_duration(seconds.round() as u64),
                self.current_lag_matches.unwrap_or(0)
            )),
            None => message.push_str("Current time lag: unknown (no head sample at report time)\n"),
        }
        message.push_str(&format!(
            "Samples: {} known, {} unknown\n",
            self.observed, self.unknown
        ));
        message.push_str(&format!("Cursor: {}", self.cursor));
        message
    }

    fn mark_sent(&mut self, now: Instant) {
        self.next_report = now + self.interval;
        self.max_lag_seconds = None;
        self.max_lag_matches = None;
        self.max_lag_at = None;
        self.current_lag_seconds = None;
        self.current_lag_matches = None;
        self.observed = 0;
        self.unknown = 0;
    }

    fn mark_failed(&mut self, now: Instant) {
        self.next_report = now + LAG_REPORT_RETRY.min(self.interval);
    }
}

fn format_duration(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    if hours > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds}s")
    } else {
        format!("{seconds}s")
    }
}

pub async fn run(
    ch: ClickHouse,
    steam: SteamClient,
    cfg: CollectorConfig,
    ct: CancellationToken,
) -> Result<()> {
    let mut cursor = match load_cursor(&ch).await? {
        Some(cursor) => {
            info!(cursor, "resuming collector from checkpoint");
            cursor
        }
        None => {
            let cursor = match cfg.start_seq {
                Some(cursor) => cursor,
                None => loop {
                    if ct.is_cancelled() {
                        return Ok(());
                    }
                    match steam.fetch_latest_sequence().await {
                        Ok(cursor) => break cursor,
                        Err(error) => {
                            warn!(error = %format!("{error:#}"), "failed to determine startup sequence, retrying");
                            if !sleep_or_cancel(&ct, Duration::from_secs(10)).await {
                                return Ok(());
                            }
                        }
                    }
                },
            };
            save_cursor(&ch, cursor).await?;
            info!(cursor, "starting collector at sequence");
            cursor
        }
    };

    let mut governor = RateGovernor::new(
        cfg.poll_interval,
        cfg.min_poll_interval,
        cfg.max_poll_interval,
    );
    let mut gate = RequestGate::new(governor.rate());
    let mut head = HeadState::new(Some(cursor));
    let restored = load_head_history(&ch).await;
    let now_ms = now_millis();
    let restored_samples = restored.len();
    head.restore(restored, now_ms);
    if restored_samples > 0 {
        info!(
            loaded = restored_samples,
            kept = head.history.len(),
            "restored collector head history"
        );
    }
    let mut last_head_refresh: Option<Instant> = None;
    let mut consecutive_errors = 0u32;
    let mut consecutive_empty = 0u32;
    let mut throttle_tracker = ThrottleTracker::new(steam.key_count());

    let mut lag_reporter = if cfg.lag_report.enabled {
        let telegram = cfg
            .lag_report
            .telegram
            .as_ref()
            .context("lag reporting is enabled but no Telegram configuration is available")?;
        let reporter = (
            TelegramClient::new(telegram)?,
            LagReportState::new(cfg.lag_report.interval, Instant::now()),
        );
        info!(
            interval_secs = cfg.lag_report.interval.as_secs(),
            "daily lag reporting enabled"
        );
        Some(reporter)
    } else {
        None
    };

    info!(
        cursor,
        request_rate = governor.rate(),
        rate_cap = governor.rate_cap(),
        mpm = governor.mpm(cfg.batch_size),
        "collector rate initialized"
    );

    loop {
        if ct.is_cancelled() {
            break;
        }

        if last_head_refresh
            .map(|last| last.elapsed() >= HEAD_REFRESH)
            .unwrap_or(true)
        {
            if !gate.wait(&ct).await {
                break;
            }
            let response = steam.fetch_head().await;
            let now = Instant::now();
            let limited = response.throttle.is_limited();
            let global = assess_throttle(
                &response.throttle,
                response.result.is_ok(),
                &mut throttle_tracker,
                &mut governor,
                &mut gate,
                now,
            );
            if limited && !global {
                debug!(
                    keys = ?response.throttle.keys(),
                    "per-key rate limit on head request; continuing"
                );
            }
            match response.result {
                Ok(update) => {
                    head.update(update, now, now_millis());
                    persist_head_history(&ch, &head).await;
                    consecutive_empty = 0;
                    debug!(
                        head_seq = update.seq,
                        head_start_time = update.start_time,
                        head_rate_mps = head.rate_mps(),
                        lag_matches = head.lag_matches(cursor, now).unwrap_or(0),
                        request_rate = governor.rate(),
                        "refreshed steam head"
                    );
                }
                Err(error) => {
                    warn!(
                        error = %format!("{error:#}"),
                        limited,
                        global,
                        last_known_seq = head.seq,
                        "failed to refresh steam head; keeping the last known sequence"
                    );
                }
            }
            last_head_refresh = Some(now);
        }

        let now = Instant::now();
        let now_ms = now_millis();
        let lag_matches = head.lag_matches(cursor, now);
        // The report only accepts true wall-clock lag. If the cursor predates
        // the retained history, report unknown instead of a rate-based guess.
        let reported_lag_seconds = head.true_lag_seconds(cursor, now_ms);
        if let Some((telegram, state)) = lag_reporter.as_mut() {
            state.observe(lag_matches, reported_lag_seconds, cursor);
            if state.is_due(now) {
                let message = state.message();
                let max_lag_seconds = state.max_lag_seconds;
                match telegram.send_message(&message).await {
                    Ok(()) => {
                        info!(
                            max_lag_seconds = max_lag_seconds.unwrap_or(0.0),
                            "sent daily lag report via Telegram"
                        );
                        state.mark_sent(Instant::now());
                    }
                    Err(error) => {
                        warn!(
                            error = %format!("{error:#}"),
                            "failed to send daily lag report via Telegram; will retry"
                        );
                        state.mark_failed(Instant::now());
                    }
                }
            }
        }
        let mut behind = lag_matches.map(|lag| lag > 0).unwrap_or(true);
        let mut target_rate = match lag_matches {
            Some(lag) => governor.target_rate(head.rate_mps(), lag, cfg.batch_size),
            None => governor.rate_cap(),
        };
        let effective_rate = governor.rate().min(target_rate);
        gate.set_rate(effective_rate);

        if !gate.wait(&ct).await {
            break;
        }

        let response = steam
            .fetch_by_sequence(cursor.saturating_add(1), cfg.batch_size)
            .await;
        let now = Instant::now();
        let limited = response.throttle.is_limited();
        let global = assess_throttle(
            &response.throttle,
            response.result.is_ok(),
            &mut throttle_tracker,
            &mut governor,
            &mut gate,
            now,
        );
        if limited && !global {
            debug!(
                keys = ?response.throttle.keys(),
                "per-key rate limit on history request; continuing"
            );
        }

        match response.result {
            Ok(matches) if matches.is_empty() => {
                consecutive_errors = 0;
                if behind {
                    // A stale/extrapolated head can make us look behind while
                    // the stream is already caught up. Two empty batches are
                    // stronger evidence than the estimate, so re-anchor the
                    // head and stop polling at catch-up speed.
                    consecutive_empty = consecutive_empty.saturating_add(1);
                    if consecutive_empty >= 2 {
                        head.anchor(cursor, now, now_millis());
                        persist_head_history(&ch, &head).await;
                        consecutive_empty = 0;
                        behind = false;
                        target_rate = governor.target_rate(head.rate_mps(), 0, cfg.batch_size);
                        debug!(
                            cursor,
                            "history stream is empty; re-anchored head at cursor"
                        );
                    }
                    gate.defer(MIN_ERROR_BACKOFF);
                } else {
                    consecutive_empty = 0;
                }
                governor.on_success(behind, target_rate, now);
                debug!(
                    cursor,
                    fetched = 0,
                    request_rate = effective_rate,
                    mpm = effective_rate * cfg.batch_size as f64 * 60.0,
                    lag_matches = lag_matches.unwrap_or(0),
                    lag_secs = reported_lag_seconds.unwrap_or(0.0),
                    behind,
                    limited,
                    "no new matches from the steam sequence stream"
                );
            }
            Ok(matches) => {
                let batch_end = matches
                    .iter()
                    .filter_map(|m| m.get("match_seq_num").and_then(|v| v.as_u64()))
                    .max()
                    .unwrap_or(cursor);
                if batch_end <= cursor {
                    warn!(
                        cursor,
                        batch_end,
                        lag_matches = lag_matches.unwrap_or(0),
                        "Steam returned a non-advancing sequence batch; backing off"
                    );
                    gate.defer(error_backoff(consecutive_errors));
                    consecutive_errors = consecutive_errors.saturating_add(1);
                    continue;
                }

                let token = format!("{}-{}", cursor.saturating_add(1), batch_end);
                let (stored, rated) = match store_batch(&ch, &matches, &token).await {
                    Ok(result) => result,
                    Err(error) => {
                        warn!(
                            error = %format!("{error:#}"),
                            token,
                            lag_matches = lag_matches.unwrap_or(0),
                            "failed to store batch, will retry"
                        );
                        gate.defer(error_backoff(consecutive_errors));
                        consecutive_errors = consecutive_errors.saturating_add(1);
                        continue;
                    }
                };

                cursor = batch_end.max(cursor);
                if let Err(error) = save_cursor(&ch, cursor).await {
                    warn!(
                        error = %format!("{error:#}"),
                        cursor,
                        lag_matches = lag_matches.unwrap_or(0),
                        "failed to save collector checkpoint, will retry"
                    );
                    gate.defer(error_backoff(consecutive_errors));
                    consecutive_errors = consecutive_errors.saturating_add(1);
                    continue;
                }

                consecutive_errors = 0;
                consecutive_empty = 0;
                let lag_after = head.lag_matches(cursor, now);
                let behind_after = lag_after.map(|lag| lag > 0).unwrap_or(true);
                let target_after = match lag_after {
                    Some(lag) => governor.target_rate(head.rate_mps(), lag, cfg.batch_size),
                    None => governor.rate_cap(),
                };
                governor.on_success(behind_after, target_after, now);
                debug!(
                    cursor,
                    fetched = matches.len(),
                    stored,
                    rated,
                    request_rate = effective_rate,
                    ceiling_rate = governor.rate(),
                    rate_cap = governor.rate_cap(),
                    mpm = effective_rate * cfg.batch_size as f64 * 60.0,
                    ceiling_mpm = governor.mpm(cfg.batch_size),
                    lag_matches = lag_after.unwrap_or(0),
                    lag_secs = head.lag_seconds(cursor, now, now_millis()).unwrap_or(0.0),
                    behind = behind_after,
                    limited,
                    global,
                    "stored sequence batch"
                );
            }
            Err(error) => {
                if limited {
                    warn!(
                        error = %format!("{error:#}"),
                        request_rate = governor.rate(),
                        global,
                        lag_matches = lag_matches.unwrap_or(0),
                        "Steam rate limited the request; backing off"
                    );
                } else {
                    let delay = error_backoff(consecutive_errors);
                    consecutive_errors = consecutive_errors.saturating_add(1);
                    gate.defer(delay);
                    warn!(
                        error = %format!("{error:#}"),
                        delay_ms = delay.as_millis(),
                        lag_matches = lag_matches.unwrap_or(0),
                        "Steam request failed; backing off"
                    );
                }
            }
        }
    }

    info!(cursor, "collector stopped");
    Ok(())
}

async fn store_batch(
    ch: &ClickHouse,
    values: &[serde_json::Value],
    token: &str,
) -> Result<(usize, usize)> {
    let fetched_at = now_secs();
    let mut raw_rows = Vec::new();
    let mut games = Vec::new();
    let mut malformed = 0usize;
    for value in values {
        match Match::from_value(value) {
            Ok(game) if game.is_ranked() => games.push(game),
            Ok(_) => {}
            Err(error) => {
                malformed = malformed.saturating_add(1);
                debug!(error = %format!("{error:#}"), "skipping malformed match");
                raw_rows.push(RawMatchRow::capture(
                    value,
                    fetched_at,
                    format!("{error:#}"),
                ));
            }
        }
    }
    if malformed > 0 {
        warn!(
            token,
            malformed,
            stored = games.len(),
            "failed to parse matches; raw payloads retained for reparse"
        );
    }

    // Persist payloads that produced no structured rows first, so a later
    // parser fix can recover them without asking Steam again.
    ch.insert("raw_matches", &raw_rows, Some(&format!("{token}-raw")))
        .await
        .context("failed to insert raw matches")?;

    let rated = store_games(ch, &games, token).await?;
    Ok((games.len(), rated))
}

async fn store_games(ch: &ClickHouse, games: &[Match], token: &str) -> Result<usize> {
    if games.is_empty() {
        return Ok(0);
    }

    let match_rows: Vec<_> = games.iter().map(Match::match_row).collect();
    let player_rows: Vec<_> = games.iter().flat_map(Match::player_rows).collect();
    let mut accumulator = Accumulator::default();
    for game in games {
        accumulator.add(game);
    }
    let rated = accumulator.matches;
    let (matchup_rows, hero_rows) = accumulator.into_rows();

    ch.insert("matches", &match_rows, Some(token))
        .await
        .context("failed to insert matches")?;
    ch.insert("match_players", &player_rows, Some(token))
        .await
        .context("failed to insert match players")?;
    ch.insert(
        "hero_matchups_hourly",
        &matchup_rows,
        Some(&format!("{token}-mu")),
    )
    .await
    .context("failed to insert matchup aggregates")?;
    ch.insert(
        "hero_stats_hourly",
        &hero_rows,
        Some(&format!("{token}-hs")),
    )
    .await
    .context("failed to insert hero aggregates")?;

    Ok(rated as usize)
}

/// Re-run the current parser over payloads that previously failed.
///
/// This only touches raw matches without structured rows, so it cannot
/// double-count hourly aggregates. Rows that still fail are left in place and
/// retried on the next start.
pub async fn reparse(ch: &ClickHouse, ct: &CancellationToken) -> Result<()> {
    const PAGE: u64 = 500;

    let mut last_seq = 0u64;
    let mut last_id = 0u64;
    let mut repaired = 0usize;
    let mut stored = 0usize;

    loop {
        if ct.is_cancelled() {
            return Ok(());
        }
        let rows: Vec<RawMatchRow> = ch
            .query_with(
                "SELECT match_seq_num, match_id, start_time, fetched_at, parse_error, raw \
                 FROM ? FINAL \
                 WHERE parse_error != '' \
                   AND (match_seq_num > ? OR (match_seq_num = ? AND match_id > ?)) \
                 ORDER BY match_seq_num, match_id LIMIT ?",
                |query| {
                    query
                        .bind(Identifier(&ch.table("raw_matches")))
                        .bind(last_seq)
                        .bind(last_seq)
                        .bind(last_id)
                        .bind(PAGE)
                },
            )
            .await?;
        if rows.is_empty() {
            break;
        }

        let page_len = rows.len();
        let first_seq = rows[0].match_seq_num;
        last_seq = rows[page_len - 1].match_seq_num;
        last_id = rows[page_len - 1].match_id;
        let fetched_at = now_secs();

        let mut games = Vec::new();
        let mut parsed_rows = Vec::new();
        for row in rows {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&row.raw) else {
                continue;
            };
            let Ok(game) = Match::from_value(&value) else {
                continue;
            };
            if game.is_ranked() {
                games.push(game);
            }
            parsed_rows.push(RawMatchRow {
                fetched_at,
                parse_error: String::new(),
                ..row
            });
        }

        if !games.is_empty() {
            let token = format!("reparse-{first_seq}-{last_seq}");
            store_games(ch, &games, &token).await?;
            stored = stored.saturating_add(games.len());
        }
        if !parsed_rows.is_empty() {
            ch.insert(
                "raw_matches",
                &parsed_rows,
                Some(&format!("reparse-raw-{last_seq}-{fetched_at}")),
            )
            .await
            .context("failed to mark reparsed matches")?;
            repaired = repaired.saturating_add(parsed_rows.len());
        }
        if (page_len as u64) < PAGE {
            break;
        }
    }

    if repaired > 0 || stored > 0 {
        info!(repaired, stored, "reparsed previously failed raw matches");
    } else {
        debug!("no previously failed raw matches to reparse");
    }
    Ok(())
}

/// Runs the one-shot reparse, then waits for shutdown.
///
/// The supervisor treats any task that returns `Ok(())` as an unexpected
/// exit, so a task with nothing to do must not finish on its own.
pub async fn reparse_then_wait(ch: &ClickHouse, ct: &CancellationToken) -> Result<()> {
    if let Err(error) = reparse(ch, ct).await {
        warn!(
            error = %format!("{error:#}"),
            "failed to reparse stored raw matches"
        );
    }
    ct.cancelled().await;
    Ok(())
}

async fn load_head_history(ch: &ClickHouse) -> Vec<HeadSample> {
    let rows: Result<Vec<StateValue>> = ch
        .query_with(
            "SELECT value FROM ? WHERE key = ? ORDER BY updated_at DESC LIMIT 1",
            |query| {
                query
                    .bind(Identifier(&ch.table("collector_state")))
                    .bind(HEAD_SAMPLES_KEY)
            },
        )
        .await;
    let rows = match rows {
        Ok(rows) => rows,
        Err(error) => {
            warn!(
                error = %format!("{error:#}"),
                "failed to load collector head history; lag will use the rate fallback until enough samples are collected"
            );
            return Vec::new();
        }
    };
    let Some(row) = rows.into_iter().next() else {
        return Vec::new();
    };
    match serde_json::from_str::<Vec<HeadSample>>(&row.value) {
        Ok(samples) => samples,
        Err(error) => {
            warn!(
                error = %format!("{error:#}"),
                "failed to parse persisted collector head history"
            );
            Vec::new()
        }
    }
}

async fn persist_head_history(ch: &ClickHouse, head: &HeadState) {
    let samples = head.snapshot();
    if samples.is_empty() {
        return;
    }
    let value = match serde_json::to_string(&samples) {
        Ok(value) => value,
        Err(error) => {
            warn!(
                error = %format!("{error:#}"),
                "failed to serialize collector head history"
            );
            return;
        }
    };
    let row = StateRow {
        key: HEAD_SAMPLES_KEY.into(),
        value,
        updated_at: now_millis(),
    };
    if let Err(error) = ch.insert("collector_state", &[row], None).await {
        warn!(
            error = %format!("{error:#}"),
            "failed to save collector head history"
        );
    }
}

async fn load_cursor(ch: &ClickHouse) -> Result<Option<u64>> {
    let rows: Vec<StateValue> = ch
        .query_with(
            "SELECT value FROM ? WHERE key = ? ORDER BY updated_at DESC LIMIT 1",
            |query| {
                query
                    .bind(Identifier(&ch.table("collector_state")))
                    .bind("last_seq")
            },
        )
        .await?;
    Ok(rows
        .into_iter()
        .next()
        .and_then(|row| row.value.parse::<u64>().ok()))
}

async fn save_cursor(ch: &ClickHouse, cursor: u64) -> Result<()> {
    let row = StateRow {
        key: "last_seq".into(),
        value: cursor.to_string(),
        updated_at: now_millis(),
    };
    ch.insert("collector_state", &[row], None).await
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn now_secs() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32
}

async fn sleep_or_cancel(ct: &CancellationToken, duration: Duration) -> bool {
    tokio::select! {
        _ = ct.cancelled() => false,
        _ = tokio::time::sleep(duration) => true,
    }
}

async fn sleep_until_or_cancel(ct: &CancellationToken, deadline: Instant) -> bool {
    tokio::select! {
        _ = ct.cancelled() => false,
        _ = tokio::time::sleep_until(deadline) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn governor() -> RateGovernor {
        RateGovernor::new(
            Duration::from_secs(5),
            Duration::from_secs(2),
            Duration::from_secs(30),
        )
    }

    const TEST_EPOCH_MS: u64 = 1_800_000_000_000;

    fn test_ms(origin: Instant, at: Instant) -> u64 {
        TEST_EPOCH_MS + at.saturating_duration_since(origin).as_millis() as u64
    }

    fn at_cap_governor() -> RateGovernor {
        let mut governor = governor();
        let now = Instant::now();
        for _ in 0..100 {
            governor.on_success(true, 0.5, now);
        }
        assert!((governor.rate() - governor.rate_cap()).abs() < 1e-9);
        governor
    }

    #[test]
    fn initial_rate_is_derived_from_interval() {
        assert!((governor().rate() - 0.2).abs() < 1e-9);
    }

    #[test]
    fn rate_limit_reduces_the_rate() {
        let mut governor = governor();
        governor.on_rate_limit(Instant::now());
        assert!((governor.rate() - 0.15).abs() < 1e-9);
    }

    #[test]
    fn global_limit_reduces_rate_and_cap_gently() {
        let mut governor = at_cap_governor();
        governor.on_rate_limit(Instant::now());
        assert!((governor.rate() - 0.5 * RATE_LIMIT_RATE_FACTOR).abs() < 1e-9);
        assert!((governor.rate_cap() - 0.5 * RATE_LIMIT_SAFE_FRACTION).abs() < 1e-9);
    }

    #[test]
    fn rate_probes_by_ten_percent_per_successful_batch() {
        let mut governor = governor();
        let now = Instant::now();
        governor.on_success(true, 0.5, now);
        assert!((governor.rate() - 0.22).abs() < 1e-9);
        governor.on_success(true, 0.5, now);
        assert!((governor.rate() - 0.242).abs() < 1e-9);
    }

    #[test]
    fn rate_limit_sets_a_durable_cap() {
        let mut governor = at_cap_governor();
        let now = Instant::now();
        governor.on_rate_limit(now);
        let cap = governor.rate_cap();
        assert!(cap < 0.5);
        for _ in 0..100 {
            governor.on_success(
                true,
                0.5,
                now + RATE_LIMIT_COOLDOWN + Duration::from_secs(1),
            );
        }
        assert!(governor.rate() <= cap);
    }

    #[test]
    fn cap_recovers_after_a_quiet_period() {
        let mut governor = at_cap_governor();
        let now = Instant::now();
        governor.on_rate_limit(now);
        let cap = governor.rate_cap();
        governor.on_success(
            false,
            0.0,
            now + RATE_CAP_RECOVERY_DELAY - Duration::from_secs(1),
        );
        assert_eq!(governor.rate_cap(), cap);
        governor.on_success(
            false,
            0.0,
            now + RATE_CAP_RECOVERY_DELAY + Duration::from_secs(1),
        );
        assert!(governor.rate_cap() > cap);
    }

    #[test]
    fn cap_recovers_by_five_percent_per_quiet_minute() {
        let mut governor = at_cap_governor();
        let now = Instant::now();
        governor.on_rate_limit(now);
        let cap = governor.rate_cap();
        governor.on_success(false, 0.0, now + RATE_CAP_RECOVERY_DELAY);
        let after_first = governor.rate_cap();
        assert!((after_first - cap * RATE_CAP_RECOVERY_FACTOR).abs() < 1e-9);
        governor.on_success(
            false,
            0.0,
            now + RATE_CAP_RECOVERY_DELAY + RATE_CAP_RECOVERY_PERIOD,
        );
        assert!(governor.rate_cap() > after_first);
    }

    #[test]
    fn cap_recovery_is_bounded_by_absolute_max() {
        let mut governor = at_cap_governor();
        let now = Instant::now();
        governor.on_rate_limit(now);
        for index in 1..=2000 {
            governor.on_success(
                false,
                0.0,
                now + RATE_CAP_RECOVERY_DELAY + RATE_CAP_RECOVERY_PERIOD * index,
            );
        }
        assert!((governor.rate_cap() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn rate_only_ramps_after_cooldown() {
        let mut governor = governor();
        let now = Instant::now();
        governor.on_rate_limit(now);
        governor.on_success(true, 0.5, now + Duration::from_secs(1));
        assert!((governor.rate() - 0.15).abs() < 1e-9);
        governor.on_success(
            true,
            0.5,
            now + RATE_LIMIT_COOLDOWN + Duration::from_secs(1),
        );
        assert!(governor.rate() > 0.15);
    }

    #[test]
    fn rate_settles_to_a_lag_aware_target() {
        let mut governor = governor();
        let now = Instant::now();
        governor.on_success(true, 0.1, now);
        assert!((governor.rate() - 0.1).abs() < 1e-9);
    }

    #[test]
    fn rate_does_not_ramp_when_not_behind() {
        let mut governor = governor();
        let now = Instant::now();
        let before = governor.rate();
        governor.on_success(false, before, now + Duration::from_secs(60));
        assert_eq!(governor.rate(), before);
    }

    #[test]
    fn target_rate_grows_with_backlog_and_respects_cap() {
        let governor = governor();
        let idle = governor.target_rate(10.0, 0, 100);
        let small = governor.target_rate(10.0, 10_000, 100);
        let huge = governor.target_rate(10.0, 10_000_000, 100);
        assert!((idle - 0.1).abs() < 1e-9);
        assert!(small > idle);
        assert!((huge - governor.rate_cap()).abs() < 1e-9);
    }

    #[test]
    fn rate_respects_interval_clamps() {
        let slow = RateGovernor::new(
            Duration::from_secs(100),
            Duration::from_secs(2),
            Duration::from_secs(30),
        );
        assert!((slow.rate() - 1.0 / 30.0).abs() < 1e-9);

        let fast = RateGovernor::new(
            Duration::from_millis(1),
            Duration::from_secs(2),
            Duration::from_secs(30),
        );
        assert!((fast.rate() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn head_state_estimates_match_rate_and_lag() {
        let mut head = HeadState::new(Some(1000));
        let now = Instant::now();
        head.update(
            Head {
                seq: 1600,
                start_time: 1_800_000_000,
            },
            now,
            test_ms(now, now),
        );
        assert_eq!(head.lag_matches(500, now), Some(1100));

        let later = now + Duration::from_secs(60);
        head.update(
            Head {
                seq: 2200,
                start_time: 1_800_000_100,
            },
            later,
            test_ms(now, later),
        );
        assert_eq!(head.lag_matches(500, later), Some(1700));
        assert!(head.rate_mps() > 0.0);
        assert!(head.lag_seconds(500, later, test_ms(now, later)).unwrap() > 0.0);
    }

    #[test]
    fn head_extrapolates_between_sparse_refreshes() {
        let mut head = HeadState::new(Some(1000));
        let now = Instant::now();
        head.update(
            Head {
                seq: 1600,
                start_time: 1_800_000_000,
            },
            now,
            test_ms(now, now),
        );
        let later = now + Duration::from_secs(60);
        head.update(
            Head {
                seq: 2200,
                start_time: 1_800_000_100,
            },
            later,
            test_ms(now, later),
        );
        let fresh = head.lag_matches(500, later).unwrap();
        let later = head
            .lag_matches(500, now + Duration::from_secs(120))
            .unwrap();
        assert!(later > fresh);
    }

    #[test]
    fn stale_head_reports_unknown_lag() {
        let mut head = HeadState::new(Some(1000));
        let now = Instant::now();
        head.update(
            Head {
                seq: 1600,
                start_time: 1_800_000_000,
            },
            now,
            test_ms(now, now),
        );
        assert_eq!(
            head.lag_matches(500, now + HEAD_EXTRAPOLATION_LIMIT + Duration::from_secs(1)),
            None
        );
    }

    #[test]
    fn head_without_sequence_reports_unknown_lag() {
        let head = HeadState::new(None);
        let now = Instant::now();
        assert_eq!(head.lag_matches(100, now), None);
        assert_eq!(head.lag_seconds(100, now, TEST_EPOCH_MS), None);
    }

    #[test]
    fn true_lag_uses_head_history_instead_of_the_current_rate() {
        let mut head = HeadState::new(Some(1_000));
        let start = Instant::now();
        head.update(
            Head {
                seq: 1_000,
                start_time: 0,
            },
            start,
            test_ms(start, start),
        );
        let at_600 = start + Duration::from_secs(600);
        head.update(
            Head {
                seq: 1_600,
                start_time: 0,
            },
            at_600,
            test_ms(start, at_600),
        );
        let at_1200 = start + Duration::from_secs(1_200);
        head.update(
            Head {
                seq: 2_200,
                start_time: 0,
            },
            at_1200,
            test_ms(start, at_1200),
        );

        // The stream nearly stops. A rate-based estimate would inflate the lag
        // because it would divide the backlog by this new, much lower rate.
        let now = start + Duration::from_secs(7_200);
        head.update(
            Head {
                seq: 2_300,
                start_time: 0,
            },
            now,
            test_ms(start, now),
        );

        let lag = head.lag_seconds(1_000, now, test_ms(start, now)).unwrap();
        assert!((lag - 7_200.0).abs() < 1.0, "true lag was {lag}");
    }

    #[test]
    fn true_lag_interpolates_between_head_samples() {
        let mut head = HeadState::new(Some(1_000));
        let start = Instant::now();
        head.update(
            Head {
                seq: 1_000,
                start_time: 0,
            },
            start,
            test_ms(start, start),
        );
        let at_600 = start + Duration::from_secs(600);
        head.update(
            Head {
                seq: 1_600,
                start_time: 0,
            },
            at_600,
            test_ms(start, at_600),
        );

        // Sequence 1_300 was the head halfway through the 10-minute interval.
        let now = start + Duration::from_secs(900);
        let lag = head.lag_seconds(1_300, now, test_ms(start, now)).unwrap();
        assert!((lag - 600.0).abs() < 1.0, "interpolated lag was {lag}");
    }

    #[test]
    fn anchoring_removes_stale_head_history() {
        let mut head = HeadState::new(Some(1_000));
        let start = Instant::now();
        head.update(
            Head {
                seq: 1_200,
                start_time: 0,
            },
            start,
            test_ms(start, start),
        );
        let at_600 = start + Duration::from_secs(600);
        head.update(
            Head {
                seq: 1_400,
                start_time: 0,
            },
            at_600,
            test_ms(start, at_600),
        );

        // The extrapolated head claimed 1_400 before the stream caught up.
        let anchored = start + Duration::from_secs(1_200);
        head.anchor(1_400, anchored, test_ms(start, anchored));

        let lag = head
            .lag_seconds(1_400, anchored, test_ms(start, anchored))
            .unwrap();
        assert!(lag < 1.0, "anchored lag was {lag}");
    }

    #[test]
    fn lag_seconds_falls_back_when_cursor_predates_history() {
        let mut head = HeadState::new(Some(500));
        let start = Instant::now();
        head.update(
            Head {
                seq: 2_000,
                start_time: 0,
            },
            start,
            test_ms(start, start),
        );
        let at_600 = start + Duration::from_secs(600);
        head.update(
            Head {
                seq: 3_000,
                start_time: 0,
            },
            at_600,
            test_ms(start, at_600),
        );

        // The cursor is older than the retained history, so use the average
        // observed rate as a fallback instead of the instantaneous rate.
        assert!(
            head.true_lag_seconds(1_000, test_ms(start, at_600))
                .is_none()
        );
        let lag = head
            .lag_seconds(1_000, at_600, test_ms(start, at_600))
            .unwrap();
        assert!((lag - 1_200.0).abs() < 1.0, "fallback lag was {lag}");
    }

    #[test]
    fn persisted_head_history_restores_true_lag() {
        let mut head = HeadState::new(Some(1_000));
        let start = Instant::now();
        head.update(
            Head {
                seq: 1_000,
                start_time: 0,
            },
            start,
            test_ms(start, start),
        );
        let at_600 = start + Duration::from_secs(600);
        head.update(
            Head {
                seq: 1_600,
                start_time: 0,
            },
            at_600,
            test_ms(start, at_600),
        );
        let at_1200 = start + Duration::from_secs(1_200);
        head.update(
            Head {
                seq: 2_200,
                start_time: 0,
            },
            at_1200,
            test_ms(start, at_1200),
        );

        let now = start + Duration::from_secs(1_800);
        let now_ms = test_ms(start, now);
        let rows = head.snapshot();

        let mut restored = HeadState::new(Some(1_000));
        restored.restore(rows, now_ms);
        let lag = restored.lag_seconds(1_000, now, now_ms).unwrap();
        assert!((lag - 1_800.0).abs() < 1.0, "restored lag was {lag}");
    }

    #[test]
    fn restore_keeps_only_strictly_advancing_samples() {
        let now_ms = 1_800_000_000_000u64;
        let mut head = HeadState::new(Some(1_000));
        head.restore(
            vec![
                HeadSample {
                    at_ms: now_ms - 1_200_000,
                    seq: 1_000,
                },
                HeadSample {
                    at_ms: now_ms - 900_000,
                    seq: 1_400,
                },
                // A stale/backwards sample must not enter the history.
                HeadSample {
                    at_ms: now_ms - 600_000,
                    seq: 1_300,
                },
                HeadSample {
                    at_ms: now_ms - 300_000,
                    seq: 1_800,
                },
            ],
            now_ms,
        );

        let seqs: Vec<u64> = head.history.iter().map(|sample| sample.seq).collect();
        assert_eq!(seqs, vec![1_000, 1_400, 1_800]);
    }

    #[test]
    fn restored_history_works_for_samples_older_than_process_uptime() {
        let now_ms = TEST_EPOCH_MS;
        let two_days_ms = 2 * 24 * 60 * 60 * 1000;
        let mut head = HeadState::new(Some(1_000));
        head.restore(
            vec![
                HeadSample {
                    at_ms: now_ms - two_days_ms,
                    seq: 1_000,
                },
                HeadSample {
                    at_ms: now_ms - two_days_ms + 600_000,
                    seq: 1_600,
                },
            ],
            now_ms,
        );

        let lag = head.lag_seconds(1_000, Instant::now(), now_ms).unwrap();
        assert!((lag - 2.0 * 24.0 * 3600.0).abs() < 1.0);
    }

    fn throttle(keys: &[usize]) -> Throttle {
        let mut throttle = Throttle::default();
        for key in keys {
            throttle.record(*key);
        }
        throttle
    }

    #[test]
    fn single_key_throttle_is_not_global_evidence() {
        let mut tracker = ThrottleTracker::new(3);
        let now = Instant::now();
        assert!(!tracker.observe(&throttle(&[0]), now));
    }

    #[test]
    fn tracker_records_individual_keys_across_calls() {
        let mut tracker = ThrottleTracker::new(3);
        let now = Instant::now();
        assert!(!tracker.observe(&throttle(&[0, 1]), now));
        assert_eq!(tracker.recent_keys(now), vec![0, 1]);
        let later = now + Duration::from_secs(10);
        assert!(tracker.observe(&throttle(&[2]), later));
        assert_eq!(tracker.recent_keys(later), vec![0, 1, 2]);
    }

    #[test]
    fn partial_key_throttle_is_not_global_evidence() {
        let mut tracker = ThrottleTracker::new(3);
        let now = Instant::now();
        assert!(!tracker.observe(&throttle(&[0]), now));
        assert!(!tracker.observe(&throttle(&[1]), now + Duration::from_secs(30)));
        assert!(tracker.observe(&throttle(&[2]), now + Duration::from_secs(60)));
    }

    #[test]
    fn all_keys_throttled_in_one_call_is_not_global_evidence() {
        let mut tracker = ThrottleTracker::new(3);
        assert!(!tracker.observe(&throttle(&[0, 1, 2]), Instant::now()));
        assert!(tracker.observe(&throttle(&[0]), Instant::now() + Duration::from_secs(1)));
    }

    #[test]
    fn global_evidence_needs_fresh_hits_after_a_cut() {
        let mut tracker = ThrottleTracker::new(2);
        let now = Instant::now();
        assert!(!tracker.observe(&throttle(&[0]), now));
        assert!(tracker.observe(&throttle(&[1]), now + Duration::from_secs(30)));

        // Still inside the global-limit cooldown.
        assert!(!tracker.observe(&throttle(&[0]), now + Duration::from_secs(45)));

        // After the cooldown, hits from before the cut are ignored. One fresh
        // key hit is not enough; the second key must be hit again.
        assert!(!tracker.observe(&throttle(&[0]), now + Duration::from_secs(90)));
        assert!(tracker.observe(&throttle(&[1]), now + Duration::from_secs(91)));
    }

    #[test]
    fn per_key_throttle_does_not_slow_the_governor_or_gate() {
        let mut governor = governor();
        let mut gate = RequestGate::new(governor.rate());
        let mut tracker = ThrottleTracker::new(3);
        let now = Instant::now();
        let before_rate = governor.rate();
        let before_cap = governor.rate_cap();
        let before_next = gate.next;

        let global = assess_throttle(
            &throttle(&[0]),
            true,
            &mut tracker,
            &mut governor,
            &mut gate,
            now,
        );

        assert!(!global);
        assert_eq!(governor.rate(), before_rate);
        assert_eq!(governor.rate_cap(), before_cap);
        assert_eq!(gate.next, before_next);
    }

    #[test]
    fn global_throttle_cuts_the_governor_and_defers_a_failed_call() {
        let mut governor = at_cap_governor();
        let mut gate = RequestGate::new(governor.rate());
        let mut tracker = ThrottleTracker::new(3);
        let now = Instant::now();

        assert!(!assess_throttle(
            &throttle(&[0]),
            true,
            &mut tracker,
            &mut governor,
            &mut gate,
            now,
        ));

        let before_rate = governor.rate();
        let before_cap = governor.rate_cap();
        let before_next = gate.next;
        let global = assess_throttle(
            &throttle(&[1, 2]),
            false,
            &mut tracker,
            &mut governor,
            &mut gate,
            now + Duration::from_secs(1),
        );

        assert!(global);
        assert!(governor.rate() < before_rate);
        assert!(governor.rate_cap() < before_cap);
        assert!(gate.next > before_next);
    }

    #[test]
    fn error_backoff_increases_and_caps() {
        assert_eq!(error_backoff(0), Duration::from_secs(5));
        assert_eq!(error_backoff(1), Duration::from_secs(10));
        assert_eq!(error_backoff(2), Duration::from_secs(20));
        assert_eq!(error_backoff(3), Duration::from_secs(30));
        assert_eq!(error_backoff(4), Duration::from_secs(30));
        assert_eq!(error_backoff(10), Duration::from_secs(30));
    }

    #[test]
    fn formats_lag_durations() {
        assert_eq!(format_duration(0), "0s");
        assert_eq!(format_duration(59), "59s");
        assert_eq!(format_duration(61), "1m 1s");
        assert_eq!(format_duration(3661), "1h 1m 1s");
    }

    #[test]
    fn lag_report_tracks_the_maximum_and_resets() {
        let start = Instant::now();
        let interval = Duration::from_secs(86_400);
        let mut state = LagReportState::new(interval, start);
        state.observe(Some(10), Some(5.0), 100);
        state.observe(Some(30), Some(12.0), 120);
        state.observe(Some(20), Some(8.0), 150);

        assert_eq!(state.max_lag_matches, Some(30));
        assert_eq!(state.max_lag_seconds, Some(12.0));
        assert!(!state.is_due(start));
        assert!(state.is_due(start + interval));

        let message = state.message();
        assert!(message.contains("Max time lag: 12s (30 matches)"));
        assert!(message.contains("Current time lag: 8s (20 matches)"));
        assert!(message.contains("Samples: 3 known, 0 unknown"));
        assert!(message.contains("Cursor: 150"));

        state.mark_sent(start + interval);
        assert_eq!(state.max_lag_seconds, None);
        assert_eq!(state.observed, 0);
        assert!(!state.is_due(start + interval));
        assert!(state.is_due(start + interval * 2));
    }

    #[test]
    fn lag_report_handles_unknown_samples() {
        let start = Instant::now();
        let mut state = LagReportState::new(Duration::from_secs(60), start);
        state.observe(None, None, 5);

        let message = state.message();
        assert!(message.contains("Max time lag: unknown"));
        assert!(message.contains("Current time lag: unknown"));
        assert!(message.contains("Samples: 0 known, 1 unknown"));
    }

    #[tokio::test]
    async fn one_shot_reparse_task_waits_for_shutdown() {
        // An unreachable ClickHouse makes reparse fail quickly; the wrapper
        // must then stay alive instead of returning and triggering shutdown.
        let ch = ClickHouse::new(
            "http://127.0.0.1:1",
            "test",
            "",
            "",
            Duration::from_millis(100),
        )
        .unwrap();
        let ct = CancellationToken::new();
        let handle = tokio::spawn({
            let ch = ch.clone();
            let ct = ct.clone();
            async move { reparse_then_wait(&ch, &ct).await }
        });

        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(
            !handle.is_finished(),
            "reparse task exited before shutdown was requested"
        );

        ct.cancel();
        let result = tokio::time::timeout(Duration::from_secs(2), handle)
            .await
            .expect("reparse task did not stop after cancellation")
            .expect("reparse task panicked");
        assert!(result.is_ok());
    }
}
