use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::process::Command as TokioCommand;

const MAX_ENTRY_BYTES: usize = 64 * 1024;
const MAX_HTML_BYTES: usize = 192 * 1024;
const MAX_IMAGE_DATA_URI_BYTES: usize = 2 * 1024 * 1024;
const SENSITIVE_MIME_HINTS: &[&str] = &[
    "x-kde-passwordmanagerhint",
    "application/x-bitwarden",
    "x-special/gnome-copied-password",
    "sensitive",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardEntry {
    pub id: String,
    pub hash: String,
    pub text: String,
    pub preview: String,
    pub pinned: bool,
    pub timestamp: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_data_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
}

#[derive(Clone)]
pub struct ClipboardStore {
    entries: Arc<RwLock<Vec<ClipboardEntry>>>,
    suppressed: Arc<RwLock<HashMap<String, Instant>>>,
    last_seen_hash: Arc<RwLock<Option<String>>>,
}

impl Default for ClipboardStore {
    fn default() -> Self {
        Self::load()
    }
}

impl ClipboardStore {
    pub fn load() -> Self {
        let entries = clipboard_file_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Vec<ClipboardEntry>>(&raw).ok())
            .unwrap_or_default();

        let last_hash = entries.first().map(|e| e.hash.clone());
        Self {
            entries: Arc::new(RwLock::new(entries)),
            suppressed: Arc::new(RwLock::new(HashMap::new())),
            last_seen_hash: Arc::new(RwLock::new(last_hash)),
        }
    }

    /// Marks a text hash as sensitive so the background watcher never records it in history.
    pub fn suppress_text(&self, text: &str) -> String {
        let hash = sha256_hex(text);
        if let Ok(mut guard) = self.suppressed.write() {
            guard.insert(hash.clone(), Instant::now() + Duration::from_secs(45));
        }
        if let Ok(mut last) = self.last_seen_hash.write() {
            *last = Some(hash.clone());
        }
        hash
    }

    fn is_suppressed(&self, hash: &str) -> bool {
        let now = Instant::now();
        if let Ok(mut guard) = self.suppressed.write() {
            guard.retain(|_, exp| *exp > now);
            return guard.contains_key(hash);
        }
        false
    }

    pub fn record(&self, text: &str, max_items: usize) -> bool {
        self.record_rich(text, None, max_items)
    }

    pub fn record_rich(&self, text: &str, html: Option<String>, max_items: usize) -> bool {
        if text.trim().is_empty() || text.len() > MAX_ENTRY_BYTES {
            return false;
        }
        let clean_html = html.filter(|h| !h.trim().is_empty() && h.len() <= MAX_HTML_BYTES);
        let hash = sha256_hex(text);
        if self.is_suppressed(&hash) {
            return false;
        }
        let unchanged = self
            .last_seen_hash
            .read()
            .map(|g| g.as_deref() == Some(hash.as_str()))
            .unwrap_or(false);
        if unchanged {
            return false;
        }

        let snapshot = {
            let Ok(mut guard) = self.entries.write() else {
                return false;
            };
            let was_pinned = guard
                .iter()
                .find(|e| e.hash == hash)
                .map(|e| e.pinned)
                .unwrap_or(false);

            guard.retain(|e| e.hash != hash);
            guard.insert(
                0,
                ClipboardEntry {
                    id: format!("clip:{}", &hash[..12]),
                    hash: hash.clone(),
                    text: text.to_string(),
                    preview: make_preview(text),
                    pinned: was_pinned,
                    timestamp: now_unix(),
                    image_data_uri: None,
                    html: clean_html,
                },
            );

            // Preserve pinned items first, trim unpinned oldest beyond max_items
            let cap = max_items.clamp(10, 500);
            if guard.len() > cap {
                let mut pinned: Vec<ClipboardEntry> = Vec::new();
                let mut unpinned: Vec<ClipboardEntry> = Vec::new();
                for item in guard.drain(..) {
                    if item.pinned {
                        pinned.push(item);
                    } else {
                        unpinned.push(item);
                    }
                }
                let allowed_unpinned = cap.saturating_sub(pinned.len());
                unpinned.truncate(allowed_unpinned);
                guard.extend(pinned);
                guard.extend(unpinned);
            }

            guard.clone()
        };

        if let Ok(mut last) = self.last_seen_hash.write() {
            *last = Some(hash);
        }
        save_entries(&snapshot);
        true
    }

    pub fn prune_expired(&self, retention_days: u32) {
        if retention_days == 0 {
            return;
        }
        let cutoff = now_unix().saturating_sub(u64::from(retention_days) * 86_400);
        let maybe_snapshot = {
            let Ok(mut guard) = self.entries.write() else {
                return;
            };
            let before = guard.len();
            guard.retain(|e| e.pinned || e.timestamp >= cutoff);
            if guard.len() < before {
                Some(guard.clone())
            } else {
                None
            }
        };
        if let Some(snapshot) = maybe_snapshot {
            save_entries(&snapshot);
        }
    }

    pub fn record_image(&self, data_uri: &str, max_items: usize, retention_days: u32) -> bool {
        let trimmed = data_uri.trim();
        if !trimmed.starts_with("data:image/png;base64,") || trimmed.len() > MAX_IMAGE_DATA_URI_BYTES {
            return false;
        }
        let hash = sha256_hex(trimmed);
        if self.is_suppressed(&hash) {
            return false;
        }
        let unchanged = self
            .last_seen_hash
            .read()
            .map(|g| g.as_deref() == Some(hash.as_str()))
            .unwrap_or(false);
        if unchanged {
            return false;
        }

        let snapshot = {
            let Ok(mut guard) = self.entries.write() else {
                return false;
            };
            let was_pinned = guard
                .iter()
                .find(|e| e.hash == hash)
                .map(|e| e.pinned)
                .unwrap_or(false);
            guard.retain(|e| e.hash != hash);
            guard.insert(
                0,
                ClipboardEntry {
                    id: format!("clip:{}", &hash[..12]),
                    hash: hash.clone(),
                    text: "[Clipboard Image]".to_string(),
                    preview: "Clipboard Image (PNG)".to_string(),
                    pinned: was_pinned,
                    timestamp: now_unix(),
                    image_data_uri: Some(trimmed.to_string()),
                    html: None,
                },
            );
            let cap = max_items.clamp(10, 500);
            if guard.len() > cap {
                let mut pinned = Vec::new();
                let mut unpinned = Vec::new();
                for item in guard.drain(..) {
                    if item.pinned {
                        pinned.push(item);
                    } else {
                        unpinned.push(item);
                    }
                }
                unpinned.truncate(cap.saturating_sub(pinned.len()));
                guard.extend(pinned);
                guard.extend(unpinned);
            }
            guard.clone()
        };

        if let Ok(mut last) = self.last_seen_hash.write() {
            *last = Some(hash);
        }
        save_entries(&snapshot);
        self.prune_expired(retention_days);
        true
    }

    pub fn merge_with_latest(&self, id: &str, max_items: usize) -> Result<String, String> {
        let merged = {
            let guard = self
                .entries
                .read()
                .map_err(|_| "Clipboard store lock poisoned".to_string())?;
            let selected = guard
                .iter()
                .find(|e| e.id == id)
                .ok_or_else(|| "Clipboard entry not found".to_string())?;
            if selected.image_data_uri.is_some() {
                return Err("Cannot merge an image entry with text.".to_string());
            }
            let latest = guard
                .iter()
                .find(|e| e.image_data_uri.is_none() && e.id != id)
                .ok_or_else(|| "Need at least two text entries to merge.".to_string())?;
            format!("{}\n{}", latest.text, selected.text)
        };
        self.record(&merged, max_items);
        Ok(merged)
    }

    #[cfg(test)]
    pub fn search(&self, query: &str) -> Vec<LauncherItem> {
        self.search_with_retention(query, 0)
    }

    pub fn search_with_retention(&self, query: &str, retention_days: u32) -> Vec<LauncherItem> {
        self.prune_expired(retention_days);
        let trimmed = query.trim();
        let lower = trimmed.to_lowercase();

        if lower == "clear" {
            return vec![LauncherItem {
                id: "clipboard:clear".to_string(),
                category: LauncherCategory::Clipboard,
                title: "Clear Clipboard History".to_string(),
                subtitle: Some("Permanently remove all saved clipboard entries".to_string()),
                icon: None,
                score: 980,
                requires_confirm: Some(true),
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "clipboard:clear".to_string(),
                },
            }];
        }

        let guard = match self.entries.read() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };

        let mut sorted: Vec<&ClipboardEntry> = guard
            .iter()
            .filter(|entry| {
                lower.is_empty()
                    || entry.text.to_lowercase().contains(&lower)
                    || entry.preview.to_lowercase().contains(&lower)
            })
            .collect();

        sorted.sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.timestamp.cmp(&a.timestamp)));
        sorted.truncate(24);

        sorted
            .into_iter()
            .enumerate()
            .map(|(idx, entry)| {
                let pin_prefix = if entry.pinned { "★ " } else { "" };
                let (meta, payload) = if let Some(ref img_uri) = entry.image_data_uri {
                    (
                        format!("{pin_prefix}PNG Image · ↵ Copy image · Ctrl+P Pin · Ctrl+⌫ Del"),
                        img_uri.clone(),
                    )
                } else {
                    let lines = entry.text.lines().count();
                    let chars = entry.text.chars().count();
                    let rich_tag = if entry.html.is_some() { "Rich · " } else { "" };
                    let m = if lines > 1 {
                        format!(
                            "{pin_prefix}{rich_tag}{lines} lines · {chars} chars · ↵ Formatted · Shift+↵ Plain"
                        )
                    } else {
                        format!(
                            "{pin_prefix}{rich_tag}{chars} chars · ↵ Formatted · Shift+↵ Plain"
                        )
                    };
                    (m, entry.text.clone())
                };

                LauncherItem {
                    id: entry.id.clone(),
                    category: LauncherCategory::Clipboard,
                    title: entry.preview.clone(),
                    subtitle: Some(meta),
                    icon: entry.image_data_uri.clone(),
                    score: 950 - idx as i32,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Copy,
                        payload,
                    },
                }
            })
            .collect()
    }

    pub fn get_entry(&self, id: &str) -> Option<ClipboardEntry> {
        self.entries
            .read()
            .ok()?
            .iter()
            .find(|e| e.id == id)
            .cloned()
    }

    pub fn toggle_pin(&self, id: &str) -> Result<bool, String> {
        let (pinned, snapshot) = {
            let mut guard = self
                .entries
                .write()
                .map_err(|_| "Clipboard store lock poisoned".to_string())?;
            let Some(entry) = guard.iter_mut().find(|e| e.id == id) else {
                return Err("Clipboard entry not found".to_string());
            };
            entry.pinned = !entry.pinned;
            (entry.pinned, guard.clone())
        };
        save_entries(&snapshot);
        Ok(pinned)
    }

    pub fn delete_entry(&self, id: &str) -> Result<(), String> {
        let (snapshot, next_head_hash, deleted_hash) = {
            let mut guard = self
                .entries
                .write()
                .map_err(|_| "Clipboard store lock poisoned".to_string())?;
            let removed = guard.iter().find(|e| e.id == id).map(|e| e.hash.clone());
            guard.retain(|e| e.id != id);
            (guard.clone(), guard.first().map(|e| e.hash.clone()), removed)
        };
        if let Some(removed_hash) = deleted_hash {
            if let Ok(mut last) = self.last_seen_hash.write() {
                if last.as_deref() == Some(removed_hash.as_str()) {
                    *last = next_head_hash;
                }
            }
        }
        save_entries(&snapshot);
        Ok(())
    }

    pub fn clear_all(&self) -> Result<(), String> {
        let snapshot = {
            let mut guard = self
                .entries
                .write()
                .map_err(|_| "Clipboard store lock poisoned".to_string())?;
            guard.clear();
            guard.clone()
        };
        if let Ok(mut last) = self.last_seen_hash.write() {
            *last = None;
        }
        save_entries(&snapshot);
        Ok(())
    }
}

/// Reads the current system clipboard natively via GTK3 on the main thread using
/// Communicore's own focused Wayland surface (zero `wl-paste` spawning, zero Mutter
/// popups, and no WebKitGTK `NotAllowedError` gesture restrictions).
///
/// Respects `ignore_sensitive` by inspecting available MIME targets first and skipping
/// password-manager hints. Captures plain text or PNG image data.
pub fn capture_native_gtk_clipboard(
    store: &ClipboardStore,
    prefs: &crate::config::ClipboardPrefs,
) -> bool {
    use base64::Engine as _;

    if !prefs.enabled {
        return false;
    }
    let Some(display) = gdk::Display::default() else {
        return false;
    };
    let Some(clipboard) = gtk::Clipboard::default(&display) else {
        return false;
    };

    if prefs.ignore_sensitive {
        if let Some(targets) = clipboard.wait_for_targets() {
            let mimes = targets
                .iter()
                .map(|a| a.name().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            if has_sensitive_mime(&mimes) {
                return false;
            }
        }
    }

    if let Some(text) = clipboard.wait_for_text() {
        let s = text.as_str();
        if !s.trim().is_empty() {
            let html_atom = gdk::Atom::intern("text/html");
            let html = clipboard
                .wait_for_contents(&html_atom)
                .and_then(|sel| {
                    let bytes = sel.data();
                    if bytes.is_empty() || bytes.len() > MAX_HTML_BYTES {
                        return None;
                    }
                    String::from_utf8(bytes).ok()
                });
            return store.record_rich(s, html, prefs.max_items);
        }
    }

    let png_atom = gdk::Atom::intern("image/png");
    if let Some(selection) = clipboard.wait_for_contents(&png_atom) {
        let bytes = selection.data();
        if !bytes.is_empty() && bytes.len() <= 1_400_000 {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            let data_uri = format!("data:image/png;base64,{b64}");
            return store.record_image(&data_uri, prefs.max_items, prefs.retention_days);
        }
    }

    false
}

/// Places text (and optionally rich `text/html` alongside a `UTF8_STRING` plain-text fallback)
/// onto the Wayland clipboard natively via GTK3 on the main thread.
pub fn write_native_gtk_clipboard(text: &str, html: Option<&str>) -> Result<(), String> {
    let display = gdk::Display::default().ok_or_else(|| "No GDK display available".to_string())?;
    let clipboard =
        gtk::Clipboard::default(&display).ok_or_else(|| "No GTK clipboard available".to_string())?;

    if let Some(html_str) = html.filter(|h| !h.trim().is_empty()) {
        let targets = [
            gtk::TargetEntry::new("text/html", gtk::TargetFlags::empty(), 1),
            gtk::TargetEntry::new("UTF8_STRING", gtk::TargetFlags::empty(), 2),
            gtk::TargetEntry::new("text/plain;charset=utf-8", gtk::TargetFlags::empty(), 2),
            gtk::TargetEntry::new("text/plain", gtk::TargetFlags::empty(), 2),
        ];
        let html_bytes = html_str.as_bytes().to_vec();
        let text_owned = text.to_string();
        let ok = clipboard.set_with_data(&targets, move |_cb, selection, info| {
            if info == 1 {
                let atom = gdk::Atom::intern("text/html");
                selection.set(&atom, 8, &html_bytes);
            } else {
                selection.set_text(&text_owned);
            }
        });
        if !ok {
            clipboard.set_text(text);
        }
    } else {
        clipboard.set_text(text);
    }
    clipboard.store();
    Ok(())
}

/// Optional Wayland auto-paste via `ydotool` (requires `ydotoold` daemon running).
/// Uses strictly whitelisted Linux evdev keycodes (`29` = Left Ctrl, `47` = V) with
/// separate `.arg()` calls — never invokes `sh -c`. Returns `true` if pasted.
pub fn try_ydotool_paste() -> bool {
    std::process::Command::new("ydotool")
        .arg("key")
        .arg("29:1")
        .arg("47:1")
        .arg("47:0")
        .arg("29:0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Copies a sensitive secret (e.g. Bitwarden password/TOTP) to Wayland clipboard without
/// recording it in history and auto-clears after 30 seconds by running `wl-copy --foreground`
/// and terminating the process if it is still serving the selection (never spawns `wl-paste`).
pub async fn copy_sensitive_with_autoclear(
    store: &ClipboardStore,
    secret: &str,
) -> Result<(), String> {
    let _hash = store.suppress_text(secret);

    let mut child = TokioCommand::new("wl-copy")
        .arg("--foreground")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("Failed to invoke wl-copy: {err}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        if let Err(err) = stdin.write_all(secret.as_bytes()).await {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(format!("Failed writing secret to clipboard: {err}"));
        }
        let _ = stdin.shutdown().await;
    }

    tauri::async_runtime::spawn(async move {
        tokio::select! {
            _ = child.wait() => {}
            _ = tokio::time::sleep(Duration::from_secs(30)) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
            }
        }
    });

    Ok(())
}

// Note: On GNOME Wayland, `navigator.clipboard.readText()` does not expose custom MIME types
// like `x-kde-passwordManagerHint` or `application/x-bitwarden`. Keep this helper for tests
// and future native portal support without spawning `wl-paste` (which triggers Mutter popups).
#[allow(dead_code)]
pub fn has_sensitive_mime(mime_list: &str) -> bool {
    let lower = mime_list.to_ascii_lowercase();
    SENSITIVE_MIME_HINTS.iter().any(|hint| lower.contains(hint))
}

pub fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn make_preview(text: &str) -> String {
    let compact: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = compact.chars();
    let head: String = chars.by_ref().take(90).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn clipboard_file_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("communicore").join("clipboard.json"));
    }
    env::var_os("HOME").filter(|v| !v.is_empty()).map(|home| {
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("communicore")
            .join("clipboard.json")
    })
}

fn save_entries(entries: &[ClipboardEntry]) {
    let Some(path) = clipboard_file_path() else {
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

    #[test]
    fn suppresses_sensitive_text_and_detects_password_manager_mime() {
        assert!(has_sensitive_mime("text/plain\nx-kde-passwordManagerHint\n"));
        assert!(!has_sensitive_mime("text/plain;charset=utf-8\nUTF8_STRING\n"));

        let store = ClipboardStore {
            entries: Arc::new(RwLock::new(Vec::new())),
            suppressed: Arc::new(RwLock::new(HashMap::new())),
            last_seen_hash: Arc::new(RwLock::new(None)),
        };
        store.suppress_text("super-secret-password");
        assert!(!store.record("super-secret-password", 50));
        assert!(store.search("").is_empty());
    }

    #[test]
    fn deduplicates_and_preserves_pin_state() {
        let store = ClipboardStore {
            entries: Arc::new(RwLock::new(Vec::new())),
            suppressed: Arc::new(RwLock::new(HashMap::new())),
            last_seen_hash: Arc::new(RwLock::new(None)),
        };
        assert!(store.record("hello world", 50));
        let id = store.search("")[0].id.clone();
        assert!(store.toggle_pin(&id).unwrap());
        assert!(store.record("second item", 50));

        let items = store.search("");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "hello world"); // pinned stays on top
    }
}
