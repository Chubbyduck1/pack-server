use crate::config::{CONFIG_PATH, Config, load_config};
use crate::pack::{Pack, load_pack_directory, pack_diff};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<RwLock<Config>>,
    pub packs: Arc<tokio::sync::RwLock<HashMap<String, Pack>>>,
}

impl AppState {
    pub async fn reload(&self, prefix: &str) -> std::io::Result<()> {
        self.reload_config(prefix);
        self.reload_packs(prefix).await
    }

    fn reload_config(&self, prefix: &str) {
        let new = match load_config(CONFIG_PATH) {
            Ok(new) => new,
            Err(e) => return tracing::error!("{prefix}: config not loaded, keeping current: {e}"),
        };

        let mut cfg = self.config.write().unwrap();
        if new.port != cfg.port {
            tracing::warn!(
                "{prefix}: port change {} -> {} needs a restart",
                cfg.port,
                new.port
            );
        }

        tracing::info!("{prefix}: config loaded (public url {})", new.public_url);

        *cfg = Config {
            port: cfg.port,
            ..new
        };
    }

    async fn reload_packs(&self, prefix: &str) -> std::io::Result<()> {
        let new = load_pack_directory(Path::new("packs")).await?;
        let mut packs = self.packs.write().await;
        let (added, removed, changed) = pack_diff(&packs, &new);

        tracing::info!(
            "{prefix}: {} pack(s), {added} added, {removed} removed, {changed} changed on disk",
            new.len()
        );

        *packs = new;
        Ok(())
    }
}
