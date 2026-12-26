mod codec;
mod collector;
mod config;
mod hero_assets;
mod hero_data;
mod heroes;
mod model;
mod period;
mod ranker;
mod rating;
mod redact;
mod steam;
mod storage;
mod telegram;
mod tls;
mod web;

use anyhow::{Context, Result, bail};
use config::Config;
use storage::Store;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let cfg = Config::load()?;
    let redactor = redact::Redactor::new(
        cfg.steam.keys.iter().cloned().chain(
            cfg.collector
                .lag_report
                .telegram
                .as_ref()
                .map(|telegram| telegram.bot_token.clone()),
        ),
    );
    init_tracing(&cfg.log, redactor);

    if !tls::install_ring_crypto_provider() {
        warn!("rustls crypto provider was already installed");
    }

    info!(
        version = env!("CARGO_PKG_VERSION"),
        git_sha = env!("TRUESIGHT_GIT_SHA"),
        build_date = env!("TRUESIGHT_BUILD_DATE"),
        bind = %cfg.bind,
        db_path = %cfg.db_path.display(),
        db_cache_mb = cfg.db_cache_mb,
        patch = cfg.ranker.patch.as_ref().map(|p| p.name.as_str()).unwrap_or(""),
        keys = cfg.steam.keys.len(),
        snapshot_retention_days = cfg.snapshot_retention_days,
        aggregate_retention_days = cfg.aggregate_retention_days,
        "starting truesight"
    );

    let db_cache_bytes = usize::try_from(cfg.db_cache_mb.saturating_mul(1024 * 1024))
        .context("TRUESIGHT_DB_CACHE_MB is too large")?;
    let store = Store::open(&cfg.db_path, db_cache_bytes)?;
    if let Err(error) = store.prune_history(cfg.snapshot_retention_days) {
        warn!(error = %format!("{error:#}"), "failed to prune old rating history");
    }
    if let Err(error) = store.prune_aggregates(cfg.aggregate_retention_days) {
        warn!(error = %format!("{error:#}"), "failed to prune old hourly aggregates");
    }
    if let Err(error) = heroes::seed_fallback(&store) {
        warn!(error = %format!("{error:#}"), "failed to seed hardcoded hero metadata; web will use the built-in fallback");
    }

    let steam = if cfg.steam.keys.is_empty() {
        None
    } else {
        Some(steam::SteamClient::new(&cfg.steam)?)
    };

    let ct = CancellationToken::new();
    let mut tasks = JoinSet::new();

    if let Some(steam) = steam.clone() {
        tasks.spawn(heroes::run(store.clone(), steam.clone(), ct.clone()));
    } else {
        warn!("no Steam API keys; hero metadata will not be loaded");
    }

    if cfg.collector.enabled {
        let steam = steam
            .clone()
            .context("collector is enabled but no Steam client could be built")?;
        tasks.spawn(collector::run(
            store.clone(),
            steam,
            cfg.collector.clone(),
            ct.clone(),
        ));
    } else {
        warn!("collector disabled; no new matches will be ingested");
    }

    if cfg.ranker.enabled {
        tasks.spawn(ranker::run(
            store.clone(),
            cfg.ranker.clone(),
            cfg.snapshot_retention_days,
            cfg.aggregate_retention_days,
            ct.clone(),
        ));
    } else {
        warn!("ranker disabled; ratings will not be refreshed");
    }

    let state = web::AppState::new(store);
    tasks.spawn(web::serve(state, cfg.bind, ct.clone()));

    let mut failed = false;
    tokio::select! {
        _ = shutdown_signal() => info!("shutdown signal received"),
        joined = tasks.join_next() => {
            match joined {
                Some(Ok(Err(error))) => {
                    error!(error = %format!("{error:#}"), "service task failed");
                    failed = true;
                }
                Some(Err(error)) => {
                    error!(error = %format!("{error:#}"), "service task panicked");
                    failed = true;
                }
                Some(Ok(Ok(()))) => {
                    warn!("service task exited unexpectedly");
                    failed = true;
                }
                None => {
                    warn!("all service tasks exited unexpectedly");
                    failed = true;
                }
            }
        }
    }

    ct.cancel();
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                warn!(error = %format!("{error:#}"), "task failed while shutting down");
                failed = true;
            }
            Err(error) => {
                warn!(error = %format!("{error:#}"), "task panicked while shutting down");
                failed = true;
            }
        }
    }
    info!("truesight stopped");
    if failed {
        bail!("one or more service tasks failed");
    }
    Ok(())
}

fn init_tracing(filter: &str, redactor: redact::Redactor) {
    let filter = EnvFilter::try_new(filter).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .with_writer(redact::RedactingMakeWriter::new(redactor))
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            warn!(error = %format!("{error:#}"), "failed to listen for Ctrl-C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                warn!(error = %format!("{error:#}"), "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn build_metadata_is_embedded() {
        assert!(!env!("TRUESIGHT_GIT_SHA").trim().is_empty());
        assert!(!env!("TRUESIGHT_BUILD_DATE").trim().is_empty());
    }
}
