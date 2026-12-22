use crate::hero_data;
use crate::model::HeroRow;
use crate::steam::SteamClient;
use crate::storage::Store;
use anyhow::Result;
use std::collections::HashSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

const REFRESH_INTERVAL: Duration = Duration::from_secs(300);
const MAX_AGE: u32 = 24 * 3600;

/// Inserts hardcoded metadata for any hero that is not stored yet. Rows use
/// version `1` so a successful Steam refresh (`updated_at = now`) always wins.
pub fn seed_fallback(store: &Store) -> Result<()> {
    let existing: HashSet<u16> = store
        .load_heroes()?
        .into_iter()
        .map(|(hero_id, _)| hero_id)
        .collect();
    let rows: Vec<(u16, HeroRow)> = hero_data::HEROES
        .iter()
        .filter(|hero| !existing.contains(&hero.id))
        .map(|hero| {
            (
                hero.id,
                HeroRow {
                    name: hero.name.to_owned(),
                    localized_name: hero.localized_name.to_owned(),
                    icon: hero.icon.to_owned(),
                    primary_attr: hero.primary_attr.to_owned(),
                    attack_type: hero.attack_type.to_owned(),
                    roles: hero.roles.iter().map(|role| (*role).to_owned()).collect(),
                    updated_at: 1,
                },
            )
        })
        .collect();
    if rows.is_empty() {
        return Ok(());
    }
    let count = rows.len();
    store.upsert_heroes(&rows)?;
    info!(count, "seeded hardcoded hero metadata");
    Ok(())
}

pub async fn run(store: Store, steam: SteamClient, ct: CancellationToken) -> Result<()> {
    let mut interval = tokio::time::interval(REFRESH_INTERVAL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = ct.cancelled() => break,
            _ = interval.tick() => {
                if let Err(error) = refresh(&store, &steam).await {
                    warn!(error = %format!("{error:#}"), "failed to refresh hero metadata");
                }
            }
        }
    }
    info!("hero refresh stopped");
    Ok(())
}

async fn refresh(store: &Store, steam: &SteamClient) -> Result<()> {
    let now = now();
    let last = store
        .load_heroes()?
        .into_iter()
        .map(|(_, row)| row.updated_at)
        .max()
        .unwrap_or(0);
    if last > 0 && now.saturating_sub(last) < MAX_AGE {
        return Ok(());
    }

    let heroes = steam.fetch_heroes().await?;
    if heroes.is_empty() {
        warn!("steam returned an empty hero list");
        return Ok(());
    }
    let rows: Vec<_> = heroes.iter().map(|hero| (hero.id, hero.row(now))).collect();
    store.upsert_heroes(&rows)?;
    info!(count = rows.len(), "refreshed hero metadata");
    Ok(())
}

fn now() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32
}

#[cfg(test)]
mod tests {
    use crate::model::Hero;
    use serde_json::json;

    #[test]
    fn hero_rows_use_cdn_slug() {
        let hero = Hero::from_value(&json!({
            "id": 1,
            "name": "npc_dota_hero_antimage",
            "localized_name": "Anti-Mage",
            "primary_attr": "agi",
            "attack_type": "Melee",
            "roles": ["Carry", "Escape", "Nuker"]
        }))
        .unwrap();
        let row = hero.row(42);
        assert_eq!(row.icon, "antimage");
        assert_eq!(row.roles, vec!["Carry", "Escape", "Nuker"]);
        assert_eq!(row.updated_at, 42);
    }
}
