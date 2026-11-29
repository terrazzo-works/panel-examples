//! Gotify Inbox — a configurable Terrazzo Panel plugin.
//!
//! Everything environment-specific comes from the host:
//!
//! * `base_url` / `max_messages` from the manifest `config` form (`get-config`)
//! * the application token from the OS keychain (`get-credential`)
//! * the HTTP GET itself goes through the host allowlist (`http-get`)
//!
//! There is no hardcoded credential anywhere in this crate, and no socket.
//!
//! The UI is **one tree**: a column holding a status badge, the message list,
//! and the source line. The panel may stack several plugins' trees; the host
//! owns spacing/colour scales.

use panel_sdk::host_functions::{config, config_or, credential, header, http_get, HttpError};
use panel_sdk::{Align, BadgeStatus, Plugin, Ui, UiBuilder};

const CREDENTIAL_TOKEN: &str = "gotify.token";
const CONFIG_BASE_URL: &str = "base_url";
const CONFIG_MAX_MESSAGES: &str = "max_messages";
const DEFAULT_MAX_MESSAGES: u32 = 5;

#[derive(Default)]
struct GotifyInbox;

impl Plugin for GotifyInbox {
    fn render(&self) -> Ui {
        let base_url = match config(CONFIG_BASE_URL) {
            Some(url) if !url.trim().is_empty() => url.trim().trim_end_matches('/').to_owned(),
            _ => return notice("Set the Gotify base URL in the plugin settings"),
        };

        let token = match credential(CREDENTIAL_TOKEN) {
            Some(token) if !token.trim().is_empty() => token.trim().to_owned(),
            _ => return notice("Add your Gotify application token in the plugin settings"),
        };

        let max_messages = config_or(CONFIG_MAX_MESSAGES, "5")
            .parse::<u32>()
            .unwrap_or(DEFAULT_MAX_MESSAGES)
            .clamp(1, 20);

        let url = format!("{base_url}/message?limit={max_messages}");

        match http_get(&url, &[header("X-Gotify-Key", &token)]) {
            Ok(body) => layout(&body, &base_url),
            Err(error) => failure(error),
        }
    }
}

/// Single-node tree: a warning badge for "needs configuration".
fn notice(message: &str) -> Ui {
    let mut ui = UiBuilder::new();
    let badge = ui.badge(BadgeStatus::Warn, message);
    ui.finish(badge)
}

/// Single-node tree: an error badge.
fn failure(error: HttpError) -> Ui {
    let text = match error {
        HttpError::InvalidUrl(url) => format!("invalid url: {url}"),
        HttpError::NotAllowed(url) => format!("host not allowed: {url}"),
        HttpError::Timeout => "gotify timed out".to_owned(),
        HttpError::Network(err) => format!("network error: {err}"),
        HttpError::Status(status) => format!("gotify returned HTTP {}", status.code),
    };

    let mut ui = UiBuilder::new();
    let badge = ui.badge(BadgeStatus::Error, text);
    ui.finish(badge)
}

/// The normal case: `column[ badge, list, divider, text ]`.
///
/// Nodes are pushed bottom-up and referenced by index, so the tree can nest as
/// deep as needed without touching memory layout.
fn layout(body: &str, base_url: &str) -> Ui {
    let (status, summary, lines) = summarise(body);
    let mut ui = UiBuilder::new();

    let badge = ui.badge(status, summary);
    let mut children = vec![badge];

    if !lines.is_empty() {
        let list = ui.list(lines);
        children.push(list);
    }

    if let Some(host) = base_url.split("//").nth(1) {
        let divider = ui.divider();
        children.push(divider);
        let source = ui.text(format!("source: {host}"));
        children.push(source);
    }

    let root = ui.column(&children, 8, Align::Start);
    ui.finish(root)
}

/// `GET /message` payload -> (badge status, badge text, message lines).
fn summarise(body: &str) -> (BadgeStatus, String, Vec<String>) {
    let payload: serde_json::Value = match serde_json::from_str(body) {
        Ok(payload) => payload,
        Err(err) => {
            return (
                BadgeStatus::Error,
                format!("unexpected response: {err}"),
                Vec::new(),
            )
        }
    };

    let messages = payload
        .get("messages")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();

    if messages.is_empty() {
        return (BadgeStatus::Ok, "no new messages".to_owned(), Vec::new());
    }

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

    (BadgeStatus::Warn, format!("{} new", messages.len()), lines)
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

panel_sdk::export_plugin!(GotifyInbox);
