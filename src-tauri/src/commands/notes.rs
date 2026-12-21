use crate::config::AppConfig;
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use chrono::Local;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

/// Resolves a user-configured notes path (supporting `~/` expansion).
pub fn resolve_notes_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("Notes path is empty or invalid.".to_string());
    }

    if let Some(rest) = trimmed.strip_prefix("~/") {
        let home = env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| "HOME environment variable is not set.".to_string())?;
        return Ok(home.join(rest));
    }

    if trimmed == "~" {
        let home = env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| "HOME environment variable is not set.".to_string())?;
        return Ok(home.join("Notes").join("inbox.md"));
    }

    let path = PathBuf::from(trimmed);
    if path.is_relative() {
        let home = env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| "HOME environment variable is not set.".to_string())?;
        return Ok(home.join(path));
    }
    Ok(path)
}

pub fn append_note(config: &AppConfig, text: &str) -> Result<String, String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Err("Note text cannot be empty.".to_string());
    }

    let path = resolve_notes_path(&config.notes_path)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Failed creating notes directory: {err}"))?;
        }
    }

    let line = if config.notes_timestamped {
        let stamp = Local::now().format("%Y-%m-%d %H:%M");
        format!("- [{stamp}] {clean}\n")
    } else {
        format!("- {clean}\n")
    };

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|err| format!("Failed opening notes file: {err}"))?;

    file.write_all(line.as_bytes())
        .map_err(|err| format!("Failed writing note: {err}"))?;

    Ok(format!("Saved note to {}", config.notes_path))
}

fn read_recent_notes(config: &AppConfig, limit: usize) -> Vec<String> {
    let Ok(path) = resolve_notes_path(&config.notes_path) else {
        return Vec::new();
    };
    let Ok(contents) = fs::read_to_string(path) else {
        return Vec::new();
    };
    contents
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .rev()
        .take(limit)
        .map(|l| l.trim_start_matches("- ").trim().to_string())
        .collect()
}

pub fn query_notes(config: &AppConfig, rest: &str) -> Vec<LauncherItem> {
    let trimmed = rest.trim();
    let mut items = Vec::new();

    if !trimmed.is_empty() {
        items.push(LauncherItem {
            id: "notes:add".to_string(),
            category: LauncherCategory::Note,
            title: format!("Save note: {trimmed}"),
            subtitle: Some(format!("Append to {} · ↵ Save", config.notes_path)),
            icon: None,
            score: 985,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: format!("notes:add:{trimmed}"),
            },
        });
    }

    if let Ok(resolved) = resolve_notes_path(&config.notes_path) {
        let path_str = resolved.to_string_lossy().to_string();
        items.push(LauncherItem {
            id: "notes:open".to_string(),
            category: LauncherCategory::Note,
            title: format!("Open {}", config.notes_path),
            subtitle: Some("Open notes file in default editor · Change path in Settings (Ctrl+,)".to_string()),
            icon: None,
            score: if trimmed.is_empty() { 960 } else { 840 },
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::OpenPath,
                payload: path_str,
            },
        });
    }

    if trimmed.is_empty() {
        for (idx, note) in read_recent_notes(config, 8).into_iter().enumerate() {
            items.push(LauncherItem {
                id: format!("notes:recent:{idx}"),
                category: LauncherCategory::Note,
                title: note.clone(),
                subtitle: Some(format!("Recent in {} · ↵ Copy", config.notes_path)),
                icon: None,
                score: 940 - idx as i32,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: note,
                },
            });
        }
    }

    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_and_reads_notes_in_temp_file() {
        let tmp_dir = std::env::temp_dir().join(format!("communicore_notes_{}", std::process::id()));
        let file = tmp_dir.join("inbox.md");
        let _ = fs::remove_dir_all(&tmp_dir);

        let cfg = AppConfig {
            notes_path: file.to_string_lossy().to_string(),
            notes_timestamped: false,
            ..Default::default()
        };

        append_note(&cfg, "Buy coffee beans").expect("append 1");
        append_note(&cfg, "Check flight gate").expect("append 2");

        let recent = read_recent_notes(&cfg, 5);
        assert_eq!(recent, vec!["Check flight gate", "Buy coffee beans"]);

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
