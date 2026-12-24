use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use base64::Engine;
use chrono::{DateTime, Local};
use serde::Serialize;
use std::env;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;
use tokio::process::Command as TokioCommand;

const MAX_FILE_RESULTS: usize = 16;
const MAX_BROWSE_RESULTS: usize = 48;
const MAX_CONTENT_RESULTS: usize = 20;
const MAX_PREVIEW_IMAGE_BYTES: u64 = 512 * 1024;
const MAX_PREVIEW_TEXT_BYTES: usize = 16 * 1024;
const EXCLUDED_DIRS: &[&str] = &[".git", "node_modules", ".cache", "target"];

static FD_BINARY: OnceLock<Option<String>> = OnceLock::new();
static RG_BINARY: OnceLock<Option<String>> = OnceLock::new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreviewData {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub size_label: String,
    pub modified_label: String,
    pub permissions: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_data_uri: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_snippet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_count: Option<usize>,
}

pub fn detect_rg_binary() -> Option<&'static str> {
    RG_BINARY
        .get_or_init(|| {
            let exists = Command::new("rg")
                .arg("--version")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if exists {
                Some("rg".to_string())
            } else {
                None
            }
        })
        .as_deref()
}

fn detect_fd_binary() -> Option<&'static str> {
    FD_BINARY
        .get_or_init(|| {
            for candidate in ["fd", "fdfind"] {
                let exists = Command::new(candidate)
                    .arg("--version")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if exists {
                    return Some(candidate.to_string());
                }
            }
            None
        })
        .as_deref()
}

pub async fn search_files(query: &str) -> Result<Vec<LauncherItem>, String> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }

    let Some(fd_bin) = detect_fd_binary() else {
        return Err("Neither `fd` nor `fdfind` is installed.".to_string());
    };

    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set.".to_string())?;

    let mut cmd = TokioCommand::new(fd_bin);
    cmd.arg("--ignore-case")
        .arg("--color")
        .arg("never")
        .arg("--fixed-strings")
        .arg("--max-depth")
        .arg("6")
        .arg("--max-results")
        .arg(MAX_FILE_RESULTS.to_string());

    for excluded in EXCLUDED_DIRS {
        cmd.arg("--exclude").arg(excluded);
    }

    cmd.arg("--").arg(trimmed).arg(&home);
    cmd.stdin(Stdio::null()).stderr(Stdio::null());

    let output = cmd
        .output()
        .await
        .map_err(|err| format!("Failed to run {fd_bin}: {err}"))?;

    // fd exits 0 on matches or 0/1 when no matches are found
    let stdout = String::from_utf8_lossy(&output.stdout);
    let needle = trimmed.to_lowercase();

    let mut items: Vec<LauncherItem> = stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let path = Path::new(line);
            let title = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| line.to_string());

            let subtitle = abbreviate_home(path, &home);
            let score = score_file(&title, &subtitle, &needle);

            LauncherItem {
                id: format!("file:{line}"),
                category: LauncherCategory::File,
                title,
                subtitle: Some(subtitle),
                icon: None,
                score,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::OpenPath,
                    payload: line.to_string(),
                },
            }
        })
        .collect();

    items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    Ok(items)
}

fn abbreviate_home(path: &Path, home: &Path) -> String {
    if let Ok(rel) = path.strip_prefix(home) {
        format!("~/{}", rel.display())
    } else {
        path.display().to_string()
    }
}

fn score_file(title: &str, subtitle: &str, needle: &str) -> i32 {
    let lower_title = title.to_lowercase();
    let base = if lower_title == needle {
        760
    } else if lower_title.starts_with(needle) {
        700
    } else if lower_title.contains(needle) {
        620
    } else {
        480
    };

    // Slightly favor shallower paths
    let depth = subtitle.matches('/').count() as i32;
    (base - depth * 12).max(200)
}

pub fn open_path(path_str: &str) -> Result<(), String> {
    let path = Path::new(path_str);
    if !path.exists() {
        return Err(format!("Path does not exist: {path_str}"));
    }

    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    Command::new("xdg-open")
        .arg(&target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to open path: {err}"))
}

pub fn reveal_path(path_str: &str) -> Result<(), String> {
    let path = Path::new(path_str);
    if !path.exists() {
        return Err(format!("Path does not exist: {path_str}"));
    }

    // Try common Linux file managers with item selection first.
    let managers: &[(&str, &[&str])] = &[
        ("nautilus", &["--select"]),
        ("dolphin", &["--select"]),
        ("nemo", &[]),
        ("thunar", &[]),
    ];

    let mut last_err = String::new();
    for (bin, flags) in managers {
        match Command::new(bin)
            .args(*flags)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => return Ok(()),
            Err(err) => last_err = err.to_string(),
        }
    }

    // Graceful distro fallback: open parent directory with xdg-open.
    let target_dir = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    Command::new("xdg-open")
        .arg(target_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to reveal path ({last_err}; xdg-open: {err})"))
}

pub fn terminal_candidates(preferred: crate::config::PreferredTerminal) -> Vec<&'static str> {
    use crate::config::PreferredTerminal as T;
    let defaults = [
        "ghostty",
        "/snap/bin/ghostty",
        "kgx",
        "gnome-terminal",
        "kitty",
        "alacritty",
        "wezterm",
        "x-terminal-emulator",
    ];
    let first: &[&'static str] = match preferred {
        T::Auto => &[],
        T::Ghostty => &["ghostty", "/snap/bin/ghostty"],
        T::GnomeTerminal => &["gnome-terminal"],
        T::Kgx => &["kgx"],
        T::Kitty => &["kitty"],
        T::Alacritty => &["alacritty"],
        T::Wezterm => &["wezterm"],
        T::XTerminalEmulator => &["x-terminal-emulator"],
    };
    let mut out = Vec::with_capacity(defaults.len() + 2);
    for &b in first {
        out.push(b);
    }
    for &b in &defaults {
        if !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

pub fn open_in_terminal(
    path_str: &str,
    preferred: crate::config::PreferredTerminal,
) -> Result<String, String> {
    let path = Path::new(path_str);
    if !path.exists() {
        return Err(format!("Path does not exist: {path_str}"));
    }

    let target_dir = if path.is_dir() {
        path
    } else {
        path.parent()
            .filter(|p| p.exists())
            .ok_or_else(|| format!("Could not resolve parent directory for: {path_str}"))?
    };

    let dir_str = target_dir.to_string_lossy();
    let display_name = target_dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| dir_str.to_string());

    let mut last_err = String::new();
    for bin in terminal_candidates(preferred) {
        let mut cmd = Command::new(bin);
        match bin {
            "ghostty" | "/snap/bin/ghostty" | "gnome-terminal" | "kgx" | "alacritty" => {
                cmd.arg(format!("--working-directory={dir_str}"));
            }
            "kitty" => {
                cmd.arg("--directory").arg(target_dir);
            }
            "wezterm" => {
                cmd.arg("start").arg("--cwd").arg(target_dir);
            }
            _ => {}
        }
        match cmd
            .current_dir(target_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => {
                let label = Path::new(bin)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(bin);
                return Ok(format!("Opened {display_name} in {label}"));
            }
            Err(err) => last_err = err.to_string(),
        }
    }

    Err(format!("Failed to launch terminal: {last_err}"))
}

pub fn validate_external_url(url: &str) -> Result<&str, String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Only http:// and https:// URLs are allowed.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("URL contains disallowed whitespace or control characters.".to_string());
    }
    Ok(trimmed)
}

pub fn open_url(url: &str) -> Result<(), String> {
    let validated = validate_external_url(url)?;
    Command::new("xdg-open")
        .arg(validated)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to open URL: {err}"))
}

fn expand_tilde_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("Path cannot be empty.".to_string());
    }
    let home = env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set.".to_string())?;
    if trimmed == "~" {
        return Ok(home);
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return Ok(home.join(rest));
    }
    Ok(PathBuf::from(trimmed))
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Interactive filesystem browser for queries starting with `/` or `~/` (or bare `~`).
pub fn browse_directory(raw_query: &str) -> Option<Vec<LauncherItem>> {
    let trimmed = raw_query.trim();
    if !(trimmed == "~" || trimmed.starts_with("~/") || trimmed.starts_with('/')) {
        return None;
    }

    let home = env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)?;

    let expanded_str = if trimmed == "~" {
        format!("{}/", home.display())
    } else if let Some(rest) = trimmed.strip_prefix("~/") {
        format!("{}/{rest}", home.display())
    } else {
        trimmed.to_string()
    };

    let (dir_path, filter_needle) = if expanded_str.ends_with('/') {
        (PathBuf::from(&expanded_str), String::new())
    } else {
        let p = Path::new(&expanded_str);
        if p.is_dir() {
            (p.to_path_buf(), String::new())
        } else {
            let parent = p.parent().unwrap_or_else(|| Path::new("/")).to_path_buf();
            let file_part = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            (parent, file_part)
        }
    };

    let read_dir = match fs::read_dir(&dir_path) {
        Ok(rd) => rd,
        Err(_) => {
            return Some(vec![LauncherItem {
                id: format!("file:missing:{}", dir_path.display()),
                category: LauncherCategory::File,
                title: format!("Directory not found: {}", abbreviate_home(&dir_path, &home)),
                subtitle: Some("Check path or press Backspace to go up".to_string()),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "files:noop".to_string(),
                },
            }]);
        }
    };

    let needle_lower = filter_needle.to_ascii_lowercase();
    let show_hidden = needle_lower.starts_with('.');

    let mut entries: Vec<(bool, i32, LauncherItem)> = Vec::new();
    for entry in read_dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let name_lower = name.to_ascii_lowercase();
        let match_score = if needle_lower.is_empty() {
            850
        } else if name_lower == needle_lower {
            980
        } else if name_lower.starts_with(&needle_lower) {
            930
        } else if name_lower.contains(&needle_lower) {
            870
        } else {
            continue;
        };

        let path = entry.path();
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size_str = if is_dir {
            "Folder".to_string()
        } else {
            meta.as_ref()
                .map(|m| format_bytes(m.len()))
                .unwrap_or_else(|| "File".to_string())
        };
        let mod_str = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .map(|t| {
                let dt: DateTime<Local> = t.into();
                dt.format("%b %-d, %Y").to_string()
            })
            .unwrap_or_default();

        let path_str = path.to_string_lossy().to_string();
        let display_title = if is_dir {
            format!("{name}/")
        } else {
            name
        };
        let subtitle = if is_dir {
            format!(
                "{} · {size_str}{} · Tab Browse · Ctrl+K Actions",
                abbreviate_home(&path, &home),
                if mod_str.is_empty() {
                    String::new()
                } else {
                    format!(" · {mod_str}")
                }
            )
        } else {
            format!(
                "{} · {size_str}{} · Ctrl+K Actions · Alt+P Preview",
                abbreviate_home(&path, &home),
                if mod_str.is_empty() {
                    String::new()
                } else {
                    format!(" · {mod_str}")
                }
            )
        };

        entries.push((
            is_dir,
            match_score,
            LauncherItem {
                id: format!("file:{path_str}"),
                category: LauncherCategory::File,
                title: display_title,
                subtitle: Some(subtitle),
                icon: if is_dir { Some("dir".to_string()) } else { None },
                score: match_score + if is_dir { 10 } else { 0 },
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::OpenPath,
                    payload: path_str,
                },
            },
        ));
    }

    entries.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.0.cmp(&a.0))
            .then_with(|| a.2.title.to_lowercase().cmp(&b.2.title.to_lowercase()))
    });
    entries.truncate(MAX_BROWSE_RESULTS);

    let items: Vec<LauncherItem> = entries.into_iter().map(|(_, _, item)| item).collect();
    if items.is_empty() {
        return Some(vec![LauncherItem {
            id: format!("file:empty:{}", dir_path.display()),
            category: LauncherCategory::File,
            title: if needle_lower.is_empty() {
                format!("Empty directory: {}", abbreviate_home(&dir_path, &home))
            } else {
                format!("No matches for \"{filter_needle}\" in {}", abbreviate_home(&dir_path, &home))
            },
            subtitle: Some("Press Backspace to adjust filter or parent path".to_string()),
            icon: None,
            score: 880,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: "files:noop".to_string(),
            },
        }]);
    }
    Some(items)
}

/// Full-text content search (`in <text>`) using `rg` when installed, falling back to `grep -rniIF`.
pub async fn search_file_contents(query: &str) -> Result<Vec<LauncherItem>, String> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(vec![LauncherItem {
            id: "files:in:hint".to_string(),
            category: LauncherCategory::File,
            title: "Search Inside Files".to_string(),
            subtitle: Some("Type at least 2 characters after `in ` (uses ripgrep or grep)".to_string()),
            icon: None,
            score: 900,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: "files:noop".to_string(),
            },
        }]);
    }

    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set.".to_string())?;

    let mut cmd = if let Some(rg_bin) = detect_rg_binary() {
        let mut c = TokioCommand::new(rg_bin);
        c.arg("--no-heading")
            .arg("--line-number")
            .arg("--ignore-case")
            .arg("--fixed-strings")
            .arg("--max-count")
            .arg("1")
            .arg("--max-filesize")
            .arg("1M")
            .arg("--color")
            .arg("never");
        for excl in EXCLUDED_DIRS {
            c.arg("--glob").arg(format!("!{excl}"));
        }
        c.arg("--").arg(trimmed).arg(&home);
        c
    } else {
        let mut c = TokioCommand::new("grep");
        c.arg("-rniIF")
            .arg("--binary-files=without-match")
            .arg("-m")
            .arg("1");
        for excl in EXCLUDED_DIRS {
            c.arg(format!("--exclude-dir={excl}"));
        }
        c.arg("--").arg(trimmed).arg(&home);
        c
    };

    cmd.stdin(Stdio::null()).stderr(Stdio::null());

    let output = tokio::time::timeout(Duration::from_secs(4), cmd.output())
        .await
        .map_err(|_| "Content search timed out (install `ripgrep` for faster full-text search).".to_string())?
        .map_err(|err| format!("Failed running content search: {err}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut items = Vec::new();
    for line in stdout.lines().take(MAX_CONTENT_RESULTS) {
        let mut parts = line.splitn(3, ':');
        let Some(path_str) = parts.next() else {
            continue;
        };
        let Some(line_no) = parts.next() else {
            continue;
        };
        let snippet = parts.next().unwrap_or("").trim();
        let path = Path::new(path_str);
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path_str.to_string());
        let compact_snippet: String = snippet.chars().take(72).collect();
        let rel = abbreviate_home(path, &home);
        items.push(LauncherItem {
            id: format!("file:in:{path_str}:{line_no}"),
            category: LauncherCategory::File,
            title: format!("{file_name}:{line_no}"),
            subtitle: Some(format!("{rel} · {compact_snippet}")),
            icon: None,
            score: 940 - items.len() as i32,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::OpenPath,
                payload: path_str.to_string(),
            },
        });
    }

    if items.is_empty() {
        items.push(LauncherItem {
            id: "files:in:empty".to_string(),
            category: LauncherCategory::File,
            title: format!("No files containing \"{trimmed}\""),
            subtitle: Some(
                if detect_rg_binary().is_some() {
                    "Searched ~/ via ripgrep"
                } else {
                    "Searched ~/ via grep (tip: `sudo apt install ripgrep` for faster search)"
                }
                .to_string(),
            ),
            icon: None,
            score: 880,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: "files:noop".to_string(),
            },
        });
    }

    Ok(items)
}

pub fn trash_path(path_str: &str, confirmed: bool) -> Result<String, String> {
    if !confirmed {
        return Err("Confirmation required before moving files to Trash.".to_string());
    }
    let path = Path::new(path_str);
    if path.symlink_metadata().is_err() {
        return Err(format!("Path does not exist: {path_str}"));
    }
    let abs = if path.exists() {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let output = Command::new("gio")
        .arg("trash")
        .arg(&abs)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| format!("Failed running gio trash: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("gio trash failed: {}", stderr.trim()));
    }
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path_str.to_string());
    Ok(format!("Moved {name} to Trash"))
}

pub fn rename_path(path_str: &str, new_name: &str) -> Result<String, String> {
    let clean_name = new_name.trim();
    if clean_name.is_empty()
        || clean_name == "."
        || clean_name == ".."
        || clean_name.contains('/')
        || clean_name.contains('\\')
        || clean_name.contains('\0')
    {
        return Err("Invalid filename (must not contain slashes or be empty).".to_string());
    }
    let src = Path::new(path_str);
    if !src.exists() {
        return Err(format!("Path does not exist: {path_str}"));
    }
    let parent = src
        .parent()
        .ok_or_else(|| "Cannot determine parent directory.".to_string())?;
    let dst = parent.join(clean_name);
    if dst.exists() {
        return Err(format!("Destination already exists: {clean_name}"));
    }
    fs::rename(src, &dst).map_err(|err| format!("Rename failed: {err}"))?;
    Ok(format!("Renamed to {clean_name}"))
}

pub fn move_path(path_str: &str, dest_dir_raw: &str) -> Result<String, String> {
    let src = Path::new(path_str);
    if !src.exists() {
        return Err(format!("Path does not exist: {path_str}"));
    }
    let dest_dir = expand_tilde_path(dest_dir_raw)?;
    if !dest_dir.is_dir() {
        return Err(format!("Destination directory does not exist: {}", dest_dir.display()));
    }
    let file_name = src
        .file_name()
        .ok_or_else(|| "Cannot determine file name.".to_string())?;
    let dst = dest_dir.join(file_name);
    if dst.exists() {
        return Err(format!("File already exists at destination: {}", dst.display()));
    }
    if let Err(err) = fs::rename(src, &dst) {
        // Cross-device fallback for regular files
        if src.is_file() {
            fs::copy(src, &dst).map_err(|e| format!("Move failed: {e}"))?;
            fs::remove_file(src).map_err(|e| format!("Copied but failed removing source: {e}"))?;
        } else {
            return Err(format!("Move failed: {err}"));
        }
    }
    Ok(format!("Moved {} to {}", file_name.to_string_lossy(), dest_dir.display()))
}

pub fn copy_path(path_str: &str, dest_dir_raw: &str) -> Result<String, String> {
    let src = Path::new(path_str);
    if !src.is_file() {
        return Err("Copy To currently supports individual files (not directories).".to_string());
    }
    let dest_dir = expand_tilde_path(dest_dir_raw)?;
    if !dest_dir.is_dir() {
        return Err(format!("Destination directory does not exist: {}", dest_dir.display()));
    }
    let file_name = src
        .file_name()
        .ok_or_else(|| "Cannot determine file name.".to_string())?;
    let dst = dest_dir.join(file_name);
    if dst.exists() {
        return Err(format!("File already exists at destination: {}", dst.display()));
    }
    fs::copy(src, &dst).map_err(|err| format!("Copy failed: {err}"))?;
    Ok(format!("Copied {} to {}", file_name.to_string_lossy(), dest_dir.display()))
}

pub fn preview_file(path_str: &str) -> Result<FilePreviewData, String> {
    let path = Path::new(path_str);
    let meta = fs::metadata(path).map_err(|err| format!("Cannot inspect file: {err}"))?;
    let is_dir = meta.is_dir();
    let size_bytes = meta.len();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path_str.to_string());
    let modified_label = meta
        .modified()
        .ok()
        .map(|t| {
            let dt: DateTime<Local> = t.into();
            dt.format("%Y-%m-%d %I:%M %p").to_string()
        })
        .unwrap_or_else(|| "Unknown".to_string());
    let mode = meta.permissions().mode() & 0o777;
    let permissions = format!("{mode:03o}");

    if is_dir {
        let count = fs::read_dir(path).map(|rd| rd.count()).unwrap_or(0);
        return Ok(FilePreviewData {
            path: path_str.to_string(),
            name,
            is_dir: true,
            size_bytes,
            size_label: format!("{count} items"),
            modified_label,
            permissions,
            kind: "dir".to_string(),
            image_data_uri: None,
            text_snippet: None,
            truncated: None,
            entry_count: Some(count),
        });
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let img_mime = match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    };

    if let Some(mime) = img_mime {
        if size_bytes > 0 && size_bytes <= MAX_PREVIEW_IMAGE_BYTES {
            if let Ok(bytes) = fs::read(path) {
                let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                return Ok(FilePreviewData {
                    path: path_str.to_string(),
                    name,
                    is_dir: false,
                    size_bytes,
                    size_label: format_bytes(size_bytes),
                    modified_label,
                    permissions,
                    kind: "image".to_string(),
                    image_data_uri: Some(format!("data:{mime};base64,{b64}")),
                    text_snippet: None,
                    truncated: None,
                    entry_count: None,
                });
            }
        }
    }

    // Read bounded prefix for UTF-8 text preview
    if let Ok(mut file) = fs::File::open(path) {
        let mut buf = vec![0u8; MAX_PREVIEW_TEXT_BYTES];
        if let Ok(n) = file.read(&mut buf) {
            buf.truncate(n);
            if !buf.contains(&0) {
                if let Ok(text) = String::from_utf8(buf) {
                    let all_lines: Vec<&str> = text.lines().collect();
                    let truncated = size_bytes as usize > n || all_lines.len() > 40;
                    let snippet = all_lines.into_iter().take(40).collect::<Vec<_>>().join("\n");
                    return Ok(FilePreviewData {
                        path: path_str.to_string(),
                        name,
                        is_dir: false,
                        size_bytes,
                        size_label: format_bytes(size_bytes),
                        modified_label,
                        permissions,
                        kind: "text".to_string(),
                        image_data_uri: None,
                        text_snippet: Some(snippet),
                        truncated: Some(truncated),
                        entry_count: None,
                    });
                }
            }
        }
    }

    Ok(FilePreviewData {
        path: path_str.to_string(),
        name,
        is_dir: false,
        size_bytes,
        size_label: format_bytes(size_bytes),
        modified_label,
        permissions,
        kind: "binary".to_string(),
        image_data_uri: None,
        text_snippet: None,
        truncated: None,
        entry_count: None,
    })
}

/// Tokenizes a user-typed terminal command without invoking `sh -c` and launches it
/// in the user's preferred (or auto-detected) terminal emulator.
pub fn run_in_terminal_command(
    raw_cmd: &str,
    preferred: crate::config::PreferredTerminal,
) -> Result<String, String> {
    let tokens = split_command_tokens(raw_cmd);
    let (program, args) = tokens
        .split_first()
        .ok_or_else(|| "Enter a command to run in terminal.".to_string())?;

    let mut last_err = String::new();
    for bin in terminal_candidates(preferred) {
        let mut cmd = Command::new(bin);
        match bin {
            "gnome-terminal" | "wezterm" => {
                if bin == "wezterm" {
                    cmd.arg("start");
                }
                cmd.arg("--").arg(program).args(args);
            }
            "kitty" => {
                cmd.arg(program).args(args);
            }
            _ => {
                cmd.arg("-e").arg(program).args(args);
            }
        }
        match cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => {
                let label = Path::new(bin)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(bin);
                return Ok(format!("Launched `{program}` in {label}"));
            }
            Err(err) => last_err = err.to_string(),
        }
    }
    Err(format!("Failed to launch terminal command: {last_err}"))
}

fn split_command_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in input.trim().chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                cur.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            c if c.is_whitespace() => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_http_and_rejects_unsafe_schemes() {
        assert!(validate_external_url("https://example.com/docs").is_ok());
        assert!(validate_external_url("http://localhost:3000").is_ok());
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("https://example.com/a b").is_err());
    }

    #[test]
    fn orders_preferred_terminal_first_with_fallbacks() {
        let kitty = terminal_candidates(crate::config::PreferredTerminal::Kitty);
        assert_eq!(kitty.first().copied(), Some("kitty"));
        assert!(kitty.contains(&"ghostty"));
        assert!(kitty.contains(&"x-terminal-emulator"));

        let auto = terminal_candidates(crate::config::PreferredTerminal::Auto);
        assert_eq!(auto.first().copied(), Some("ghostty"));
    }
}
