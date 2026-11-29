//! Gotify Inbox — a configurable Terrazzo Panel plugin.
//!
//! Everything environment-specific comes from the host:
//!
//! * `base_url` / `max_messages` from the manifest `config` form (`get-config`)
//! * the application token from the OS keychain (`get-credential`)
//! * the HTTP GET itself goes through the host allowlist (`http-get`)
//!
//! There is no hardcoded credential anywhere in this crate, and no socket.

use panel_sdk::host_functions::{
    HttpError, config, config_or, credential, header, http_get,
};
use panel_sdk::{BadgeStatus, BadgeView, DisplayBlock, Plugin};

const CREDENTIAL_TOKEN: &str = "gotify.token";
const CONFIG_BASE_URL: &str = "base_url";
const CONFIG_MAX_MESSAGES: &str = "max_messages";
const DEFAULT_MAX_MESSAGES: u32 = 5;

#[derive(Default)]
struct GotifyInbox;

impl Plugin for GotifyInbox {
    fn fetch(&self) -> Vec<DisplayBlock> {
        let base_url = match config(CONFIG_BASE_URL) {
            Some(url) if !url.trim().is_empty() => url.trim().trim_end_matches('/').to_owned(),
            _ => return vec![hint("Set the Gotify base URL in the panel settings (⚙)")],
        };

        let token = match credential(CREDENTIAL_TOKEN) {
            Some(token) if !token.trim().is_empty() => token.trim().to_owned(),
            _ => return vec![hint("Add your Gotify application token in the panel settings (⚙)")],
        };

        let max_messages = config_or(CONFIG_MAX_MESSAGES, "5")
            .parse::<u32>()
            .unwrap_or(DEFAULT_MAX_MESSAGES)
            .clamp(1, 20);

        let url = format!("{base_url}/message?limit={max_messages}");

        let body = match http_get(&url, &[header("X-Gotify-Key", &token)]) {
            Ok(body) => body,
            Err(error) => return vec![failure(error)],
        };

        parse_messages(&body, base_url.as_str())
    }
}

/// Formats the `GET /message` payload into blocks.
fn parse_messages(body: &str, base_url: &str) -> Vec<DisplayBlock> {
    let payload: serde_json::Value = match serde_json::from_str(body) {
        Ok(payload) => payload,
        Err(err) => {
            return vec![DisplayBlock::Badge(BadgeView {
                status: BadgeStatus::Error,
                text: format!("unexpected response: {err}"),
            })]
        }
    };

    let messages = payload
        .get("messages")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();

    if messages.is_empty() {
        return vec![DisplayBlock::Badge(BadgeView {
            status: BadgeStatus::Ok,
            text: "no new messages".to_owned(),
        })];
    }

    let mut blocks = vec![DisplayBlock::Badge(BadgeView {
        status: BadgeStatus::Warn,
        text: format!("{} new", messages.len()),
    })];

    let lines: Vec<String> = messages
        .iter()
        .map(|message| {
            let title = message
                .get("title")
                .and_then(|value| value.as_str())
                .filter(|title| !title.is_empty())
                .unwrap_or("(no title)");
            let text = message
                .get("message")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            let text = truncate(text, 120);
            if text.is_empty() {
                title.to_owned()
            } else {
                format!("{title} — {text}")
            }
        })
        .collect();

    blocks.push(DisplayBlock::List(lines));

    if let Some(host) = base_url.split("//").nth(1) {
        blocks.push(DisplayBlock::Text(format!("source: {host}")));
    }

    blocks
}

fn truncate(text: &str, limit: usize) -> String {
    let text = text.replace(['\n', '\r'], " ");
    if text.chars().count() <= limit {
        return text;
    }
    let mut truncated: String = text.chars().take(limit).collect();
    truncated.push('…');
    truncated
}

fn hint(message: &str) -> DisplayBlock {
    DisplayBlock::Badge(BadgeView {
        status: BadgeStatus::Warn,
        text: message.to_owned(),
    })
}

fn failure(error: HttpError) -> DisplayBlock {
    let text = match error {
        HttpError::InvalidUrl(url) => format!("invalid url: {url}"),
        HttpError::NotAllowed(url) => format!("host not allowed: {url}"),
        HttpError::Timeout => "gotify timed out".to_owned(),
        HttpError::Network(err) => format!("network error: {err}"),
        HttpError::Status(status) => format!("gotify returned HTTP {}", status.code),
    };

    DisplayBlock::Badge(BadgeView {
        status: BadgeStatus::Error,
        text,
    })
}

panel_sdk::export_plugin!(GotifyInbox);
