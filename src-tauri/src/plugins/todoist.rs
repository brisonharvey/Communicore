use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::security::secrets;
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Duration;

const TODOIST_API_BASE: &str = "https://api.todoist.com/api/v1";

pub struct TodoistPlugin;

impl TodoistPlugin {
    pub fn new() -> Self {
        Self
    }
}

#[derive(Debug, Clone, Deserialize)]
struct TodoistDue {
    #[serde(default)]
    string: Option<String>,
    #[serde(default)]
    date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct TodoistTask {
    id: String,
    content: String,
    #[serde(default)]
    due: Option<TodoistDue>,
    #[serde(default)]
    priority: Option<u8>,
}

/// Splits optional `// <due_string>` suffix from quick-add input, e.g. `"Pay rent // tomorrow"`.
fn parse_quick_add(raw: &str) -> (String, Option<String>) {
    if let Some((content, due)) = raw.split_once("//") {
        let c = content.trim().to_string();
        let d = due.trim().to_string();
        if !c.is_empty() && !d.is_empty() {
            return (c, Some(d));
        }
    }
    (raw.trim().to_string(), None)
}

fn validate_task_id(id: &str) -> Result<&str, String> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!("Invalid Todoist task ID: {id}"));
    }
    Ok(trimmed)
}

/// Deserializes Todoist API v1 `{ "results": [...] }` or legacy bare JSON array `[...]`.
fn parse_tasks_json(body: &str) -> Result<Vec<TodoistTask>, String> {
    let val: Value =
        serde_json::from_str(body).map_err(|err| format!("Invalid Todoist JSON response: {err}"))?;

    let array_val = if val.is_array() {
        val
    } else if let Some(results) = val.get("results") {
        results.clone()
    } else {
        return Ok(Vec::new());
    };

    serde_json::from_value(array_val)
        .map_err(|err| format!("Failed to parse Todoist tasks: {err}"))
}

fn build_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    match CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|err| format!("Failed to initialize HTTP client: {err}"))
    }) {
        Ok(client) => Ok(client),
        Err(err) => Err(err.clone()),
    }
}

async fn load_token() -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(secrets::get_todoist_api_token)
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?
}

async fn fetch_today_tasks(filter_text: &str) -> Result<Vec<LauncherItem>, String> {
    let Some(token) = load_token().await? else {
        return Ok(vec![missing_token_item()]);
    };

    let client = build_client()?;
    let url = format!("{TODOIST_API_BASE}/tasks/filter");
    let mut tasks = Vec::new();
    let mut cursor: Option<String> = None;

    for _page in 0..5 {
        let mut req = client
            .get(&url)
            .query(&[("query", "today | overdue")])
            .bearer_auth(&token);
        if let Some(ref c) = cursor {
            req = req.query(&[("cursor", c.as_str())]);
        }
        let response = req
            .send()
            .await
            .map_err(|err| format!("Network error reaching Todoist: {err}"))?;

        let status = response.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Ok(vec![LauncherItem {
                id: "todoist:setup_token".to_string(),
                category: LauncherCategory::Todoist,
                title: "Update Todoist API Token".to_string(),
                subtitle: Some("Saved token was rejected (HTTP 401/403) · Enter to update in GNOME Keyring".to_string()),
                icon: None,
                score: 960,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: "todoist:setup_token".to_string(),
                },
            }]);
        }
        if !status.is_success() {
            return Err(format!("Todoist API returned HTTP {status}"));
        }

        let body = response
            .text()
            .await
            .map_err(|err| format!("Failed reading Todoist response: {err}"))?;
        tasks.extend(parse_tasks_json(&body)?);
        let next_cursor = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v.get("next_cursor").and_then(Value::as_str).map(String::from))
            .filter(|s| !s.is_empty());
        match next_cursor {
            Some(c) => cursor = Some(c),
            None => break,
        }
    }

    let needle = filter_text.trim().to_lowercase();
    if !needle.is_empty() {
        tasks.retain(|t| t.content.to_lowercase().contains(&needle));
    }

    if tasks.is_empty() {
        return Ok(vec![LauncherItem {
            id: "todoist:empty".to_string(),
            category: LauncherCategory::Todoist,
            title: if needle.is_empty() {
                "All clear — no Todoist tasks due today".to_string()
            } else {
                format!("No tasks due today matching \"{filter_text}\"")
            },
            subtitle: Some("Type `t <task>` to quick-add a task".to_string()),
            icon: None,
            score: 900,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "todoist:noop".to_string(),
            },
        }]);
    }

    let items = tasks
        .into_iter()
        .enumerate()
        .map(|(idx, task)| {
            let due_label = task
                .due
                .as_ref()
                .and_then(|d| d.string.as_deref().or(d.date.as_deref()))
                .unwrap_or("Today");
            let prio_label = match task.priority.unwrap_or(1) {
                4 => "P1 · ",
                3 => "P2 · ",
                2 => "P3 · ",
                _ => "",
            };
            LauncherItem {
                id: format!("todoist:task:{}", task.id),
                category: LauncherCategory::Todoist,
                title: task.content,
                subtitle: Some(format!("{prio_label}{due_label} · Enter to complete")),
                icon: None,
                score: 950 - (idx as i32).min(100),
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: format!("todoist:complete:{}", task.id),
                },
            }
        })
        .collect();

    Ok(items)
}

async fn create_task(raw_input: &str) -> Result<PluginExecutionResult, String> {
    let (content, due_string) = parse_quick_add(raw_input);
    if content.is_empty() {
        return Err("Enter a task description after `t `.".to_string());
    }

    let Some(token) = load_token().await? else {
        return Ok(PluginExecutionResult::needs_secret(
            "todoist",
            "Add your Todoist API token to GNOME Keyring first.",
        ));
    };

    let mut body = json!({ "content": content });
    if let Some(due) = due_string.as_deref() {
        body["due_string"] = json!(due);
    }

    let client = build_client()?;
    let url = format!("{TODOIST_API_BASE}/tasks");
    let response = client
        .post(&url)
        .bearer_auth(&token)
        .json(&body)
        .send()
        .await
        .map_err(|err| format!("Network error creating Todoist task: {err}"))?;

    let status = response.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Ok(PluginExecutionResult::needs_secret(
            "todoist",
            "Todoist rejected the stored API token. Please update it.",
        ));
    }
    if !status.is_success() {
        return Err(format!("Todoist API returned HTTP {status}"));
    }

    Ok(PluginExecutionResult::done(format!("Added to Todoist: {content}")))
}

async fn complete_task(task_id: &str) -> Result<PluginExecutionResult, String> {
    let valid_id = validate_task_id(task_id)?;

    let Some(token) = load_token().await? else {
        return Ok(PluginExecutionResult::needs_secret(
            "todoist",
            "Add your Todoist API token to GNOME Keyring first.",
        ));
    };

    let client = build_client()?;
    let url = format!("{TODOIST_API_BASE}/tasks/{valid_id}/close");
    let response = client
        .post(&url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|err| format!("Network error completing Todoist task: {err}"))?;

    let status = response.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Ok(PluginExecutionResult::needs_secret(
            "todoist",
            "Todoist rejected the stored API token. Please update it.",
        ));
    }
    if !status.is_success() {
        return Err(format!("Todoist API returned HTTP {status}"));
    }

    Ok(PluginExecutionResult::keep_open_and_refresh("Task completed in Todoist"))
}

fn missing_token_item() -> LauncherItem {
    LauncherItem {
        id: "todoist:setup_token".to_string(),
        category: LauncherCategory::Todoist,
        title: "Connect Todoist API Token".to_string(),
        subtitle: Some("No Todoist token in GNOME Keyring · Enter to configure".to_string()),
        icon: None,
        score: 960,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::Plugin,
            payload: "todoist:setup_token".to_string(),
        },
    }
}

impl Plugin for TodoistPlugin {
    fn name(&self) -> &'static str {
        "todoist"
    }

    fn matches_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let trimmed = start.trim_end();
        start.starts_with("t ") || trimmed == "td" || start.starts_with("td ")
    }

    fn supports_async_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let trimmed = start.trim_end();
        trimmed == "td" || start.starts_with("td ")
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let start = query.trim_start();
        let trimmed = start.trim_end();

        if let Some(rest) = start.strip_prefix("t ") {
            let task = rest.trim();
            let (content, due) = parse_quick_add(task);
            let title = if content.is_empty() {
                "Add Todoist task...".to_string()
            } else {
                format!("Add Todoist task: {content}")
            };
            let subtitle = match due {
                Some(d) => format!("Due: {d} · Enter to add via Todoist API"),
                None => "Enter to add to Inbox (tip: append `// tomorrow` for a due date)".to_string(),
            };

            return vec![LauncherItem {
                id: format!("todoist:add:{task}"),
                category: LauncherCategory::Todoist,
                title,
                subtitle: Some(subtitle),
                icon: None,
                score: 950,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: format!("todoist:add:{task}"),
                },
            }];
        }

        if trimmed == "td" || start.starts_with("td ") {
            return vec![LauncherItem {
                id: "todoist:loading".to_string(),
                category: LauncherCategory::Todoist,
                title: "Loading Today's Todoist Tasks...".to_string(),
                subtitle: Some("Fetching due & overdue tasks from Todoist".to_string()),
                icon: None,
                score: 940,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: "todoist:refresh_today".to_string(),
                },
            }];
        }

        Vec::new()
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        Box::pin(async move {
            let start = query.trim_start();
            let filter = start.strip_prefix("td").unwrap_or("").trim();
            fetch_today_tasks(filter).await
        })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if payload == "todoist:setup_token" {
                return Ok(PluginExecutionResult::needs_secret(
                    "todoist",
                    "Enter your Todoist API token to store in GNOME Keyring.",
                ));
            }
            if payload == "todoist:noop" {
                return Ok(PluginExecutionResult::done("No action needed"));
            }
            if payload == "todoist:refresh_today" {
                return Ok(PluginExecutionResult::keep_open_and_refresh(
                    "Refreshing Todoist tasks",
                ));
            }
            if let Some(raw_task) = payload.strip_prefix("todoist:add:") {
                return create_task(raw_task).await;
            }
            if let Some(task_id) = payload.strip_prefix("todoist:complete:") {
                return complete_task(task_id).await;
            }
            Err(format!("Unknown Todoist action: {payload}"))
        })
    }

    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            let trimmed = command.trim();
            let lower = trimmed.to_ascii_lowercase();
            if lower == "today" || lower == "list" || lower == "tasks" {
                let items = fetch_today_tasks("").await?;
                if items.first().map(|i| i.id.as_str()) == Some("todoist:setup_token") {
                    return Ok(PluginExecutionResult::needs_secret(
                        "todoist",
                        "Add your Todoist API token in GNOME Keyring to view tasks.",
                    ));
                }
                let summary: Vec<String> = items
                    .iter()
                    .take(5)
                    .map(|i| i.title.clone())
                    .collect();
                return Ok(PluginExecutionResult::done(format!(
                    "Today's tasks: {}",
                    summary.join(" · ")
                )));
            }

            let task_text = trimmed
                .strip_prefix("add ")
                .or_else(|| trimmed.strip_prefix("Add "))
                .or_else(|| trimmed.strip_prefix("create "))
                .unwrap_or(trimmed);
            create_task(task_text).await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quick_add_with_optional_due() {
        assert_eq!(
            parse_quick_add("Buy groceries // tomorrow"),
            ("Buy groceries".to_string(), Some("tomorrow".to_string()))
        );
        assert_eq!(
            parse_quick_add("Read Rust book"),
            ("Read Rust book".to_string(), None)
        );
    }

    #[test]
    fn validates_task_ids_strictly() {
        assert!(validate_task_id("8492014912").is_ok());
        assert!(validate_task_id("abc_123-xyz").is_ok());
        assert!(validate_task_id("../projects").is_err());
        assert!(validate_task_id("123?foo=bar").is_err());
        assert!(validate_task_id("").is_err());
    }

    #[test]
    fn parses_v1_results_wrapper_and_bare_array() {
        let v1 = r#"{"results":[{"id":"101","content":"Ship Phase 5","due":{"string":"today"},"priority":4}]}"#;
        let parsed = parse_tasks_json(v1).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "101");
        assert_eq!(parsed[0].content, "Ship Phase 5");

        let bare = r#"[{"id":"202","content":"Test bare"}]"#;
        let parsed_bare = parse_tasks_json(bare).unwrap();
        assert_eq!(parsed_bare.len(), 1);
        assert_eq!(parsed_bare[0].id, "202");
    }
}
