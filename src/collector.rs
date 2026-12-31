use crate::config::{BackfillConfig, CollectorConfig};
use crate::model::{BackfillState, HeadSample, Match};
use crate::steam::{Head, SteamClient, Throttle};
use crate::storage::Store;
use crate::telegram::TelegramClient;
use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

const HEAD_REFRESH: Duration = Duration::from_secs(600);
const HEAD_EXTRAPOLATION_LIMIT: Duration = Duration::from_secs(30 * 60);
const HEAD_RATE_SMOOTHING_SECS: f64 = 300.0;
const HEAD_HISTORY_RETENTION: Duration = Duration::from_secs(30 * 24 * 60 * 60);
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

    fn backfill_allowed(&self, now: Instant) -> bool {
        self.last_rate_limit
            .is_none_or(|last| now.saturating_duration_since(last) >= RATE_LIMIT_COOLDOWN)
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
/// `next` is the scheduled slot for the live collector; lower-priority backfill
/// requests may only use free slots between live calls and never exceed the
/// governor's rate cap.
#[derive(Debug)]
struct RequestGate {
    next: Instant,
    rate: f64,
    cap_rate: f64,
    last_request_at: Option<Instant>,
}

impl RequestGate {
    fn new(rate: f64) -> Self {
        let rate = rate.max(0.0001);
        Self {
            next: Instant::now(),
            rate,
            cap_rate: rate,
            last_request_at: None,
        }
    }

    fn set_rate(&mut self, rate: f64) {
        self.rate = rate.max(0.0001);
    }

    fn set_cap_rate(&mut self, cap_rate: f64) {
        self.cap_rate = cap_rate.max(self.rate).max(0.0001);
    }

    fn defer(&mut self, delay: Duration) {
        self.next = self.next.max(Instant::now() + delay);
    }

    fn earliest_after_cap(&self, now: Instant) -> Instant {
        let interval = Duration::from_secs_f64(1.0 / self.cap_rate);
        self.last_request_at
            .map(|last| last + interval)
            .unwrap_or(now)
            .max(now)
    }

    /// Returns when a backfill request may start before the next live slot.
    /// A small margin avoids backfill stealing a live slot when the next live
    /// request is already due.
    fn backfill_slot(&self, now: Instant) -> Option<Instant> {
        let earliest = self.earliest_after_cap(now);
        (earliest + Duration::from_millis(100) < self.next).then_some(earliest)
    }

    async fn wait_backfill_slot(&self, slot: Instant, ct: &CancellationToken) -> bool {
        slot <= Instant::now() || sleep_until_or_cancel(ct, slot).await
    }

    fn mark_backfill_request(&mut self, now: Instant) {
        self.last_request_at = Some(now);
    }

    async fn wait(&mut self, ct: &CancellationToken) -> bool {
        let now = Instant::now();
        let next = self.next.max(self.earliest_after_cap(now));
        if next > now && !sleep_until_or_cancel(ct, next).await {
            return false;
        }
        let now = Instant::now();
        self.last_request_at = Some(now);
        self.next = now + Duration::from_secs_f64(1.0 / self.rate);
        true
    }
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

fn initialize_backfill(
    store: &Store,
    cfg: &BackfillConfig,
    cursor: u64,
) -> Result<Option<BackfillState>> {
    if !cfg.enabled {
        return Ok(None);
    }

    let state = match store.load_backfill_state()? {
        Some(state) => state,
        None => {
            let stats = store.load_stats()?;
            if stats.matches_stored > 0 {
                warn!(
                    cursor,
                    matches_stored = stats.matches_stored,
                    "no backfill record exists for an already populated database; skipping backfill"
                );
                return Ok(None);
            }
            let ceiling = cursor.saturating_add(1);
            let min_start_time = now_secs().saturating_sub(cfg.days.saturating_mul(86_400));
            let state = store.init_backfill_state(ceiling, min_start_time)?;
            info!(
                ceiling_seq = state.ceiling_seq,
                next_hi = ?state.next_hi,
                min_start_time = state.min_start_time,
                days = cfg.days,
                "initialized match history backfill"
            );
            state
        }
    };

    if state.next_hi.is_some() {
        info!(
            ceiling_seq = state.ceiling_seq,
            next_hi = ?state.next_hi,
            min_start_time = state.min_start_time,
            "resuming match history backfill"
        );
        Ok(Some(state))
    } else {
        info!(
            ceiling_seq = state.ceiling_seq,
            min_start_time = state.min_start_time,
            "match history backfill already complete"
        );
        Ok(None)
    }
}

pub async fn run(
    store: Store,
    steam: SteamClient,
    cfg: CollectorConfig,
    ct: CancellationToken,
) -> Result<()> {
    let mut cursor = match store.load_cursor()? {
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
            store.save_cursor(cursor)?;
            info!(cursor, "starting collector at sequence");
            cursor
        }
    };

    let mut backfill = initialize_backfill(&store, &cfg.backfill, cursor)?;

    let mut governor = RateGovernor::new(
        cfg.poll_interval,
        cfg.min_poll_interval,
        cfg.max_poll_interval,
    );
    let mut gate = RequestGate::new(governor.rate());
    gate.set_cap_rate(governor.rate_cap());
    let mut head = HeadState::new(Some(cursor));
    let restored = load_head_history(&store);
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
    let mut backfill_errors = 0u32;
    let mut backfill_pause_until: Option<Instant> = None;
    let mut throttle_tracker = ThrottleTracker::new(steam.key_count());

    let telegram = cfg
        .lag_report
        .telegram
        .as_ref()
        .map(TelegramClient::new)
        .transpose()?;

    let mut lag_reporter = if cfg.lag_report.enabled {
        let telegram = telegram
            .clone()
            .context("lag reporting is enabled but no Telegram configuration is available")?;
        let reporter = (
            telegram,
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

    'collector: loop {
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
                    persist_head_history(&store, &head);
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
        let mut effective_rate = governor.rate().min(target_rate);
        gate.set_rate(effective_rate);
        gate.set_cap_rate(governor.rate_cap());

        if let Some(state) = backfill.as_mut()
            && !behind
            && governor.backfill_allowed(Instant::now())
        {
            let mut finished = false;
            loop {
                let now = Instant::now();
                if backfill_pause_until.is_some_and(|until| now < until) {
                    break;
                }
                if !governor.backfill_allowed(now) {
                    break;
                }
                let Some(slot) = gate.backfill_slot(now) else {
                    break;
                };
                if !gate.wait_backfill_slot(slot, &ct).await {
                    break 'collector;
                }
                let now = Instant::now();
                if now >= gate.next {
                    break;
                }

                let Some(hi) = state.next_hi else {
                    finished = true;
                    break;
                };
                if hi == 0 {
                    store.store_backfill_games(&[], None, now_secs())?;
                    state.next_hi = None;
                    finished = true;
                    break;
                }
                let width = u64::from(cfg.batch_size.max(1));
                let lo = hi.saturating_sub(width);
                gate.mark_backfill_request(now);
                let response = steam.fetch_by_sequence(lo, cfg.batch_size).await;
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
                gate.set_cap_rate(governor.rate_cap());
                if limited {
                    if !global {
                        debug!(
                            keys = ?response.throttle.keys(),
                            "per-key rate limit on backfill request; pausing backfill"
                        );
                    }
                    backfill_pause_until = Some(
                        now + if global {
                            GLOBAL_LIMIT_COOLDOWN
                        } else {
                            RATE_LIMIT_RETRY
                        },
                    );
                }

                match response.result {
                    Ok(values) => {
                        let (games, reached_cutoff, selected) =
                            select_backfill_batch(&values, lo, hi, state.min_start_time);
                        let next_hi = if reached_cutoff || lo == 0 {
                            None
                        } else {
                            Some(lo)
                        };
                        match store.store_backfill_games(&games, next_hi, now_secs()) {
                            Ok(rated) => {
                                backfill_errors = 0;
                                state.next_hi = next_hi;
                                debug!(
                                    lo,
                                    hi,
                                    fetched = values.len(),
                                    selected,
                                    stored = games.len(),
                                    rated,
                                    next_hi = ?next_hi,
                                    limited,
                                    global,
                                    "stored backfill sequence chunk"
                                );
                                if next_hi.is_none() {
                                    finished = true;
                                    break;
                                }
                            }
                            Err(error) => {
                                let delay = error_backoff(backfill_errors);
                                backfill_errors = backfill_errors.saturating_add(1);
                                backfill_pause_until = Some(now + delay);
                                warn!(
                                    error = %format!("{error:#}"),
                                    lo,
                                    hi,
                                    delay_ms = delay.as_millis(),
                                    "failed to store backfill chunk, will retry"
                                );
                                break;
                            }
                        }
                    }
                    Err(error) => {
                        if limited {
                            warn!(
                                error = %format!("{error:#}"),
                                global,
                                lo,
                                hi,
                                "Steam rate limited backfill request; pausing backfill"
                            );
                            if backfill_pause_until.is_none_or(|until| until <= now) {
                                backfill_pause_until = Some(
                                    now + if global {
                                        GLOBAL_LIMIT_COOLDOWN
                                    } else {
                                        RATE_LIMIT_RETRY
                                    },
                                );
                            }
                        } else {
                            let delay = error_backoff(backfill_errors);
                            backfill_errors = backfill_errors.saturating_add(1);
                            backfill_pause_until = Some(now + delay);
                            warn!(
                                error = %format!("{error:#}"),
                                lo,
                                hi,
                                delay_ms = delay.as_millis(),
                                "Steam backfill request failed; pausing backfill"
                            );
                        }
                        break;
                    }
                }
                if limited {
                    break;
                }
            }
            if finished {
                let ceiling_seq = state.ceiling_seq;
                let min_start_time = state.min_start_time;
                info!(
                    ceiling_seq,
                    min_start_time, "match history backfill complete"
                );
                backfill = None;
            }
        }

        effective_rate = governor.rate().min(target_rate);
        gate.set_rate(effective_rate);
        gate.set_cap_rate(governor.rate_cap());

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
                        persist_head_history(&store, &head);
                        consecutive_empty = 0;
                        behind = false;
                        target_rate = governor.target_rate(head.rate_mps(), 0, cfg.batch_size);
                        debug!(
                            cursor,
                            "history stream is empty; re-anchored head at cursor"
                        );
                    }
                    gate.defer(MIN_ERROR_BACKOFF);
                    backfill_pause_until = Some(now + MIN_ERROR_BACKOFF);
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
                    let delay = error_backoff(consecutive_errors);
                    gate.defer(delay);
                    backfill_pause_until = Some(now + delay);
                    consecutive_errors = consecutive_errors.saturating_add(1);
                    continue;
                }

                let token = format!("{}-{}", cursor.saturating_add(1), batch_end);
                let (stored, rated) = match store_batch(&store, &matches, batch_end) {
                    Ok(BatchOutcome::Stored { stored, rated }) => (stored, rated),
                    Ok(BatchOutcome::ParseError(parse_error)) => {
                        error!(
                            error = %parse_error,
                            match_id = ?parse_error.match_id,
                            match_seq_num = ?parse_error.match_seq_num,
                            cursor,
                            batch_end,
                            "failed to parse match; stopping collector"
                        );
                        notify_parse_error(telegram.as_ref(), cursor, batch_end, &parse_error)
                            .await;
                        info!(cursor, batch_end, "collector stopped after parse error");
                        ct.cancelled().await;
                        return Ok(());
                    }
                    Err(error) => {
                        warn!(
                            error = %format!("{error:#}"),
                            token,
                            lag_matches = lag_matches.unwrap_or(0),
                            "failed to store batch, will retry"
                        );
                        let delay = error_backoff(consecutive_errors);
                        gate.defer(delay);
                        backfill_pause_until = Some(now + delay);
                        consecutive_errors = consecutive_errors.saturating_add(1);
                        continue;
                    }
                };

                cursor = batch_end.max(cursor);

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
                    backfill_pause_until = Some(
                        now + if global {
                            GLOBAL_LIMIT_COOLDOWN
                        } else {
                            RATE_LIMIT_RETRY
                        },
                    );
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
                    backfill_pause_until = Some(now + delay);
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

#[derive(Debug)]
struct MatchParseError {
    match_id: Option<u64>,
    match_seq_num: Option<u64>,
    error: String,
}

impl MatchParseError {
    fn new(value: &serde_json::Value, error: anyhow::Error) -> Self {
        Self {
            match_id: optional_u64(value, "match_id"),
            match_seq_num: optional_u64(value, "match_seq_num"),
            error: format!("{error:#}"),
        }
    }
}

impl std::fmt::Display for MatchParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)
    }
}

enum BatchOutcome {
    Stored { stored: usize, rated: usize },
    ParseError(MatchParseError),
}

fn optional_u64(value: &serde_json::Value, field: &str) -> Option<u64> {
    value.get(field).and_then(|value| {
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
    })
}

fn parse_error_message(cursor: u64, batch_end: u64, parse_error: &MatchParseError) -> String {
    let match_id = parse_error
        .match_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "unknown".into());
    let match_seq_num = parse_error
        .match_seq_num
        .map(|seq| seq.to_string())
        .unwrap_or_else(|| "unknown".into());
    format!(
        "Truesight collector stopped: match parse error\n\
         Sequence batch: {}-{batch_end}\n\
         Match: id {match_id}, seq {match_seq_num}\n\
         Error: {}",
        cursor.saturating_add(1),
        parse_error.error
    )
}

async fn notify_parse_error(
    telegram: Option<&TelegramClient>,
    cursor: u64,
    batch_end: u64,
    parse_error: &MatchParseError,
) {
    let message = parse_error_message(cursor, batch_end, parse_error);
    match telegram {
        Some(telegram) => match telegram.send_message(&message).await {
            Ok(()) => info!(
                cursor,
                batch_end, "sent parse error notification via Telegram"
            ),
            Err(error) => warn!(
                error = %format!("{error:#}"),
                cursor,
                batch_end,
                "failed to send parse error notification via Telegram"
            ),
        },
        None => warn!(
            cursor,
            batch_end,
            message = %message,
            "parse error notification not sent because Telegram is not configured"
        ),
    }
}

/// Select matches belonging to the sequence chunk `[lo, hi)` that are within
/// the backfill time window. Returns `(games, reached_cutoff, selected_count)`;
/// matches in sparse gaps or newer than `hi` are ignored.
fn select_backfill_batch(
    values: &[serde_json::Value],
    lo: u64,
    hi: u64,
    min_start_time: u32,
) -> (Vec<Match>, bool, usize) {
    let mut games = Vec::new();
    let mut selected = 0usize;
    let mut any_in_range = false;
    let mut max_start_time = 0u32;

    for value in values {
        let Some(seq) = value.get("match_seq_num").and_then(|v| v.as_u64()) else {
            warn!("skipping backfill match without match_seq_num");
            continue;
        };
        if seq < lo || seq >= hi {
            continue;
        }
        any_in_range = true;
        selected += 1;

        let start_time = value
            .get("start_time")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        max_start_time = max_start_time.max(start_time);
        if start_time < min_start_time {
            continue;
        }
        match Match::from_value(value) {
            Ok(game) => games.push(game),
            Err(error) => warn!(
                error = %format!("{error:#}"),
                match_seq_num = seq,
                "skipping malformed match during backfill"
            ),
        }
    }

    let reached_cutoff = any_in_range && max_start_time > 0 && max_start_time < min_start_time;
    (games, reached_cutoff, selected)
}

fn store_batch(store: &Store, values: &[serde_json::Value], cursor: u64) -> Result<BatchOutcome> {
    let fetched_at = now_secs();
    let mut games = Vec::new();
    for value in values {
        match Match::from_value(value) {
            Ok(game) => games.push(game),
            Err(error) => {
                return Ok(BatchOutcome::ParseError(MatchParseError::new(value, error)));
            }
        }
    }

    let rated = store.store_games(&games, cursor, fetched_at)?;
    Ok(BatchOutcome::Stored {
        stored: games.len(),
        rated,
    })
}

fn load_head_history(store: &Store) -> Vec<HeadSample> {
    match store.load_head_samples() {
        Ok(samples) => samples,
        Err(error) => {
            warn!(
                error = %format!("{error:#}"),
                "failed to load collector head history; lag will use the rate fallback until enough samples are collected"
            );
            Vec::new()
        }
    }
}

fn persist_head_history(store: &Store, head: &HeadState) {
    let samples = head.snapshot();
    if samples.is_empty() {
        return;
    }
    if let Err(error) = store.save_head_samples(&samples) {
        warn!(
            error = %format!("{error:#}"),
            "failed to save collector head history"
        );
    }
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

    #[test]
    fn backfill_batch_filters_sequence_range_gaps_and_cutoff() {
        let match_value = |id: u64, seq: u64, start_time: u32| {
            serde_json::json!({
                "match_id": id,
                "match_seq_num": seq,
                "start_time": start_time,
                "duration": 2400,
                "lobby_type": 7,
                "game_mode": 22,
                "radiant_win": true,
                "players": [],
            })
        };
        let values = vec![
            // Older match outside the chunk.
            match_value(1, 95, 200),
            // Inside the chunk but below the cutoff.
            match_value(2, 101, 100),
            // Inside the chunk and in range; adjacent sequence IDs have gaps.
            match_value(3, 110, 200),
            match_value(4, 131, 150),
            // Newer than the chunk boundary (sparse response overshoot).
            match_value(5, 200, 250),
        ];
        let (games, reached_cutoff, selected) = select_backfill_batch(&values, 100, 200, 150);
        assert_eq!(selected, 3);
        assert_eq!(games.len(), 2);
        assert!(!reached_cutoff);

        let old_values = vec![match_value(6, 101, 100), match_value(7, 120, 149)];
        let (games, reached_cutoff, selected) = select_backfill_batch(&old_values, 100, 200, 150);
        assert_eq!(selected, 2);
        assert!(games.is_empty());
        assert!(reached_cutoff);
    }

    #[test]
    fn backfill_initializes_once_for_fresh_storage() {
        let store = Store::in_memory().unwrap();
        let cfg = BackfillConfig {
            enabled: true,
            days: 30,
        };
        let state = initialize_backfill(&store, &cfg, 20_000).unwrap().unwrap();
        assert_eq!(state.ceiling_seq, 20_001);
        assert_eq!(state.next_hi, Some(20_001));

        let state = initialize_backfill(&store, &cfg, 30_000).unwrap().unwrap();
        assert_eq!(state.ceiling_seq, 20_001);
        assert_eq!(state.next_hi, Some(20_001));
    }

    #[test]
    fn backfill_skips_populated_storage_without_state() {
        let store = Store::in_memory().unwrap();
        let game = Match::from_value(&serde_json::json!({
            "match_id": 1,
            "match_seq_num": 20,
            "start_time": 1_700_000_000u32,
            "duration": 2400,
            "lobby_type": 7,
            "game_mode": 22,
            "radiant_win": true,
            "players": [],
        }))
        .unwrap();
        store.store_games(&[game], 42, 1_000).unwrap();
        let cfg = BackfillConfig {
            enabled: true,
            days: 30,
        };
        assert!(initialize_backfill(&store, &cfg, 42).unwrap().is_none());
        assert_eq!(store.load_backfill_state().unwrap(), None);
    }

    #[test]
    fn parse_error_stops_batch_without_storing_or_advancing() {
        let store = Store::in_memory().unwrap();
        let invalid = serde_json::json!({
            "match_id": 42,
            "match_seq_num": 99,
            "start_time": 1_700_000_000u32,
        });
        let outcome = store_batch(&store, &[invalid], 120).unwrap();
        let BatchOutcome::ParseError(parse_error) = outcome else {
            panic!("expected parse error");
        };
        assert_eq!(parse_error.match_id, Some(42));
        assert_eq!(parse_error.match_seq_num, Some(99));
        let message = parse_error_message(100, 120, &parse_error);
        assert!(message.contains("101-120"));
        assert!(message.contains("id 42, seq 99"));
        assert!(message.contains("missing radiant_win"));
        assert_eq!(store.load_cursor().unwrap(), None);
        assert_eq!(store.load_stats().unwrap().matches_stored, 0);
    }
}
