//! GitHub Status — a 2.0 contract example that actually nests.
//!
//! It is deliberately credential-free: GitHub's status API is public, so the
//! whole permission story here is "one allowlisted GET".
//!
//! What it demonstrates:
//!
//! * `get-config` for `base_url` / `max_components` (the manifest renders the
//!   form; `base_url` also feeds the host's HTTP allowlist);
//! * `http-get`, refused by the host unless the host is allowlisted;
//! * the whole node set: `row`, `column`, `grid`, `divider`, `badge`, `text`,
//!   `list` — including a **grid of rows**, which is how a real dashboard is
//!   built without the contract needing recursive types;
//! * graceful degradation: every failure path returns a one-node tree with an
//!   error badge instead of trapping.
//!
//! A plugin only declares structure — colour, radius and spacing scale belong to
//! the host, which is why nothing here names a colour.

use panel_sdk::host_functions::{config, config_or, http_get, HttpError};
use panel_sdk::{Align, BadgeStatus, Plugin, Ui, UiBuilder};

const CONFIG_BASE_URL: &str = "base_url";
const CONFIG_MAX_COMPONENTS: &str = "max_components";
const DEFAULT_BASE_URL: &str = "https://www.githubstatus.com";
const DEFAULT_MAX_COMPONENTS: u32 = 6;

#[derive(Default)]
struct GithubStatus;

impl Plugin for GithubStatus {
    fn render(&self) -> Ui {
        let base = config(CONFIG_BASE_URL)
            .map(|value| value.trim().trim_end_matches('/').to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());

        let max_components = config_or(CONFIG_MAX_COMPONENTS, "6")
            .parse::<u32>()
            .unwrap_or(DEFAULT_MAX_COMPONENTS)
            .clamp(1, 12);

        let url = format!("{base}/api/v2/summary.json");

        match http_get(&url, &[]) {
            Ok(body) => dashboard(&body, &base, max_components),
            Err(error) => failure(error),
        }
    }
}

/// The normal case: `column[ row[badge, count], divider, grid[row…], list ]`.
fn dashboard(body: &str, base: &str, max_components: u32) -> Ui {
    let payload: serde_json::Value = match serde_json::from_str(body) {
        Ok(payload) => payload,
        Err(err) => return single_badge(BadgeStatus::Error, format!("bad response: {err}")),
    };

    let indicator = payload
        .pointer("/status/indicator")
        .and_then(|value| value.as_str())
        .unwrap_or("unknown");
    let description = payload
        .pointer("/status/description")
        .and_then(|value| value.as_str())
        .unwrap_or("GitHub status unavailable");

    let components = components(&payload, max_components);
    let incidents = incident_names(&payload);

    let mut ui = UiBuilder::new();

    // Header: overall indicator plus how many components are listed.
    let overall = ui.badge(indicator_status(indicator), description.to_owned());
    let count = ui.text(format!("{} 个组件", components.len()));
    let header = ui.row(&[overall, count], 8, Align::Center);

    let divider = ui.divider();
    let mut children = vec![header, divider];

    if !components.is_empty() {
        // A grid of rows: each cell is its own little row, so the dashboard can
        // show "name … state" pairs two per line without the contract needing
        // nested lists.
        let mut cells = Vec::with_capacity(components.len());
        for (name, status) in &components {
            let label = ui.text(name.clone());
            let state = ui.badge(*status, status_label(*status));
            cells.push(ui.row(&[label, state], 6, Align::Center));
        }
        let grid = ui.grid(&cells, 6, 2);
        children.push(grid);
    }

    if !incidents.is_empty() {
        let divider = ui.divider();
        children.push(divider);
        children.push(ui.list(incidents));
    }

    children.push(ui.text(format!("source: {}", host_of(base))));

    let root = ui.column(&children, 8, Align::Start);
    ui.finish(root)
}

/// `(name, state)` for leaf components. GitHub also reports *groups* (for
/// example "Git Operations"), which would only duplicate their children.
fn components(payload: &serde_json::Value, limit: u32) -> Vec<(String, BadgeStatus)> {
    let Some(entries) = payload.get("components").and_then(|value| value.as_array()) else {
        return Vec::new();
    };

    entries
        .iter()
        .filter(|entry| entry.get("group").and_then(|group| group.as_bool()) != Some(true))
        .filter(|entry| {
            !entry
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or_default()
                .is_empty()
        })
        .take(limit as usize)
        .map(|entry| {
            let name = entry
                .get("name")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned();
            let status = entry
                .get("status")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            (truncate(&name, 28), component_status(status))
        })
        .collect()
}

fn incident_names(payload: &serde_json::Value) -> Vec<String> {
    let Some(entries) = payload.get("incidents").and_then(|value| value.as_array()) else {
        return Vec::new();
    };

    entries
        .iter()
        .filter_map(|entry| entry.get("name").and_then(|value| value.as_str()))
        .map(|name| truncate(name, 90))
        .collect()
}

/// GitHub's overall indicator: `none` / `minor` / `major` / `critical`.
fn indicator_status(indicator: &str) -> BadgeStatus {
    match indicator {
        "none" => BadgeStatus::Ok,
        "minor" => BadgeStatus::Warn,
        "major" | "critical" => BadgeStatus::Error,
        _ => BadgeStatus::Warn,
    }
}

/// Per-component state, as reported under `components[].status`.
fn component_status(status: &str) -> BadgeStatus {
    match status {
        "operational" => BadgeStatus::Ok,
        "degraded_performance" | "partial_outage" | "under_maintenance" => BadgeStatus::Warn,
        "major_outage" => BadgeStatus::Error,
        _ => BadgeStatus::Warn,
    }
}

fn status_label(status: BadgeStatus) -> &'static str {
    match status {
        BadgeStatus::Ok => "正常",
        BadgeStatus::Warn => "降级",
        BadgeStatus::Error => "故障",
    }
}

fn failure(error: HttpError) -> Ui {
    let message = match error {
        HttpError::InvalidUrl(url) => format!("invalid url: {url}"),
        HttpError::NotAllowed(url) => format!("host not allowed: {url}"),
        HttpError::Timeout => "github status timed out".to_owned(),
        HttpError::Network(err) => format!("network error: {err}"),
        HttpError::Status(status) => format!("github status returned HTTP {}", status.code),
    };

    single_badge(BadgeStatus::Error, message)
}

/// Single-node tree: the whole panel degrades to one badge.
fn single_badge(status: BadgeStatus, text: String) -> Ui {
    let mut ui = UiBuilder::new();
    let badge = ui.badge(status, text);
    ui.finish(badge)
}

fn host_of(url: &str) -> String {
    url.split("//")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or(url)
        .to_owned()
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let mut truncated: String = text.chars().take(limit).collect();
    truncated.push('…');
    truncated
}

panel_sdk::export_plugin!(GithubStatus);

#[cfg(test)]
mod tests {
    use super::*;
    use panel_sdk::{Layout, Node};

    const SUMMARY: &str = r#"{
        "status": { "indicator": "minor", "description": "Minor Service Outage" },
        "components": [
            { "name": "Git Operations", "status": "partial_outage", "group": true },
            { "name": "API Requests", "status": "operational" },
            { "name": "Webhooks", "status": "major_outage" },
            { "name": "Issues", "status": "degraded_performance", "group": false },
            { "name": "Pull Requests", "status": "operational" }
        ],
        "incidents": [ { "name": "Incident with API Requests" } ]
    }"#;

    fn payload() -> serde_json::Value {
        serde_json::from_str(SUMMARY).unwrap()
    }

    #[test]
    fn groups_are_skipped_and_component_states_map_to_badges() {
        let components = components(&payload(), 10);

        // The group "Git Operations" duplicates its children, so it is dropped.
        assert_eq!(
            components
                .iter()
                .map(|(name, status)| (name.as_str(), *status))
                .collect::<Vec<_>>(),
            vec![
                ("API Requests", BadgeStatus::Ok),
                ("Webhooks", BadgeStatus::Error),
                ("Issues", BadgeStatus::Warn),
                ("Pull Requests", BadgeStatus::Ok),
            ]
        );
    }

    #[test]
    fn the_component_limit_is_honoured() {
        assert_eq!(components(&payload(), 2).len(), 2);
    }

    #[test]
    fn overall_indicator_drives_the_badge() {
        assert_eq!(indicator_status("none"), BadgeStatus::Ok);
        assert_eq!(indicator_status("minor"), BadgeStatus::Warn);
        assert_eq!(indicator_status("major"), BadgeStatus::Error);
        assert_eq!(indicator_status("critical"), BadgeStatus::Error);
    }

    #[test]
    fn incidents_are_listed_by_name() {
        assert_eq!(
            incident_names(&payload()),
            vec!["Incident with API Requests".to_owned()]
        );
    }

    #[test]
    fn the_dashboard_is_one_tree_with_nested_rows() {
        let ui = dashboard(SUMMARY, "https://www.githubstatus.com", 6);

        // Root is the outer column …
        assert!(matches!(&ui.nodes[ui.root as usize], Node::Column(_)));
        // … and it contains a grid, which is what makes this example different
        // from a flat "list of blocks" plugin.
        assert!(
            ui.nodes.iter().any(|node| matches!(node, Node::Grid(_))),
            "expected a nested grid of component rows"
        );
        // Each grid cell is a row of its own: name + state badge.
        assert!(ui.nodes.iter().any(|node| matches!(
            node,
            Node::Row(Layout {
                align: Align::Center,
                ..
            })
        )));
    }

    #[test]
    fn a_broken_response_degrades_to_one_error_badge() {
        let ui = dashboard("<html>not json</html>", "https://www.githubstatus.com", 6);
        assert!(matches!(
            &ui.nodes[ui.root as usize],
            Node::Badge(badge) if badge.status == BadgeStatus::Error
        ));
    }

    #[test]
    fn the_source_line_drops_the_scheme() {
        assert_eq!(
            host_of("https://www.githubstatus.com"),
            "www.githubstatus.com"
        );
        assert_eq!(host_of("http://127.0.0.1:8080/x"), "127.0.0.1:8080");
    }
}
