use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde_json::Value;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

const CACHE_TTL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct BookmarkEntry {
    pub title: String,
    pub url: String,
    pub browser: String,
    pub folder: String,
}

type CachedBookmarkList = Option<(Instant, Vec<BookmarkEntry>)>;

#[derive(Clone, Default)]
pub struct BookmarkCache {
    cached: Arc<RwLock<CachedBookmarkList>>,
    refreshing: Arc<AtomicBool>,
}

impl BookmarkCache {
    pub fn search(&self, query: &str) -> Vec<LauncherItem> {
        let (entries, is_cold_miss) = self.load_non_blocking();
        let needle = query.trim().to_ascii_lowercase();

        if is_cold_miss && entries.is_empty() {
            return vec![LauncherItem {
                id: "bookmarks:loading".to_string(),
                category: LauncherCategory::Bookmark,
                title: "Scanning local browser bookmarks…".to_string(),
                subtitle: Some(
                    "Checks Chrome, Chromium, Brave, Vivaldi, Edge, and Firefox profiles"
                        .to_string(),
                ),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "bookmarks:noop".to_string(),
                },
            }];
        }

        if entries.is_empty() {
            return vec![LauncherItem {
                id: "bookmarks:empty".to_string(),
                category: LauncherCategory::Bookmark,
                title: "No local browser bookmarks found".to_string(),
                subtitle: Some(
                    "Checks Chrome, Chromium, Brave, Vivaldi, Edge, and Firefox profiles"
                        .to_string(),
                ),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "bookmarks:noop".to_string(),
                },
            }];
        }

        let mut scored: Vec<(i32, &BookmarkEntry)> = entries
            .iter()
            .filter_map(|bm| {
                if needle.is_empty() {
                    return Some((850, bm));
                }
                let title_l = bm.title.to_ascii_lowercase();
                let url_l = bm.url.to_ascii_lowercase();
                let folder_l = bm.folder.to_ascii_lowercase();
                if title_l == needle {
                    Some((980, bm))
                } else if title_l.starts_with(&needle) {
                    Some((940, bm))
                } else if title_l.contains(&needle) {
                    Some((890, bm))
                } else if url_l.contains(&needle) {
                    Some((840, bm))
                } else if folder_l.contains(&needle) {
                    Some((800, bm))
                } else {
                    None
                }
            })
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
        scored.truncate(16);

        scored
            .into_iter()
            .enumerate()
            .map(|(idx, (score, bm))| {
                let host = bm
                    .url
                    .split("//")
                    .nth(1)
                    .and_then(|s| s.split('/').next())
                    .unwrap_or(&bm.url);
                let meta = if bm.folder.is_empty() {
                    format!("{} · {host} · ↵ Open", bm.browser)
                } else {
                    format!("{} · {} · {host} · ↵ Open", bm.browser, bm.folder)
                };
                LauncherItem {
                    id: format!("bm:{}", bm.url),
                    category: LauncherCategory::Bookmark,
                    title: bm.title.clone(),
                    subtitle: Some(meta),
                    icon: None,
                    score: score - idx as i32,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::OpenUrl,
                        payload: bm.url.clone(),
                    },
                }
            })
            .collect()
    }

    fn load_non_blocking(&self) -> (Vec<BookmarkEntry>, bool) {
        let (snapshot, stale) = match self.cached.read() {
            Ok(guard) => match guard.as_ref() {
                Some((at, list)) => (Some(list.clone()), at.elapsed() >= CACHE_TTL),
                None => (None, true),
            },
            Err(_) => (None, true),
        };

        if stale && self.refreshing.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            let cache = self.cached.clone();
            let flag = self.refreshing.clone();
            std::thread::spawn(move || {
                let fresh = scan_all_browser_bookmarks();
                if let Ok(mut guard) = cache.write() {
                    *guard = Some((Instant::now(), fresh));
                }
                flag.store(false, Ordering::SeqCst);
            });
        }

        match snapshot {
            Some(list) => (list, false),
            None => (Vec::new(), true),
        }
    }
}

fn scan_all_browser_bookmarks() -> Vec<BookmarkEntry> {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut seen_urls = HashSet::new();

    // 1. Chromium-family JSON Bookmarks files
    let chromium_roots = [
        ("Chrome", home.join(".config/google-chrome")),
        ("Chromium", home.join(".config/chromium")),
        ("Brave", home.join(".config/BraveSoftware/Brave-Browser")),
        ("Vivaldi", home.join(".config/vivaldi")),
        ("Edge", home.join(".config/microsoft-edge")),
    ];

    for (browser, root) in chromium_roots {
        let Ok(read_dir) = fs::read_dir(&root) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let bm_path = entry.path().join("Bookmarks");
            if !bm_path.is_file() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&bm_path) {
                if let Ok(json) = serde_json::from_str::<Value>(&raw) {
                    let parsed = parse_chromium_bookmarks_json(&json, browser);
                    for bm in parsed {
                        if seen_urls.insert(bm.url.clone()) {
                            out.push(bm);
                        }
                    }
                }
            }
        }
    }

    // 2. Firefox places.sqlite (read-only temp copy if sqlite3 CLI is present)
    let ff_roots = [
        home.join(".mozilla/firefox"),
        home.join("snap/firefox/common/.mozilla/firefox"),
    ];
    for root in ff_roots {
        let Ok(read_dir) = fs::read_dir(&root) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let db_path = entry.path().join("places.sqlite");
            if db_path.is_file() {
                for bm in read_firefox_sqlite_snapshot(&db_path) {
                    if seen_urls.insert(bm.url.clone()) {
                        out.push(bm);
                    }
                }
            }
        }
    }

    out
}

pub fn parse_chromium_bookmarks_json(json: &Value, browser: &str) -> Vec<BookmarkEntry> {
    let mut out = Vec::new();
    let Some(roots) = json.get("roots").and_then(Value::as_object) else {
        return out;
    };
    for (_key, root_node) in roots {
        walk_chromium_node(root_node, browser, "", &mut out);
    }
    out
}

fn walk_chromium_node(node: &Value, browser: &str, folder: &str, out: &mut Vec<BookmarkEntry>) {
    let kind = node.get("type").and_then(Value::as_str).unwrap_or("");
    let name = node
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();

    if kind == "url" {
        if let Some(url) = node.get("url").and_then(Value::as_str).map(str::trim) {
            if (url.starts_with("https://") || url.starts_with("http://")) && !name.is_empty() {
                out.push(BookmarkEntry {
                    title: name.to_string(),
                    url: url.to_string(),
                    browser: browser.to_string(),
                    folder: folder.to_string(),
                });
            }
        }
        return;
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        let next_folder = if name.is_empty() || name.eq_ignore_ascii_case("Bookmarks bar") {
            folder.to_string()
        } else {
            name.to_string()
        };
        for child in children {
            walk_chromium_node(child, browser, &next_folder, out);
        }
    }
}

fn read_firefox_sqlite_snapshot(db_path: &Path) -> Vec<BookmarkEntry> {
    let base_dir = env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let snap_dir = base_dir.join(format!(
        "communicore-ff-{}",
        uuid::Uuid::new_v4().simple()
    ));
    if fs::create_dir(&snap_dir).is_err() {
        return Vec::new();
    }
    let _ = fs::set_permissions(&snap_dir, fs::Permissions::from_mode(0o700));

    let tmp_db = snap_dir.join("places.sqlite");
    let copy_ok = fs::copy(db_path, &tmp_db).is_ok();
    if !copy_ok {
        let _ = fs::remove_dir_all(&snap_dir);
        return Vec::new();
    }
    let _ = fs::set_permissions(&tmp_db, fs::Permissions::from_mode(0o600));

    // Include WAL/SHM sidecars so uncheckpointed recent bookmarks are visible
    if let Some(name) = db_path.file_name().and_then(|n| n.to_str()) {
        for suffix in ["-wal", "-shm"] {
            let sidecar = db_path.with_file_name(format!("{name}{suffix}"));
            if sidecar.is_file() {
                let dst = snap_dir.join(format!("places.sqlite{suffix}"));
                if fs::copy(&sidecar, &dst).is_ok() {
                    let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o600));
                }
            }
        }
    }

    let output = Command::new("sqlite3")
        .arg("-readonly")
        .arg("-separator")
        .arg("\t")
        .arg(&tmp_db)
        .arg("SELECT b.title, p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND b.title IS NOT NULL AND p.url LIKE 'http%' LIMIT 400;")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();

    let _ = fs::remove_dir_all(&snap_dir);

    let Ok(out) = output else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }

    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let (title, url) = line.split_once('\t')?;
            let title = title.trim();
            let url = url.trim();
            if title.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
                return None;
            }
            Some(BookmarkEntry {
                title: title.to_string(),
                url: url.to_string(),
                browser: "Firefox".to_string(),
                folder: String::new(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_chromium_bookmark_tree_and_filters_unsafe_schemes() {
        let sample = json!({
            "roots": {
                "bookmark_bar": {
                    "type": "folder",
                    "name": "Bookmarks bar",
                    "children": [
                        {
                            "type": "url",
                            "name": "Tauri Docs",
                            "url": "https://v2.tauri.app/"
                        },
                        {
                            "type": "url",
                            "name": "Bookmarklet",
                            "url": "javascript:alert(1)"
                        },
                        {
                            "type": "folder",
                            "name": "Disney",
                            "children": [
                                {
                                    "type": "url",
                                    "name": "EPCOT Map",
                                    "url": "https://disneyworld.disney.go.com/destinations/epcot/"
                                }
                            ]
                        }
                    ]
                }
            }
        });

        let list = parse_chromium_bookmarks_json(&sample, "Chrome");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "Tauri Docs");
        assert_eq!(list[1].folder, "Disney");
    }
}
