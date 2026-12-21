use crate::commands::clipboard::{self, ClipboardStore};
use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::RwLock;
use std::time::{Duration, Instant};
use tokio::process::Command as TokioCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BitwardenBackend {
    Rbw,
    Bw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VaultEntry {
    id: String,
    name: String,
    username: String,
    folder: String,
    has_totp: bool,
}

pub struct BitwardenPlugin {
    clipboard: ClipboardStore,
}

impl BitwardenPlugin {
    pub fn new(clipboard: ClipboardStore) -> Self {
        Self { clipboard }
    }
}

type CachedBackend = Option<(Instant, Option<BitwardenBackend>)>;

async fn detect_backend() -> Option<BitwardenBackend> {
    static BACKEND_CACHE: std::sync::OnceLock<RwLock<CachedBackend>> =
        std::sync::OnceLock::new();
    let cache = BACKEND_CACHE.get_or_init(|| RwLock::new(None));
    if let Ok(guard) = cache.read() {
        if let Some((checked_at, cached)) = *guard {
            let ttl = if cached.is_some() {
                Duration::from_secs(60)
            } else {
                Duration::from_secs(15)
            };
            if checked_at.elapsed() < ttl {
                return cached;
            }
        }
    }

    let mut found = None;
    for (bin, kind) in [("rbw", BitwardenBackend::Rbw), ("bw", BitwardenBackend::Bw)] {
        let ok = TokioCommand::new(bin)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            found = Some(kind);
            break;
        }
    }
    if let Ok(mut guard) = cache.write() {
        *guard = Some((Instant::now(), found));
    }
    found
}

fn validate_entry_id(id: &str) -> Result<&str, String> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("Invalid Bitwarden item ID.".to_string());
    }
    Ok(trimmed)
}

fn parse_rbw_list(stdout: &str) -> Vec<VaultEntry> {
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim_end_matches('\r');
            if trimmed.is_empty() {
                return None;
            }
            let mut parts = trimmed.split('\t');
            let id = parts.next()?.trim().to_string();
            let name = parts.next().unwrap_or("").trim().to_string();
            let username = parts.next().unwrap_or("").trim().to_string();
            let folder = parts.next().unwrap_or("").trim().to_string();
            if id.is_empty() || name.is_empty() {
                return None;
            }
            Some(VaultEntry {
                id,
                name,
                username,
                folder,
                has_totp: true, // rbw checks TOTP on demand via `rbw code`
            })
        })
        .collect()
}

fn parse_bw_list_json(stdout: &str) -> Vec<VaultEntry> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(stdout) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|v| {
            let id = v.get("id")?.as_str()?.trim().to_string();
            let name = v.get("name")?.as_str()?.trim().to_string();
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let login = v.get("login");
            let username = login
                .and_then(|l| l.get("username"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let has_totp = login
                .and_then(|l| l.get("totp"))
                .and_then(Value::as_str)
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            Some(VaultEntry {
                id,
                name,
                username,
                folder: String::new(),
                has_totp,
            })
        })
        .collect()
}

fn score_vault_entry(entry: &VaultEntry, needle: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(850);
    }
    let name = entry.name.to_lowercase();
    let user = entry.username.to_lowercase();
    let folder = entry.folder.to_lowercase();
    if name == needle {
        return Some(980);
    }
    if name.starts_with(needle) {
        return Some(930);
    }
    if name.contains(needle) {
        return Some(870);
    }
    if user.contains(needle) {
        return Some(810);
    }
    if folder.contains(needle) {
        return Some(750);
    }
    None
}

async fn copy_secret_with_autoclear(
    clipboard: &ClipboardStore,
    secret: &str,
) -> Result<(), String> {
    clipboard::copy_sensitive_with_autoclear(clipboard, secret).await
}

async fn copy_plain_text(text: &str) -> Result<(), String> {
    let owned = text.to_string();
    tokio::task::spawn_blocking(move || {
        let mut child = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("Failed to invoke wl-copy: {err}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(err) = stdin.write_all(owned.as_bytes()) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Failed writing to clipboard: {err}"));
            }
        }
        let status = child
            .wait()
            .map_err(|err| format!("wl-copy failed: {err}"))?;
        if !status.success() {
            return Err("wl-copy exited with non-zero status.".to_string());
        }
        Ok(())
    })
    .await
    .map_err(|err| format!("Clipboard task failed: {err}"))?
}

fn setup_missing_cli_item() -> LauncherItem {
    LauncherItem {
        id: "bitwarden:install".to_string(),
        category: LauncherCategory::Bitwarden,
        title: "Install Bitwarden CLI (rbw recommended)".to_string(),
        subtitle: Some("Run `cargo install rbw` then `rbw config set email <you> && rbw register`".to_string()),
        icon: None,
        score: 960,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::Copy,
            payload: "cargo install rbw".to_string(),
        },
    }
}

fn locked_vault_item(backend: BitwardenBackend) -> LauncherItem {
    match backend {
        BitwardenBackend::Rbw => LauncherItem {
            id: "bitwarden:unlock".to_string(),
            category: LauncherCategory::Bitwarden,
            title: "Unlock Bitwarden Vault (rbw)".to_string(),
            subtitle: Some("Vault is locked · Press Enter to unlock via pinentry".to_string()),
            icon: None,
            score: 970,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "bitwarden:unlock".to_string(),
            },
        },
        BitwardenBackend::Bw => LauncherItem {
            id: "bitwarden:unlock-bw".to_string(),
            category: LauncherCategory::Bitwarden,
            title: "Bitwarden CLI (bw) is Locked".to_string(),
            subtitle: Some("Unlock via `bw unlock` or install `rbw` for automatic background unlock".to_string()),
            icon: None,
            score: 970,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: "bw unlock".to_string(),
            },
        },
    }
}

fn control_items(filter: &str) -> Vec<LauncherItem> {
    let lower = filter.trim().to_lowercase();
    let mut out = Vec::new();
    if lower == "sync" {
        out.push(LauncherItem {
            id: "bitwarden:sync".to_string(),
            category: LauncherCategory::Bitwarden,
            title: "Sync Bitwarden Vault".to_string(),
            subtitle: Some("Fetch latest logins from Bitwarden server".to_string()),
            icon: None,
            score: 980,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "bitwarden:noop".to_string(),
            },
        });
    } else if lower == "lock" {
        out.push(LauncherItem {
            id: "bitwarden:lock".to_string(),
            category: LauncherCategory::Bitwarden,
            title: "Lock Bitwarden Vault".to_string(),
            subtitle: Some("Immediately lock the local Bitwarden agent".to_string()),
            icon: None,
            score: 980,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "bitwarden:lock".to_string(),
            },
        });
    } else if lower == "unlock" {
        out.push(LauncherItem {
            id: "bitwarden:unlock".to_string(),
            category: LauncherCategory::Bitwarden,
            title: "Unlock Bitwarden Vault".to_string(),
            subtitle: Some("Open rbw pinentry prompt to unlock vault".to_string()),
            icon: None,
            score: 980,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "bitwarden:unlock".to_string(),
            },
        });
    }
    out
}

impl Plugin for BitwardenPlugin {
    fn name(&self) -> &'static str {
        "bitwarden"
    }

    fn matches_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let trimmed = start.trim_end();
        trimmed.eq_ignore_ascii_case("bw") || start.to_ascii_lowercase().starts_with("bw ")
    }

    fn supports_async_query(&self, query: &str) -> bool {
        let filter = query
            .trim_start()
            .get(2..)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        !matches!(filter.as_str(), "sync" | "lock" | "unlock")
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let filter = query.trim_start().get(2..).unwrap_or("").trim();
        let controls = control_items(filter);
        if !controls.is_empty() {
            return controls;
        }

        vec![LauncherItem {
            id: "bitwarden:loading".to_string(),
            category: LauncherCategory::Bitwarden,
            title: if filter.is_empty() {
                "Searching Bitwarden Vault…".to_string()
            } else {
                format!("Searching Bitwarden for \"{filter}\"…")
            },
            subtitle: Some("↵ Password (30s clear) · Ctrl+↵ Username · Alt+↵ 2FA TOTP".to_string()),
            icon: None,
            score: 940,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "bitwarden:noop".to_string(),
            },
        }]
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        Box::pin(async move {
            let filter = query.trim_start().get(2..).unwrap_or("").trim();
            let controls = control_items(filter);
            if !controls.is_empty() {
                return Ok(controls);
            }

            let Some(backend) = detect_backend().await else {
                return Ok(vec![setup_missing_cli_item()]);
            };

            let entries = match backend {
                BitwardenBackend::Rbw => {
                    let unlocked = TokioCommand::new("rbw")
                        .arg("unlocked")
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .await
                        .map(|s| s.success())
                        .unwrap_or(false);
                    if !unlocked {
                        return Ok(vec![locked_vault_item(backend)]);
                    }

                    let output = TokioCommand::new("rbw")
                        .arg("list")
                        .arg("--fields")
                        .arg("id,name,user,folder")
                        .stdin(Stdio::null())
                        .stderr(Stdio::piped())
                        .output()
                        .await
                        .map_err(|err| format!("Failed running rbw list: {err}"))?;

                    if !output.status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        return Err(format!("rbw list failed: {}", stderr.trim()));
                    }
                    parse_rbw_list(&String::from_utf8_lossy(&output.stdout))
                }
                BitwardenBackend::Bw => {
                    let status_out = TokioCommand::new("bw")
                        .arg("status")
                        .stdin(Stdio::null())
                        .stderr(Stdio::null())
                        .output()
                        .await
                        .map_err(|err| format!("Failed running bw status: {err}"))?;
                    if !status_out.status.success() {
                        return Err("bw status failed. Check that Bitwarden CLI is configured and unlocked.".to_string());
                    }
                    let status_json: Value =
                        serde_json::from_slice(&status_out.stdout).unwrap_or(Value::Null);
                    if status_json.get("status").and_then(Value::as_str) != Some("unlocked") {
                        return Ok(vec![locked_vault_item(backend)]);
                    }

                    let mut cmd = TokioCommand::new("bw");
                    cmd.arg("list").arg("items");
                    if !filter.is_empty() {
                        cmd.arg("--search").arg(filter);
                    }
                    let output = cmd
                        .stdin(Stdio::null())
                        .stderr(Stdio::piped())
                        .output()
                        .await
                        .map_err(|err| format!("Failed running bw list: {err}"))?;
                    if !output.status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        return Err(format!("bw list failed: {}", stderr.trim()));
                    }
                    parse_bw_list_json(&String::from_utf8_lossy(&output.stdout))
                }
            };

            let needle = filter.to_lowercase();
            let mut scored: Vec<(i32, VaultEntry)> = entries
                .into_iter()
                .filter_map(|e| score_vault_entry(&e, &needle).map(|s| (s, e)))
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
            scored.truncate(16);

            if scored.is_empty() {
                return Ok(vec![LauncherItem {
                    id: "bitwarden:empty".to_string(),
                    category: LauncherCategory::Bitwarden,
                    title: format!("No Bitwarden logins matching \"{filter}\""),
                    subtitle: Some("Type `bw sync` to refresh vault or `bw lock` to lock".to_string()),
                    icon: None,
                    score: 900,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Plugin,
                        payload: "bitwarden:sync".to_string(),
                    },
                }]);
            }

            let items = scored
                .into_iter()
                .map(|(score, entry)| {
                    let user_label = if entry.username.is_empty() {
                        "No username".to_string()
                    } else {
                        entry.username.clone()
                    };
                    let totp_hint = if entry.has_totp { " · Alt+↵ 2FA" } else { "" };
                    LauncherItem {
                        id: format!("bitwarden:item:{}", entry.id),
                        category: LauncherCategory::Bitwarden,
                        title: entry.name,
                        subtitle: Some(format!("{user_label} · ↵ Password · Ctrl+↵ User{totp_hint}")),
                        icon: None,
                        score,
                        requires_confirm: None,
                        action: LauncherAction {
                            action_type: LauncherActionType::Plugin,
                            payload: format!("bitwarden:password:{}", entry.id),
                        },
                    }
                })
                .collect();

            Ok(items)
        })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if payload == "bitwarden:noop" {
                return Ok(PluginExecutionResult::keep_open_and_refresh(
                    "Searching Bitwarden vault…",
                ));
            }

            let Some(backend) = detect_backend().await else {
                return Err("Neither `rbw` nor `bw` CLI is installed.".to_string());
            };

            if payload == "bitwarden:sync" {
                let bin = match backend {
                    BitwardenBackend::Rbw => "rbw",
                    BitwardenBackend::Bw => "bw",
                };
                let status = TokioCommand::new(bin)
                    .arg("sync")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .output()
                    .await
                    .map_err(|err| format!("Failed to sync vault: {err}"))?;
                if !status.status.success() {
                    let detail = String::from_utf8_lossy(&status.stderr);
                    return Err(format!("Vault sync failed: {}", detail.trim()));
                }
                return Ok(PluginExecutionResult::keep_open_and_refresh("Bitwarden vault synced"));
            }

            if payload == "bitwarden:lock" {
                let bin = match backend {
                    BitwardenBackend::Rbw => "rbw",
                    BitwardenBackend::Bw => "bw",
                };
                let _ = TokioCommand::new(bin)
                    .arg("lock")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await;
                return Ok(PluginExecutionResult::done("Bitwarden vault locked"));
            }

            if payload == "bitwarden:unlock" {
                if backend != BitwardenBackend::Rbw {
                    return Err("Run `bw unlock` in your terminal to unlock official bw CLI.".to_string());
                }
                let output = TokioCommand::new("rbw")
                    .arg("unlock")
                    .stdin(Stdio::null())
                    .stderr(Stdio::piped())
                    .output()
                    .await
                    .map_err(|err| format!("Failed to unlock rbw: {err}"))?;
                if !output.status.success() {
                    let detail = String::from_utf8_lossy(&output.stderr);
                    return Err(format!("Vault unlock cancelled/failed: {}", detail.trim()));
                }
                return Ok(PluginExecutionResult::keep_open_and_refresh("Bitwarden vault unlocked"));
            }

            if let Some(id) = payload.strip_prefix("bitwarden:password:") {
                let valid = validate_entry_id(id)?;
                let output = match backend {
                    BitwardenBackend::Rbw => {
                        TokioCommand::new("rbw")
                            .arg("get")
                            .arg(valid)
                            .stdin(Stdio::null())
                            .stderr(Stdio::piped())
                            .output()
                            .await
                    }
                    BitwardenBackend::Bw => {
                        TokioCommand::new("bw")
                            .arg("get")
                            .arg("password")
                            .arg(valid)
                            .stdin(Stdio::null())
                            .stderr(Stdio::piped())
                            .output()
                            .await
                    }
                }
                .map_err(|err| format!("Failed retrieving password: {err}"))?;

                if !output.status.success() {
                    let detail = String::from_utf8_lossy(&output.stderr);
                    return Err(format!("Could not retrieve password: {}", detail.trim()));
                }
                let secret = String::from_utf8_lossy(&output.stdout)
                    .trim_end_matches(&['\r', '\n'][..])
                    .to_string();
                if secret.is_empty() {
                    return Err("Entry has no password stored.".to_string());
                }
                copy_secret_with_autoclear(&self.clipboard, &secret).await?;
                return Ok(PluginExecutionResult::done(
                    "Password copied securely (clears in 30s)",
                ));
            }

            if let Some(id) = payload.strip_prefix("bitwarden:username:") {
                let valid = validate_entry_id(id)?;
                let username = match backend {
                    BitwardenBackend::Rbw => {
                        let out = TokioCommand::new("rbw")
                            .arg("list")
                            .arg("--fields")
                            .arg("id,name,user,folder")
                            .stdin(Stdio::null())
                            .stderr(Stdio::null())
                            .output()
                            .await
                            .map_err(|err| format!("Failed reading rbw list: {err}"))?;
                        parse_rbw_list(&String::from_utf8_lossy(&out.stdout))
                            .into_iter()
                            .find(|e| e.id == valid)
                            .map(|e| e.username)
                            .unwrap_or_default()
                    }
                    BitwardenBackend::Bw => {
                        let out = TokioCommand::new("bw")
                            .arg("get")
                            .arg("username")
                            .arg(valid)
                            .stdin(Stdio::null())
                            .stderr(Stdio::null())
                            .output()
                            .await
                            .map_err(|err| format!("Failed reading username: {err}"))?;
                        String::from_utf8_lossy(&out.stdout).trim().to_string()
                    }
                };
                if username.is_empty() {
                    return Err("Entry has no username stored.".to_string());
                }
                copy_plain_text(&username).await?;
                return Ok(PluginExecutionResult::done(format!("Copied username: {username}")));
            }

            if let Some(id) = payload.strip_prefix("bitwarden:totp:") {
                let valid = validate_entry_id(id)?;
                let output = match backend {
                    BitwardenBackend::Rbw => {
                        TokioCommand::new("rbw")
                            .arg("code")
                            .arg(valid)
                            .stdin(Stdio::null())
                            .stderr(Stdio::piped())
                            .output()
                            .await
                    }
                    BitwardenBackend::Bw => {
                        TokioCommand::new("bw")
                            .arg("get")
                            .arg("totp")
                            .arg(valid)
                            .stdin(Stdio::null())
                            .stderr(Stdio::piped())
                            .output()
                            .await
                    }
                }
                .map_err(|err| format!("Failed generating TOTP: {err}"))?;

                if !output.status.success() {
                    let detail = String::from_utf8_lossy(&output.stderr);
                    return Err(format!("No 2FA TOTP available: {}", detail.trim()));
                }
                let code = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if code.is_empty() {
                    return Err("No 2FA TOTP code configured for this entry.".to_string());
                }
                copy_secret_with_autoclear(&self.clipboard, &code).await?;
                return Ok(PluginExecutionResult::done(
                    "2FA TOTP copied securely (clears in 30s)",
                ));
            }

            Err(format!("Unknown Bitwarden action: {payload}"))
        })
    }

    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            let lower = command.trim().to_ascii_lowercase();
            match lower.as_str() {
                "lock" => self.execute("bitwarden:lock").await,
                "sync" => self.execute("bitwarden:sync").await,
                "unlock" => self.execute("bitwarden:unlock").await,
                _ => Ok(PluginExecutionResult::done(
                    "Use `bw <site>` in Communicore to securely copy credentials.",
                )),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rbw_and_bw_outputs_without_exposing_passwords() {
        let rbw_raw = "uuid-1\tGitHub\tbrison@example.com\tDev\nuuid-2\tAWS\tadmin\tWork\n";
        let rbw_entries = parse_rbw_list(rbw_raw);
        assert_eq!(rbw_entries.len(), 2);
        assert_eq!(rbw_entries[0].name, "GitHub");
        assert_eq!(rbw_entries[0].username, "brison@example.com");

        let bw_raw = r#"[{"id":"id-9","name":"Stripe","login":{"username":"ops@co.io","password":"SHOULD_NOT_BE_STORED","totp":"JBSWY3DPEHPK3PXP"}}]"#;
        let bw_entries = parse_bw_list_json(bw_raw);
        assert_eq!(bw_entries.len(), 1);
        assert_eq!(bw_entries[0].name, "Stripe");
        assert!(bw_entries[0].has_totp);
    }

    #[test]
    fn validates_entry_ids_against_flag_injection() {
        assert!(validate_entry_id("550e8400-e29b-41d4-a716-446655440000").is_ok());
        assert!(validate_entry_id("--help").is_err());
        assert!(validate_entry_id("id with space").is_err());
    }
}
