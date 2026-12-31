# Truesight

Truesight rates Dota 2 heroes from Valve's public match stream and turns them
into a small dashboard anyone can read. It shows which heroes are strong right
now, how that has changed over the day, week, or month, and how the wider game
is being played.

Live instance: <https://truesight.sereph.us>

## What it does today

- **Hero strength** — day, week, and month leaderboards using a
  Bradley–Terry model fitted to cross-team hero matchups. Each hero gets a
  rating, a trend versus the previous snapshot, and a win/loss breakdown
  against other heroes.
- **Hero relationships** — a force-directed graph of hero strength, pick rate,
  same-team synergy, and cross-team matchup advantages. Node rings show rating,
  arcs show pick rate, and edges show performance above or below expectation.
- **Game stats** — daily and monthly views of total games, average ranked
  match length, game-mode share, and hero pick/win rates over time.
- **Self-contained service** — one Rust binary collects matches, stores
  hourly aggregates in an embedded redb database, fits ratings, and serves the
  JSON API plus a static frontend with no separate web build or database
  server.
- **Ready for a home server** — a NixOS module manages the service,
  credentials, restarts, retention, and optional Telegram reporting.

It is a working service rather than a library. There are no CLI subcommands;
collector, ranker, and HTTP server run together and shut down cleanly on
Ctrl-C or SIGTERM.

```
Steam Web API ──► collector ──► redb hourly aggregates ──► ranker ──► ratings
                                   │                                  │
                                   └──── hero metadata / stats ───► HTTP API + UI
```

## Quick start

With Nix:

```bash
nix develop

export TRUESIGHT_STEAM_API_KEYS="key1,key2,key3"
cargo run
```

Open <http://127.0.0.1:8080>. The database is created automatically at
`./truesight.redb`; override that with `TRUESIGHT_DB_PATH`.

To work on the API or UI without Steam keys or live collection:

```bash
TRUESIGHT_COLLECTOR_ENABLED=false TRUESIGHT_RANKER_ENABLED=false cargo run
```

## How ingestion works

Truesight tails the newest public matches from Steam's match history endpoint.

- On first start live collection begins at the newest match. It persists a
  separate backfill record and uses spare collector capacity to backfill up to
  30 days of older matches in newest-first sequence chunks. A sequence override
  (`TRUESIGHT_START_SEQ`) can be used to change the live starting point.
- It resumes the live cursor and any unfinished backfill from checkpoints after
  restarts, filling the downtime gap without overlapping sequence ranges.
- Ranked All Pick games with 10 players, at least 10 minutes of play, and no
  abandons feed the rating model. Other public matches still count toward game
  and mode statistics.
- Valve excludes matches above 8500 MMR from the public web API, so those
  games are not represented in Truesight's stats or ratings.
- Multiple Steam keys are rotated. A built-in rate governor slows down when
  Steam starts throttling and speeds back up as the collector catches up, with
  a persisted 30-day head history used to estimate lag accurately across
  restarts.
- Malformed match data stops the collector without advancing the checkpoint so
  a fix can be deployed and restarted safely.

## Rating model

For each window (`day`, `week`, `month`), Truesight fits:

```
P(hero_a beats hero_b) = sigmoid(r_a - r_b + gamma * radiant_side)
```

- `r_h` is a hero's strength, `gamma` is the radiant-side advantage, and L2
  regularization keeps low-sample heroes near the average.
- Matches decay by time (half-life = half the window), so recent games matter
  more.
- Windows are anchored to the newest collected match rather than wall-clock
  time. A catching-up collector still computes a full window instead of
  producing a partial one at the live edge.
- If `TRUESIGHT_PATCH_START` is set, windows never include games from before
  the current patch. Snapshots carry the `TRUESIGHT_PATCH_NAME` label.
- A new snapshot is only stored when the underlying window or data changed.

Ratings are computed from hourly matchup aggregates, not raw match payloads.
The hero detail view shows raw matchup counts and who a hero beats or loses to.
The same hourly aggregation also records same-team hero pairs for the
relationship graph's synergy edges.

## Web UI and API

The UI is embedded in the binary and has three tabs:

- **Hero strength** — day/week/month leaderboard with search, rating history,
  and a hero detail modal.
- **Hero relationships** — day/week/month relationship graph. Click a hero to
  focus its strongest good and bad synergy and matchup edges; the relationship
  panel lists its best and worst partners and counters. Only edges with at
  least 100 games are considered, and only statistically significant edges are
  drawn: a two-sided binomial z-test against expected win rate, guarded by
  Benjamini–Hochberg at a 5% false discovery rate. The layout pulls connected
  heroes together while keeping higher-pick-rate heroes closer to the center.
- **Game stats** — day or month view of games, duration, mode share, and hero
  pick/win rates. In-progress buckets are excluded so charts only show complete
  hours or days.

Hero avatar icons and portraits for the built-in hero list are embedded in the
binary from `assets/hero-icons` and `assets/hero-portraits`. New heroes without
embedded assets fall back to Valve's Steam CDN.

JSON endpoints:

| Endpoint | Purpose |
|---|---|
| `GET /api/health` | Uptime, checkpoint, stored match count, last snapshot times |
| `GET /api/heroes?period=day\|week\|month` | Latest hero leaderboard |
| `GET /api/heroes/{hero_id}?period=…&min_games=20` | Hero detail, history, matchups |
| `GET /api/graph?period=day\|week\|month&min_games=100` | Hero relationship graph: nodes with rating/pick rate, synergy and matchup edges with observed vs expected win rates and BH-FDR significance flags |
| `GET /api/stats?period=day\|month` | Game stats: totals, duration, modes, heroes |
| `GET /api/stats/heroes/{hero_id}?period=day\|month` | Pick/win-rate series for one hero |

All responses are JSON. The API is read-only and has no authentication; keep
the default localhost bind or put a reverse proxy in front of it. Hero names,
icons, and attributes come from Steam, with a built-in snapshot used as a
fallback when metadata has not been fetched yet.

## Configuration

Everything is configured through environment variables. Invalid numeric or
boolean values fail at startup instead of silently falling back.

| Variable | Default | Meaning |
|---|---|---|
| `TRUESIGHT_BIND` | `127.0.0.1:8080` | HTTP listen address |
| `TRUESIGHT_LOG` / `RUST_LOG` | `info,truesight=debug` | Log filter |
| `TRUESIGHT_DB_PATH` | `truesight.redb` | Database file |
| `TRUESIGHT_DB_CACHE_MB` | `64` | redb page cache in MiB |
| `TRUESIGHT_STEAM_API_KEYS` | — | Comma/space-separated Steam keys |
| `TRUESIGHT_STEAM_API_KEYS_FILE` | — | File containing Steam keys |
| `TRUESIGHT_STEAM_BASE_URL` | `https://api.steampowered.com` | API override for tests |
| `TRUESIGHT_STEAM_TIMEOUT_SECS` | `30` | Steam HTTP timeout |
| `TRUESIGHT_COLLECTOR_ENABLED` | `true` | Enable match collection |
| `TRUESIGHT_POLL_INTERVAL_MS` | `5000` | Initial polling interval |
| `TRUESIGHT_MIN_POLL_INTERVAL_MS` | `2000` | Fastest polling interval |
| `TRUESIGHT_MAX_POLL_INTERVAL_MS` | `30000` | Slowest polling interval |
| `TRUESIGHT_BATCH_SIZE` | `100` | Matches per Steam request (max 100) |
| `TRUESIGHT_START_SEQ` | latest | First-boot live sequence override |
| `TRUESIGHT_BACKFILL_ENABLED` | `true` | Use spare capacity to backfill older matches |
| `TRUESIGHT_BACKFILL_DAYS` | `30` | Days of history covered when backfill is initialized |
| `TRUESIGHT_RANKER_ENABLED` | `true` | Enable rating fits |
| `TRUESIGHT_RANK_INTERVAL_SECS` | `300` | Seconds between rating fits |
| `TRUESIGHT_REGULARIZATION` | `1.0` | L2 regularization strength |
| `TRUESIGHT_MIN_RATED_GAMES` | `1` | Minimum games before a hero is rated |
| `TRUESIGHT_PATCH_NAME` | `current` | Patch label on snapshots |
| `TRUESIGHT_PATCH_START` | unset | Unix timestamp where the current patch starts |
| `TRUESIGHT_SNAPSHOT_RETENTION_DAYS` | `90` | Rating history retention (`0` = keep forever) |
| `TRUESIGHT_AGGREGATE_RETENTION_DAYS` | `90` | Hourly aggregate retention (`0` = keep forever) |
| `TRUESIGHT_LAG_REPORT_ENABLED` | `false` | Send daily max-lag reports to Telegram |
| `TRUESIGHT_LAG_REPORT_INTERVAL_SECS` | `86400` | Seconds between lag reports |
| `TRUESIGHT_TELEGRAM_BOT_TOKEN` | — | Telegram bot token |
| `TRUESIGHT_TELEGRAM_BOT_TOKEN_FILE` | — | File containing the bot token |
| `TRUESIGHT_TELEGRAM_CHAT_ID` | — | Telegram chat/user receiving reports and alerts |
| `TRUESIGHT_TELEGRAM_BASE_URL` | `https://api.telegram.org` | API override for tests |
| `TRUESIGHT_TELEGRAM_TIMEOUT_SECS` | `15` | Telegram HTTP timeout |

If `$CREDENTIALS_DIRECTORY` exists, secrets can also be supplied as
`steam_api_keys` and `telegram_bot_token` through systemd credentials.

Steam keys and the Telegram token are redacted from all log output, including
dependency logs and error URLs.

### Telegram reports and alerts

With `TRUESIGHT_LAG_REPORT_ENABLED=true` and Telegram credentials set, the
collector sends a daily message with the maximum observed lag and current lag.
Failed sends are retried after 10 minutes.

The same credentials send an alert if the collector stops on a match parse
error. The checkpoint is left unchanged so a restart resumes at the bad match.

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
            bind = "0.0.0.0";
            port = 8080;
            openFirewall = true;
            steamApiKeysFile = "/run/secrets/steam_api_keys";

            patch = {
              name = "7.40";
              start = 1760000000; # unix timestamp
            };

            collector.lagReport.enable = true;
            telegram = {
              botTokenFile = "/run/secrets/telegram_bot_token";
              chatId = "123456789";
            };
          };
        }
      ];
    };
  };
}
```

The module creates a `truesight` system user, stores the database under
`/var/lib/truesight`, loads secrets via systemd credentials, and applies
systemd hardening.

## Limits and things to know

- **History backfill uses spare capacity.** Backfill walks sequence intervals
  newest-first only while live collection is caught up and below the rate cap,
  handling sequence gaps without overlapping live data. It can be disabled with
  `TRUESIGHT_BACKFILL_ENABLED=false`. Fresh databases initialize backfill state
  automatically; existing databases without persisted backfill state log a
  warning and skip backfill.
- **Average hero effect only.** The rating model still fits average hero
  effects and does not feed same-team synergy or player skill back into
  ratings. The relationship graph shows synergy separately, shrunk toward
  expected win rates. Displayed standard errors are approximate.
- **Synergy history starts at first collection.** Same-team pairs are only
  aggregated from the moment this version runs; older matches are not
  backfilled from existing cross-team aggregates.
- **Patch boundaries are hourly.** `TRUESIGHT_PATCH_START` is applied at hourly
  aggregate granularity.
- **No schema migrations yet.** The redb schema is created automatically, but
  an incompatible schema change requires recreating the database.
- **Retention defaults to 90 days.** Old rating history and hourly aggregates
  are pruned daily; set the retention variables to `0` to keep them forever.
- **Steam rate limits are shared.** If Valve throttles the API, the collector
  backs off instead of hammering it, so lag can grow temporarily during busy
  periods.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
nix build
```

## License

GLWT (Good Luck With That) Public License. See [LICENSE](LICENSE).
