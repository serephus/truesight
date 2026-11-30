use crate::config::TelegramConfig;
use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde_json::json;

#[derive(Clone)]
pub struct TelegramClient {
    http: Client,
    base_url: String,
    bot_token: String,
    chat_id: String,
}

impl TelegramClient {
    pub fn new(cfg: &TelegramConfig) -> Result<Self> {
        if cfg.bot_token.trim().is_empty() {
            bail!("Telegram bot token is empty");
        }
        if cfg.chat_id.trim().is_empty() {
            bail!("Telegram chat id is empty");
        }
        let http = Client::builder()
            .timeout(cfg.timeout)
            .user_agent("truesight/0.1 (+https://github.com/serephus/truesight)")
            .build()
            .context("failed to build Telegram HTTP client")?;
        Ok(Self {
            http,
            base_url: cfg.base_url.clone(),
            bot_token: cfg.bot_token.clone(),
            chat_id: cfg.chat_id.clone(),
        })
    }

    pub async fn send_message(&self, text: &str) -> Result<()> {
        let url = format!("{}/bot{}/sendMessage", self.base_url, self.bot_token);
        let response = self
            .http
            .post(&url)
            .json(&json!({
                "chat_id": self.chat_id,
                "text": text,
                "disable_web_page_preview": true,
            }))
            .send()
            .await
            .map_err(|error| anyhow::anyhow!("Telegram request failed: {}", error.without_url()))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!(
                "Telegram API returned HTTP {status}: {}",
                truncate(&body, 300)
            );
        }
        Ok(())
    }
}

fn truncate(value: &str, max: usize) -> &str {
    if value.len() <= max {
        return value;
    }
    let mut end = max;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}
