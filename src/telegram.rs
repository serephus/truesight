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
            .map_err(|error| error.without_url())
            .context("Telegram request failed")?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::TelegramConfig;
    use std::time::Duration;
    use tokio::net::TcpListener;

    fn config(base_url: String) -> TelegramConfig {
        TelegramConfig {
            base_url,
            bot_token: "123456:secret-token".to_owned(),
            chat_id: "1".to_owned(),
            timeout: Duration::from_secs(2),
        }
    }

    #[test]
    fn truncates_at_a_character_boundary() {
        assert_eq!(truncate("hello", 10), "hello");
        assert_eq!(truncate("hello", 3), "hel");
        assert_eq!(truncate("éé", 1), "");
        assert_eq!(truncate("éé", 2), "é");
    }

    #[tokio::test]
    async fn failed_send_reports_the_transport_cause_without_the_token() {
        // The binary installs this at startup; tests build clients directly.
        let _ = rustls::crypto::ring::default_provider().install_default();

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            // Accept one connection and immediately drop it, forcing a
            // transport error before a response is received.
            let _ = listener.accept().await;
        });

        let client = TelegramClient::new(&config(format!("http://{address}"))).unwrap();
        let error = client.send_message("hello").await.unwrap_err();
        let message = format!("{error:#}");

        assert!(message.contains("Telegram request failed"));
        assert!(
            !message.contains("secret-token"),
            "error leaked the bot token: {message}"
        );
        assert!(
            message.len() > "Telegram request failed: error sending request".len(),
            "error did not include the transport cause: {message}"
        );
    }
}
