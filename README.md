# Truesight

Dota 2 hero strength ratings from the public ranked match stream.

One process does everything: it tails Steam's public match sequence, stores
hourly aggregates and rating snapshots in an embedded redb database, fits
day/week/month Bradley–Terry ratings, and serves a JSON API plus an embedded
frontend. There are no subcommands; all loops run concurrently and shut down
together on SIGTERM/Ctrl-C.

```
Steam Web API ──► collector ──► redb ──► ranker ──► ratings snapshot
                      │           │                    │
                      └ checkpoint└ hourly aggregates  └──► axum API / UI
```

## What it collects

- Public **ranked All Pick** matches (`lobby_type = 7`, `game_mode = 22`), no
  skill-bracket filter.
- No historical backfill. On first boot the collector starts at the newest
  public match sequence. After a restart it resumes from its persisted checkpoint,
  which fills the downtime gap.
- Rating uses games with 10 players, at least 10 minutes of duration, and no
  abandons. Ranked games are folded directly into hourly matchup and hero-stat
  aggregates; unranked games only advance the checkpoint.
- Multiple Steam keys are rotated automatically with per-key cooldowns on
  429/5xx/invalid-key/network responses.

The collector tracks the live stream with `GetMatchHistory` and adapts its
request rate to Valve's rate limit.

- Every 10 minutes it fetches the newest public match sequence and keeps a
  rolling 30-day history of head samples. The history is persisted in the
  `head_samples` table and restored at startup:
  - `lag_matches = head_seq - cursor`
  - `lag_seconds` is the wall-clock time since the head was at the current
    cursor, interpolated from the head history. This is independent of the
    day/night stream rate, unlike `lag_matches / current_rate`. The persisted
    history means a normal restart does not fall back to a rate-based estimate.
    Only when the cursor predates the retained history (for example after more
    than 30 days of downtime) does it fall back to
    `lag_matches / average_stream_rate`.
  - the stream rate in matches/second from consecutive head samples
- Between head refreshes the head sequence is extrapolated at the observed
  stream rate, up to a 30-minute limit. If the history stream returns repeated
  empty batches, the head is re-anchored at the cursor so a stale estimate does
  not keep the collector polling at catch-up speed.
- The request governor works in requests/second:
  - initial rate = `1 / TRUESIGHT_POLL_INTERVAL_MS`
  - floor = `1 / TRUESIGHT_MAX_POLL_INTERVAL_MS`
  - ceiling = `1 / TRUESIGHT_MIN_POLL_INTERVAL_MS`
- While behind, the rate target drains the backlog over roughly 2 hours
  (`stream_rate + lag / 2h`, divided by batch size), capped by the durable
  ceiling. A small backlog therefore does not automatically run at full speed.
- When caught up, it slows to the observed stream rate divided by batch size.
- The target is deliberately biased toward recovery: daily peaks may add a
  temporary backlog, while valleys run above the stream rate to drain it. The
  goal is a stable lag that does not grow day over day, not instantaneous zero
  lag at the daily peak.
- A Steam request tries each configured key at most once, up to three attempts,
  rotating on 429/5xx/network failures. `ThrottleTracker` records every key hit
  with the call ID, so per-key history is retained. Retries from the same
  logical request still count as **one** throttle call and are not treated as
  multiple independent global events.
- A 429 is treated as global only when every configured key has been
  throttled or exhausted within 5 minutes across at least two calls. Isolated
  hits on a single weak key stay per-key: that key cools down while the others
  keep the collector running. After a global cut, fresh all-key evidence is
  required, and at most one cut happens per minute.
- The durable ceiling is lowered only when the collector was actually running
  near it (>= 85% of the cap). A global limit reduces the current rate to 75%
  and lowers the cap to 90% of the rate that triggered it.
- After the cooldown, while still behind, the current rate probes upward by 10%
  per successful batch toward the lag-aware target, but only up to the durable
  ceiling.
- After 60 seconds with no global 429, the durable ceiling recovers by 5% every
  60 seconds, bounded by the interval-derived maximum.
- If no global 429 has occurred, the ceiling is the interval-derived maximum.
- It never issues requests faster than the current ceiling, and all Steam
  requests (head + history) share the same gate.
- Non-429 failures use a 5/10/20/30 s backoff. Network/body-read/invalid-JSON
  errors only cool the key for 2 s instead of building an exponential penalty;
  invalid keys cool for an hour.

The effective match rate is `request_rate * batch_size * 60` matches/minute.
With the defaults (`5000ms`, batch `100`), the initial rate is 0.2 req/s
(1,200 matches/min); the ceiling is 0.5 req/s (3,000 matches/min).

## Rating model

For each window (24h, 7d, 30d), Truesight fits a Bradley–Terry model over the 25
cross-team hero pairs in every match. Windows are anchored at the newest
collected match's `start_time`, not wall-clock `now`:

- the window is `[anchor - period, anchor]`
- patch clipping is applied to the start
- time decay is relative to `anchor`, so collector lag does not age the window
- `computed_at` remains the time the snapshot was fitted

This keeps a full day/week/month of collected data even while the collector is
catching up, instead of leaving a partially empty window at the live edge.

```
P(hero_a beats hero_b) = sigmoid(r_a - r_b + gamma * radiant_side)
```

- `r_h` is the latent hero strength; `gamma` is the radiant advantage.
- L2 regularization shrinks low-sample heroes towards the mean and makes the
  model identifiable.
- Matches are weighted with an exponential time decay (half-life = window / 2).
- Standard errors come from the diagonal of the inverse Hessian (Laplace
  approximation).
- Time decay is applied per hourly aggregate using the anchored window.
- Each snapshot stores the previous rating and the delta, so the UI can show
  rising/falling heroes.
- Each period's trending list is frozen after it is computed and refreshed at
  most once per period (daily for `day`, weekly for `week`, monthly for
  `month`). A patch change refreshes it immediately.
- A period is skipped when the anchored window, patch, and latest ingestion time
  are unchanged, so repeated ticks do not create flat duplicate snapshots.
- If `TRUESIGHT_PATCH_START` is set, every window is clipped to that timestamp,
  so ratings never mix patches. Snapshots are labelled with
  `TRUESIGHT_PATCH_NAME`.

The hero detail modal shows raw matchup counters and the "beats / loses to"
lists, derived from the same hourly aggregate table with Beta(1,1) smoothing.

## Quick start (Nix)

```bash
nix develop

export TRUESIGHT_STEAM_API_KEYS="key1,key2,key3"
cargo run
```

Open <http://127.0.0.1:8080>. The redb database is created automatically at
`./truesight.redb` (override with `TRUESIGHT_DB_PATH`).

To develop the API/UI without Steam keys:

```bash
TRUESIGHT_COLLECTOR_ENABLED=false TRUESIGHT_RANKER_ENABLED=false cargo run
```

## Configuration

Everything is environment-driven (no CLI flags).

| Variable | Default | Meaning |
|---|---|---|
| `TRUESIGHT_BIND` | `127.0.0.1:8080` | HTTP listen address |
| `TRUESIGHT_LOG` / `RUST_LOG` | `info,truesight=debug` | tracing filter |
| `TRUESIGHT_DB_PATH` | `truesight.redb` | redb database file path |
| `TRUESIGHT_DB_CACHE_MB` | `64` | redb cache budget in MiB (redb's default is 1024) |
| `TRUESIGHT_STEAM_API_KEYS` | — | Comma/whitespace-separated keys |
| `TRUESIGHT_STEAM_API_KEYS_FILE` | — | File containing keys |
| `TRUESIGHT_STEAM_BASE_URL` | `https://api.steampowered.com` | Override for tests |
| `TRUESIGHT_COLLECTOR_ENABLED` | `true` | Toggle ingestion |
| `TRUESIGHT_POLL_INTERVAL_MS` | `5000` | Initial request interval; derives the initial rate |
| `TRUESIGHT_MIN_POLL_INTERVAL_MS` | `2000` | Fastest interval; becomes the rate ceiling |
| `TRUESIGHT_MAX_POLL_INTERVAL_MS` | `30000` | Slowest interval; becomes the rate floor |
| `TRUESIGHT_BATCH_SIZE` | `100` | Matches per Steam call (max 100) |
| `TRUESIGHT_START_SEQ` | latest | First-boot sequence override; can be used to backfill |
| `TRUESIGHT_LAG_REPORT_ENABLED` | `false` | Send the maximum observed lag to Telegram |
| `TRUESIGHT_LAG_REPORT_INTERVAL_SECS` | `86400` | Seconds between lag reports |
| `TRUESIGHT_TELEGRAM_BOT_TOKEN` | — | Bot token used to send reports |
| `TRUESIGHT_TELEGRAM_BOT_TOKEN_FILE` | — | File containing the bot token |
| `TRUESIGHT_TELEGRAM_CHAT_ID` | — | Telegram user or chat that receives reports and collector alerts |
| `TRUESIGHT_TELEGRAM_BASE_URL` | `https://api.telegram.org` | Override for tests |
| `TRUESIGHT_TELEGRAM_TIMEOUT_SECS` | `15` | Telegram HTTP timeout |
| `TRUESIGHT_STEAM_TIMEOUT_SECS` | `30` | Steam HTTP timeout |
| `TRUESIGHT_RANKER_ENABLED` | `true` | Toggle rating fits |
| `TRUESIGHT_RANK_INTERVAL_SECS` | `300` | Seconds between fits |
| `TRUESIGHT_REGULARIZATION` | `1.0` | L2 lambda |
| `TRUESIGHT_MIN_RATED_GAMES` | `1` | Minimum games published |
| `TRUESIGHT_PATCH_START` | unset | Unix timestamp of current patch |
| `TRUESIGHT_PATCH_NAME` | `current` | Patch label |
| `TRUESIGHT_SNAPSHOT_RETENTION_DAYS` | `90` | Delete rating history older than N days; 0 = keep |
| `TRUESIGHT_AGGREGATE_RETENTION_DAYS` | `90` | Delete hourly match aggregates older than N days; 0 = keep |

Invalid numeric or boolean values are rejected at startup instead of silently
falling back to defaults.

Secrets can also be supplied through systemd credentials: if
`$CREDENTIALS_DIRECTORY` exists, Truesight reads `steam_api_keys` and
`telegram_bot_token` from it.

### Daily lag reports

The collector can send its maximum observed lag to a Telegram user once a day.
It records the highest true `lag_seconds` and `lag_matches` seen since the
previous report, along with the most recent sample, then posts a message like:

```
Truesight collector lag report
Max time lag: 2m 14s (313 matches)
Observed at: unix 1764512345
Current time lag: 3s (12 matches)
Samples: 288 known, 0 unknown
Cursor: 123456789
```

The head history is restored from `head_samples` on startup, so a normal restart no
longer produces a misleading maximum from the rate-based fallback. If the cursor
still predates the retained history, the report says **unknown** instead of
inventing a rate-based value.

Enable it with `TRUESIGHT_LAG_REPORT_ENABLED=true` and configure
`TRUESIGHT_TELEGRAM_BOT_TOKEN` plus `TRUESIGHT_TELEGRAM_CHAT_ID`. Failed sends
are retried after 10 minutes; the accumulated maximum is kept until a report is
delivered successfully.

The same Telegram credentials are used to alert when the collector encounters a
match parse error. The collector stops without advancing its checkpoint and
waits for a restart.

### Log redaction

Tracing output is wrapped in a redacting writer:

- every configured Steam API key and the Telegram bot token are replaced with
  `[REDACTED]`;
- values of sensitive query parameters (`key`, `password`, `token`, `secret`,
  etc.) are masked even if the value was not registered up front;
- internal `reqwest` URLs are stripped from request errors.

This applies to dependency logs as well. Match payloads contain account IDs but
are not persisted; only hourly aggregate counts, ratings, and hero metadata are
stored.

## NixOS module

The flake exports `nixosModules.default`:

```nix
{
  inputs.truesight.url = "github:serephus/truesight";

  outputs = { self, nixpkgs, truesight, ... }: {
    nixosConfigurations.host = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        truesight.nixosModules.default
        {
          services.truesight = {
            enable = true;
            bind = "0.0.0.0";          # or keep localhost and enable nginx
            port = 8080;
            openFirewall = true;
            steamApiKeysFile = "/run/secrets/steam_api_keys";

            # Optional: daily maximum-lag report via a Telegram bot.
            collector.lagReport = {
              enable = true;
              intervalSecs = 86400;
            };
            telegram = {
              botTokenFile = "/run/secrets/telegram_bot_token";
              chatId = "123456789";
            };

            patch = {
              name = "7.40";
              start = 1760000000;       # unix timestamp
            };

            # Default: keep rating history for 90 days (0 = forever).
            snapshotRetentionDays = 90;

            # Default: keep hourly match aggregates for 90 days (0 = forever).
            aggregateRetentionDays = 90;

            # Optional reverse proxy with TLS:
            # nginx.enable = true;
            # nginx.serverName = "dota.example.com";
            # nginx.enableACME = true;
            # nginx.forceSSL = true;
          };
        }
      ];
    };
  };
}
```

The module creates a `truesight` system user, manages
`/var/lib/truesight/truesight.redb` through systemd's `StateDirectory`, wires
dependencies/restarts, loads secrets through systemd credentials, and applies
systemd hardening.

## HTTP API

| Endpoint | Description |
|---|---|
| `GET /api/health` | Uptime, checkpoint, stored match count, snapshot times |
| `GET /api/heroes?period=day\|week\|month` | Latest hero leaderboard |
| `GET /api/trending?period=day\|week\|month&limit=5` | Top rating risers for the frozen period trending list |
| `GET /api/stats?period=day\|month` | Hourly (day) or daily (month) aggregate game statistics, mode ratios, and hero pick/win rates |
| `GET /api/stats/heroes/{hero_id}?period=…` | Hourly (day) or daily (month) pick/win-rate series for one hero |
| `GET /api/heroes/{hero_id}?period=…&min_games=20` | Hero detail, history, counters |

Hero responses include the anchored `window_start` and `window_end` timestamps.

`/api/trending` returns the heroes with the largest positive `delta` in the
period's frozen trending list. The list is updated at most once per period
(daily/weekly/monthly) or when the patch changes, so it stays stable between
refreshes. `limit` defaults to 5 and is clamped to 50.

`/api/stats` supports `period=day` and `period=month` (weekly is rejected).
Day buckets are hourly; month buckets are grouped by UTC day, stamped at the
start of each day. Only complete buckets are returned: the in-progress current
hour/day is excluded, and the response window ends at the last aligned bucket
boundary. Total games played and game-mode ratios count all public matches and
all `(lobby_type, game_mode)` combinations. Average game duration, hero pick
rate (picks divided by total hero picks), and hero win rate only count Ranked
All Pick matches.

The frontend is embedded in the binary (`assets/`), so no Node build step or
static file deployment is required. The UI has three top-level tabs — **Hero
strength** (the searchable leaderboard), **Trending**, and **Game stats** — with
day/week/month period sub-tabs (day/month only on Game stats), plus a hero
detail modal. Hero objects include `localized_name`,
`icon`, `icon_url`, `primary_attr`, `attack_type`, and `roles`, loaded from
Steam's `IEconDOTA2_570/GetHeroes` endpoint. Hero metadata is refreshed even
when the match collector is disabled, as long as Steam keys are configured.

A compiled-in snapshot of every hero is also used as a fallback: missing rows
are seeded into the `heroes` table at startup, and the API merges the fallback
with stored metadata on read. A Steam refresh always takes precedence.

## redb tables

| Table | Key | Value | Purpose |
|---|---|---|---|
| `collector_state` | `()` | `CollectorState` | Collector cursor + match counts (singleton row) |
| `head_samples` | sequence (`u64`) | timestamp (`u64`) | Collector head history, ordered by sequence |
| `heroes` | hero id (`u16`) | `HeroRow` | Hero metadata from Steam |
| `hero_matchups_hourly` | `(hour, hero_lo, hero_hi)` | `MatchupCounts` | Cross-team pair counts per hour |
| `hero_stats_hourly` | `(hour, hero_id)` | `HeroStatCounts` | Hero wins/games per hour (rateable) |
| `game_stats_hourly` | `hour` | `HourlyGameStats` | All matches, Ranked All Pick duration, and hero picks per hour |
| `game_modes_hourly` | `(hour, lobby_type, game_mode)` | `u64` | Match count per lobby/game-mode combination per hour |
| `ranked_hero_stats_hourly` | `(hour, hero_id)` | `HeroStatCounts` | Ranked All Pick hero picks/wins per hour |
| `ratings` | `RatingPeriod` | `SnapshotRecord` | Latest rating model + hero leaderboard |
| `trending` | `RatingPeriod` | `TrendingRecord` | Frozen trending-riser list per period |
| `rating_history` | `(RatingPeriod, patch, hero_id, computed_at)` | `HistoryRecord` | Rating history per hero |

Structured values implement redb's `Value` trait with a compact little-endian
binary encoding; `RatingPeriod` implements both `Value` and `Key` as a
one-byte enum discriminant. Keys are not duplicated inside stored values
(hero ids, rating periods, and history timestamps come from the key). All
tables are typed — storage no longer uses JSON. Collector batches update the
hourly aggregates, checkpoint, and stats in a single write transaction, so
replaying a batch after a crash cannot double-count.

## Operational notes

- redb defaults to a 1 GiB cache; Truesight caps it at 64 MiB by default
  (`TRUESIGHT_DB_CACHE_MB`) to keep memory usage predictable.
- A full ranked stream is roughly 1M matches/day. Hourly pre-aggregation keeps
  rating fits cheap: a month fit scans a few million aggregate rows instead of
  raw match payloads.
- Windows are clipped to the current patch when `TRUESIGHT_PATCH_START` is set.
  Patch boundaries are approximate to the hour.
- The API is read-only and unauthenticated. Keep the default localhost bind and
  put nginx in front for public deployments.
- Steam's sequence endpoint is global; unranked/non-All-Pick matches still
  advance the checkpoint and contribute to aggregate game/mode statistics, but
  only rated Ranked All Pick matches feed the rating aggregates.
- Malformed payloads stop the collector without advancing the checkpoint and
  send a Telegram notification when Telegram is configured; fix the parser and
  restart to resume.

## Model limitations

- Hero strength is an average effect. Same-team synergy and player skill are not
  modelled yet; the pair pseudo-likelihood also makes the displayed standard
  errors indicative rather than exact match-level confidence intervals.
- Patch boundaries are applied at the hourly aggregate granularity.
- The redb schema is created automatically at boot, but there is no migration
  framework yet. Recreate the database after incompatible schema changes.
- `TRUESIGHT_SNAPSHOT_RETENTION_DAYS` prunes `rating_history`; the latest
  per-period snapshot is always kept.
- `TRUESIGHT_AGGREGATE_RETENTION_DAYS` prunes old rows from the hourly
  aggregate tables; pruning runs daily in the ranker and at startup.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
nix build
```

## License

MIT.
