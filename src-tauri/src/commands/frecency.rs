use crate::types::{LauncherAction, LauncherCategory, LauncherItem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_FRECENCY_ENTRIES: usize = 200;
const MAX_QUERY_BUCKETS: usize = 150;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrecencyEntry {
    pub id: String,
    pub category: LauncherCategory,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub action: LauncherAction,
    pub count: u32,
    pub last_used: u64,
}

#[derive(Clone, Default)]
pub struct FrecencyStore {
    entries: Arc<RwLock<HashMap<String, FrecencyEntry>>>,
    query_counts: Arc<RwLock<HashMap<String, HashMap<String, u32>>>>,
}

impl FrecencyStore {
    pub fn load() -> Self {
        let map = frecency_file_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Vec<FrecencyEntry>>(&raw).ok())
            .map(|list| list.into_iter().map(|e| (e.id.clone(), e)).collect())
            .unwrap_or_default();

        let query_map = frecency_queries_file_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<HashMap<String, HashMap<String, u32>>>(&raw).ok())
            .unwrap_or_default();

        Self {
            entries: Arc::new(RwLock::new(map)),
            query_counts: Arc::new(RwLock::new(query_map)),
        }
    }

    /// Records a launch for frecency ranking. Skips sensitive/ephemeral categories so
    /// passwords, clipboard contents, or transient math never persist to disk.
    pub fn record(&self, item: &LauncherItem) {
        if !is_trackable(item) {
            return;
        }
        let now = now_unix();
        let snapshot = {
            let Ok(mut guard) = self.entries.write() else {
                return;
            };
            let entry = guard
                .entry(item.id.clone())
                .or_insert_with(|| FrecencyEntry {
                    id: item.id.clone(),
                    category: item.category,
                    title: item.title.clone(),
                    subtitle: item.subtitle.clone(),
                    action: item.action.clone(),
                    count: 0,
                    last_used: now,
                });
            entry.count = entry.count.saturating_add(1);
            entry.last_used = now;
            entry.title = item.title.clone();
            entry.subtitle = item.subtitle.clone();
            entry.action = item.action.clone();

            let mut list: Vec<FrecencyEntry> = guard.values().cloned().collect();
            if list.len() > MAX_FRECENCY_ENTRIES {
                list.sort_by_key(|a| std::cmp::Reverse(frecency_weight(a, now)));
                list.truncate(MAX_FRECENCY_ENTRIES);
                *guard = list.iter().cloned().map(|e| (e.id.clone(), e)).collect();
            }
            list
        };
        save_frecency(&snapshot);
    }

    /// Records a per-query selection count so choosing an item 2+ times for the same
    /// short query promotes it to position #1 on subsequent identical queries.
    pub fn record_for_query(&self, raw_query: &str, item: &LauncherItem) {
        self.record(item);
        if !is_trackable(item) {
            return;
        }
        let q = raw_query.trim().to_lowercase();
        if q.is_empty() || q.len() > 24 {
            return;
        }
        let snapshot = {
            let Ok(mut guard) = self.query_counts.write() else {
                return;
            };
            let bucket = guard.entry(q).or_default();
            let count = bucket.entry(item.id.clone()).or_insert(0);
            *count = count.saturating_add(1);
            if guard.len() > MAX_QUERY_BUCKETS {
                if let Some(evict_key) = guard.keys().next().cloned() {
                    guard.remove(&evict_key);
                }
            }
            guard.clone()
        };
        save_frecency_queries(&snapshot);
    }

    /// Returns a bounded score bonus (`0..=240`) for an item ID based on frequency & recency.
    pub fn boost_for(&self, id: &str) -> i32 {
        let now = now_unix();
        let Ok(guard) = self.entries.read() else {
            return 0;
        };
        guard
            .get(id)
            .map(|e| (frecency_weight(e, now) / 4).min(240) as i32)
            .unwrap_or(0)
    }

    /// Returns an extra per-query affinity bonus (`0..=460`) when the user previously
    /// selected `id` for the exact same short query.
    pub fn query_boost_for(&self, raw_query: &str, id: &str) -> i32 {
        let q = raw_query.trim().to_lowercase();
        if q.is_empty() || q.len() > 24 {
            return 0;
        }
        let Ok(guard) = self.query_counts.read() else {
            return 0;
        };
        let count = guard
            .get(&q)
            .and_then(|bucket| bucket.get(id))
            .copied()
            .unwrap_or(0);
        match count {
            0 => 0,
            1 => 180,
            2 => 380,
            n => (380 + i32::try_from(n.saturating_sub(2)).unwrap_or(0) * 20).min(460),
        }
    }

    /// Returns top frequent items suitable for the Zero-Query Home Strip (apps, bookmarks, safe system commands).
    pub fn top_home_items(&self, limit: usize) -> Vec<LauncherItem> {
        let now = now_unix();
        let Ok(guard) = self.entries.read() else {
            return Vec::new();
        };
        let mut candidates: Vec<&FrecencyEntry> = guard
            .values()
            .filter(|e| {
                matches!(
                    e.category,
                    LauncherCategory::App | LauncherCategory::Bookmark | LauncherCategory::System
                )
            })
            .collect();
        candidates.sort_by_key(|a| std::cmp::Reverse(frecency_weight(a, now)));
        candidates
            .into_iter()
            .take(limit)
            .enumerate()
            .map(|(idx, e)| LauncherItem {
                id: e.id.clone(),
                category: e.category,
                title: e.title.clone(),
                subtitle: e.subtitle.clone(),
                icon: None,
                score: 950 - idx as i32,
                requires_confirm: None,
                action: e.action.clone(),
            })
            .collect()
    }
}

fn is_trackable(item: &LauncherItem) -> bool {
    if item.requires_confirm == Some(true) {
        return false;
    }
    if item.category == LauncherCategory::System
        && (item.action.payload.starts_with("system:volume:set:")
            || item.action.payload.starts_with("system:brightness:set:"))
    {
        return false;
    }
    matches!(
        item.category,
        LauncherCategory::App
            | LauncherCategory::File
            | LauncherCategory::System
            | LauncherCategory::Bookmark
    )
}

fn frecency_weight(entry: &FrecencyEntry, now: u64) -> u64 {
    let age_secs = now.saturating_sub(entry.last_used);
    let age_days = age_secs / 86_400;
    let recency_mult = match age_days {
        0 => 4,
        1..=3 => 3,
        4..=14 => 2,
        _ => 1,
    };
    u64::from(entry.count) * 40 * recency_mult
}

fn frecency_file_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("communicore").join("frecency.json"));
    }
    env::var_os("HOME").filter(|v| !v.is_empty()).map(|home| {
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("communicore")
            .join("frecency.json")
    })
}

fn frecency_queries_file_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        return Some(
            PathBuf::from(xdg)
                .join("communicore")
                .join("frecency_queries.json"),
        );
    }
    env::var_os("HOME").filter(|v| !v.is_empty()).map(|home| {
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("communicore")
            .join("frecency_queries.json")
    })
}

fn save_frecency_queries(map: &HashMap<String, HashMap<String, u32>>) {
    let Some(path) = frecency_queries_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_string_pretty(map) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if let Ok(mut file) = fs::File::create(&tmp) {
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        if file.write_all(json.as_bytes()).is_ok() {
            let _ = fs::rename(&tmp, &path);
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

fn save_frecency(entries: &[FrecencyEntry]) {
    let Some(path) = frecency_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_string_pretty(entries) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if let Ok(mut file) = fs::File::create(&tmp) {
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        if file.write_all(json.as_bytes()).is_ok() {
            let _ = fs::rename(&tmp, &path);
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::LauncherActionType;

    #[test]
    fn boosts_frequent_apps_and_skips_sensitive_categories() {
        let store = FrecencyStore::default();
        let app = LauncherItem {
            id: "app:ghostty".into(),
            category: LauncherCategory::App,
            title: "Ghostty".into(),
            subtitle: None,
            icon: None,
            score: 700,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: "app:ghostty".into(),
            },
        };
        let bw = LauncherItem {
            id: "bw:secret".into(),
            category: LauncherCategory::Bitwarden,
            title: "Bank".into(),
            subtitle: None,
            icon: None,
            score: 900,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::CopySensitive,
                payload: "nope".into(),
            },
        };

        store.record_for_query("gh", &app);
        store.record_for_query("gh", &app);
        store.record_for_query("bank", &bw);

        assert!(store.boost_for("app:ghostty") > 0);
        assert!(store.query_boost_for("gh", "app:ghostty") >= 380);
        assert_eq!(store.boost_for("bw:secret"), 0);
        assert_eq!(store.query_boost_for("bank", "bw:secret"), 0);
        assert_eq!(store.top_home_items(4).len(), 1);
    }
}
