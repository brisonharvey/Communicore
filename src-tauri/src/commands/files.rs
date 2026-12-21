use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use tokio::process::Command as TokioCommand;

const MAX_FILE_RESULTS: usize = 16;
const EXCLUDED_DIRS: &[&str] = &[".git", "node_modules", ".cache"];

static FD_BINARY: OnceLock<Option<String>> = OnceLock::new();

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

    Command::new("nautilus")
        .arg("--select")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to reveal in Nautilus: {err}"))
}

pub fn open_in_ghostty(path_str: &str) -> Result<String, String> {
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
    let working_dir_arg = format!("--working-directory={dir_str}");

    let mut last_err = String::new();
    for bin in ["ghostty", "/snap/bin/ghostty"] {
        match Command::new(bin)
            .arg(&working_dir_arg)
            .current_dir(target_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => {
                let display_name = target_dir
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| dir_str.to_string());
                return Ok(format!("Opened {display_name} in Ghostty"));
            }
            Err(err) => {
                last_err = err.to_string();
            }
        }
    }

    Err(format!("Failed to launch Ghostty: {last_err}"))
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
}
