use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use base64::Engine;
use std::collections::{HashMap, HashSet, VecDeque};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::UNIX_EPOCH;

const MAX_ICON_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub comment: Option<String>,
    pub keywords: Vec<String>,
    pub exec: String,
    pub icon: Option<String>,
    pub working_dir: Option<String>,
    pub terminal: bool,
}

#[derive(Clone, Default)]
pub struct AppCache {
    apps: Arc<RwLock<Vec<DesktopApp>>>,
    by_id: Arc<RwLock<HashMap<String, DesktopApp>>>,
    icon_cache: Arc<RwLock<HashMap<String, Option<String>>>>,
    last_signature: Arc<RwLock<Vec<(PathBuf, u64)>>>,
    refreshing: Arc<AtomicBool>,
}

impl AppCache {
    pub fn load_now(&self) {
        let sig = compute_desktop_dirs_signature(&desktop_search_dirs());
        let scanned = scan_desktop_applications();
        let map: HashMap<String, DesktopApp> = scanned
            .iter()
            .map(|app| (app.id.clone(), app.clone()))
            .collect();

        if let Ok(mut guard) = self.apps.write() {
            *guard = scanned;
        }
        if let Ok(mut guard) = self.by_id.write() {
            *guard = map;
        }
        if let Ok(mut guard) = self.last_signature.write() {
            *guard = sig;
        }
    }

    /// Cheaply checks XDG desktop directory mtimes and spawns a non-blocking
    /// background refresh if applications were installed or removed.
    pub fn maybe_refresh_async(&self) {
        let current = compute_desktop_dirs_signature(&desktop_search_dirs());
        let changed = self
            .last_signature
            .read()
            .map(|prev| *prev != current)
            .unwrap_or(true);
        if !changed {
            return;
        }
        if self
            .refreshing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let cache = self.clone();
        std::thread::spawn(move || {
            cache.load_now();
            cache.refreshing.store(false, Ordering::SeqCst);
        });
    }

    pub fn app_count(&self) -> usize {
        self.apps.read().map(|g| g.len()).unwrap_or(0)
    }

    pub fn resolve_icon_cached(&self, icon_key: &str) -> Option<String> {
        let trimmed = icon_key.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Ok(guard) = self.icon_cache.read() {
            if let Some(cached) = guard.get(trimmed) {
                return cached.clone();
            }
        }

        let resolved = resolve_icon_to_data_uri(trimmed);
        if let Ok(mut guard) = self.icon_cache.write() {
            guard.insert(trimmed.to_string(), resolved.clone());
        }
        resolved
    }

    pub fn icon_data_uri_for_app(&self, app_id: &str) -> Option<String> {
        let icon_key = self
            .by_id
            .read()
            .ok()?
            .get(app_id)
            .and_then(|app| app.icon.clone())?;
        self.resolve_icon_cached(&icon_key)
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<LauncherItem> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let needle = trimmed.to_lowercase();

        let mut scored: Vec<(i32, DesktopApp)> = {
            let guard = match self.apps.read() {
                Ok(g) => g,
                Err(_) => return Vec::new(),
            };
            guard
                .iter()
                .filter_map(|app| score_app(app, &needle).map(|score| (score, app.clone())))
                .collect()
        };

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        scored.truncate(limit);

        scored
            .into_iter()
            .map(|(score, app)| {
                let subtitle = app
                    .generic_name
                    .clone()
                    .or_else(|| app.comment.clone())
                    .filter(|s| !s.is_empty());
                let icon = app
                    .icon
                    .as_deref()
                    .and_then(|key| self.resolve_icon_cached(key));

                LauncherItem {
                    id: app.id.clone(),
                    category: LauncherCategory::App,
                    title: app.name,
                    subtitle,
                    icon,
                    score,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Execute,
                        payload: app.id,
                    },
                }
            })
            .collect()
    }

    pub fn launch_by_id(&self, id: &str) -> Result<(), String> {
        let app = self
            .by_id
            .read()
            .map_err(|_| "App cache lock poisoned".to_string())?
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Application not found: {id}"))?;

        launch_desktop_app(&app)
    }
}

fn compute_desktop_dirs_signature(dirs: &[PathBuf]) -> Vec<(PathBuf, u64)> {
    dirs.iter()
        .map(|dir| {
            let stamp = fs::metadata(dir)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (dir.clone(), stamp)
        })
        .collect()
}

fn desktop_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = env::var_os("HOME") {
        let home_path = PathBuf::from(home);
        // User-local overrides come first so deduplication favors them.
        dirs.push(home_path.join(".local/share/applications"));
        dirs.push(home_path.join(".local/share/flatpak/exports/share/applications"));
    }

    dirs.push(PathBuf::from("/usr/local/share/applications"));
    dirs.push(PathBuf::from("/usr/share/applications"));
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    dirs.push(PathBuf::from("/var/lib/snapd/desktop/applications"));

    dirs
}

const MAX_DESKTOP_SCAN_DEPTH: usize = 4;

fn current_desktops() -> Vec<String> {
    env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_else(|_| "GNOME".to_string())
        .split(':')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn try_exec_available(try_exec: &str) -> bool {
    let trimmed = try_exec.trim();
    if trimmed.is_empty() {
        return true;
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        return path.is_file();
    }
    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).any(|dir| dir.join(trimmed).is_file()))
        .unwrap_or(false)
}

pub fn scan_desktop_applications() -> Vec<DesktopApp> {
    let mut seen_ids = HashSet::new();
    let mut apps = Vec::new();
    let desktops = current_desktops();

    for dir in desktop_search_dirs() {
        if !dir.is_dir() {
            continue;
        }
        collect_desktop_files(&dir, 0, &desktops, &mut seen_ids, &mut apps);
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

fn collect_desktop_files(
    dir: &Path,
    depth: usize,
    desktops: &[String],
    seen_ids: &mut HashSet<String>,
    apps: &mut Vec<DesktopApp>,
) {
    if depth > MAX_DESKTOP_SCAN_DEPTH {
        return;
    }

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() && !file_type.is_symlink() {
            collect_desktop_files(&path, depth + 1, desktops, seen_ids, apps);
            continue;
        }
        if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
            continue;
        }

        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let desktop_id = format!("app:{}", stem.to_lowercase());
        if seen_ids.contains(&desktop_id) {
            continue;
        }

        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };

        if let Some((app, try_exec)) = parse_desktop_entry_with_desktops(&desktop_id, &content, desktops) {
            if let Some(ref binary) = try_exec {
                if !try_exec_available(binary) {
                    continue;
                }
            }
            seen_ids.insert(desktop_id);
            apps.push(app);
        }
    }
}

#[cfg(test)]
pub fn parse_desktop_entry(id: &str, content: &str) -> Option<DesktopApp> {
    let defaults = vec!["zorin".to_string(), "gnome".to_string()];
    parse_desktop_entry_with_desktops(id, content, &defaults).map(|(app, _)| app)
}

fn parse_desktop_entry_with_desktops(
    id: &str,
    content: &str,
    desktops: &[String],
) -> Option<(DesktopApp, Option<String>)> {
    let mut in_main_section = false;
    let mut entry_type: Option<String> = None;
    let mut name: Option<String> = None;
    let mut generic_name: Option<String> = None;
    let mut comment: Option<String> = None;
    let mut keywords: Vec<String> = Vec::new();
    let mut exec: Option<String> = None;
    let mut try_exec: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut working_dir: Option<String> = None;
    let mut terminal = false;
    let mut no_display = false;
    let mut hidden = false;
    let mut only_show_in: Vec<String> = Vec::new();
    let mut not_show_in: Vec<String> = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            in_main_section = line == "[Desktop Entry]";
            continue;
        }

        if !in_main_section {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();

        match key {
            "Type" => entry_type = Some(value.to_string()),
            "Name" => name = Some(value.to_string()),
            "GenericName" => generic_name = Some(value.to_string()),
            "Comment" => comment = Some(value.to_string()),
            "Keywords" => {
                keywords = value
                    .split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "Exec" => exec = Some(value.to_string()),
            "TryExec" if !value.is_empty() => try_exec = Some(value.to_string()),
            "Icon" => icon = Some(value.to_string()),
            "Path" if !value.is_empty() => working_dir = Some(value.to_string()),
            "Terminal" => terminal = value.eq_ignore_ascii_case("true"),
            "NoDisplay" => no_display = value.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = value.eq_ignore_ascii_case("true"),
            "OnlyShowIn" => {
                only_show_in = value
                    .split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_ascii_lowercase)
                    .collect();
            }
            "NotShowIn" => {
                not_show_in = value
                    .split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_ascii_lowercase)
                    .collect();
            }
            _ => {}
        }
    }

    if no_display || hidden {
        return None;
    }

    if !only_show_in.is_empty() && !desktops.iter().any(|d| only_show_in.contains(d)) {
        return None;
    }
    if !not_show_in.is_empty() && desktops.iter().any(|d| not_show_in.contains(d)) {
        return None;
    }

    if entry_type.as_deref() != Some("Application") {
        return None;
    }

    let name = name.filter(|s| !s.is_empty())?;
    let exec = exec.filter(|s| !s.is_empty())?;

    Some((
        DesktopApp {
            id: id.to_string(),
            name,
            generic_name,
            comment,
            keywords,
            exec,
            icon,
            working_dir,
            terminal,
        },
        try_exec,
    ))
}

fn score_app(app: &DesktopApp, needle: &str) -> Option<i32> {
    let name = app.name.to_lowercase();
    if name == needle {
        return Some(980);
    }
    if name.starts_with(needle) {
        return Some(920 - (name.len() as i32 - needle.len() as i32).min(40));
    }
    if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(needle)) {
        return Some(860);
    }
    if let Some(pos) = name.find(needle) {
        return Some(800 - (pos as i32).min(40));
    }

    if let Some(ref generic) = app.generic_name {
        let g = generic.to_lowercase();
        if g.starts_with(needle) {
            return Some(710);
        }
        if g.contains(needle) {
            return Some(650);
        }
    }

    if app.keywords.iter().any(|k| k.to_lowercase().starts_with(needle)) {
        return Some(690);
    }
    if app.keywords.iter().any(|k| k.to_lowercase().contains(needle)) {
        return Some(620);
    }

    if let Some(ref comment) = app.comment {
        if comment.to_lowercase().contains(needle) {
            return Some(560);
        }
    }

    let id_tail = app.id.strip_prefix("app:").unwrap_or(&app.id);
    if id_tail.contains(needle) {
        return Some(540);
    }

    // Tight subsequence fuzzy match on app name only (avoids noisy false positives)
    subsequence_score(&name, needle).map(|s| 450 + s.min(120))
}

fn subsequence_score(haystack: &str, needle: &str) -> Option<i32> {
    if needle.len() < 2 {
        return None;
    }

    let mut score = 0i32;
    let mut prev_match: Option<usize> = None;
    let mut search_from = 0usize;

    for ch in needle.chars() {
        let found = haystack[search_from..].find(ch)?;
        let abs_idx = search_from + found;
        if let Some(prev) = prev_match {
            if abs_idx == prev + 1 {
                score += 18;
            } else {
                score -= (abs_idx - prev).min(10) as i32;
            }
        } else if abs_idx == 0 {
            score += 20;
        }
        prev_match = Some(abs_idx);
        search_from = abs_idx + ch.len_utf8();
    }

    if score > -20 {
        Some(score.max(0))
    } else {
        None
    }
}

/// Tokenizes a freedesktop `Exec=` line without invoking any shell,
/// stripping field codes like `%u`, `%U`, `%f`, `%F`, `%i`, `%c`, `%k`.
pub fn parse_exec_tokens(exec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut chars = exec.chars().peekable();
    let mut quote: Option<char> = None;

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if ch == '\\' && q == '"' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(ch);
                }
            }
            None => match ch {
                '"' | '\'' => quote = Some(ch),
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                c if c.is_whitespace() => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                _ => current.push(ch),
            },
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
        .into_iter()
        .filter_map(|tok| {
            // Standalone field codes are removed completely
            if matches!(
                tok.as_str(),
                "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k" | "%v" | "%m"
            ) {
                return None;
            }
            // Single-pass percent decoder so literal `%%u` becomes `%u` instead of being stripped.
            let mut cleaned = String::with_capacity(tok.len());
            let mut it = tok.chars().peekable();
            while let Some(c) = it.next() {
                if c == '%' {
                    match it.peek().copied() {
                        Some('%') => {
                            it.next();
                            cleaned.push('%');
                        }
                        Some('f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'i' | 'c' | 'k' | 'v' | 'm') => {
                            it.next();
                        }
                        _ => cleaned.push('%'),
                    }
                } else {
                    cleaned.push(c);
                }
            }
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            }
        })
        .collect()
}

fn launch_desktop_app(app: &DesktopApp) -> Result<(), String> {
    let tokens = parse_exec_tokens(&app.exec);
    let (program, args) = tokens
        .split_first()
        .ok_or_else(|| format!("Invalid Exec line for {}", app.name))?;

    let mut command = if app.terminal {
        let term = ["ghostty", "/snap/bin/ghostty", "x-terminal-emulator"]
            .into_iter()
            .find(|bin| {
                if bin.starts_with('/') {
                    Path::new(bin).is_file()
                } else {
                    env::var_os("PATH")
                        .map(|paths| env::split_paths(&paths).any(|dir| dir.join(bin).is_file()))
                        .unwrap_or(false)
                }
            })
            .unwrap_or("x-terminal-emulator");
        let mut cmd = Command::new(term);
        cmd.arg("-e").arg(program).args(args);
        cmd
    } else {
        let mut cmd = Command::new(program);
        cmd.args(args);
        cmd
    };

    if let Some(ref dir) = app.working_dir {
        let path = Path::new(dir);
        if path.is_dir() {
            command.current_dir(path);
        }
    }

    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to launch {}: {err}", app.name))
}

fn active_icon_theme_name() -> Option<String> {
    let output = Command::new("gsettings")
        .arg("get")
        .arg("org.gnome.desktop.interface")
        .arg("icon-theme")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    let cleaned = raw.trim().trim_matches('\'').trim_matches('"').trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn icon_theme_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    if let Some(home) = env::var_os("HOME") {
        let home_path = PathBuf::from(home);
        bases.push(home_path.join(".local/share/icons"));
        bases.push(home_path.join(".icons"));
        bases.push(home_path.join(".local/share/flatpak/exports/share/icons"));
    }
    bases.push(PathBuf::from("/var/lib/flatpak/exports/share/icons"));
    bases.push(PathBuf::from("/usr/local/share/icons"));
    bases.push(PathBuf::from("/usr/share/icons"));
    bases.into_iter().filter(|p| p.is_dir()).collect()
}

fn read_theme_inherits(theme_dir: &Path) -> Vec<String> {
    let index_path = theme_dir.join("index.theme");
    let Ok(content) = fs::read_to_string(index_path) else {
        return Vec::new();
    };
    let mut in_header = false;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_header = line == "[Icon Theme]";
            continue;
        }
        if !in_header {
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            if key.trim() == "Inherits" {
                return val
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect();
            }
        }
    }
    Vec::new()
}

fn ordered_icon_search_dirs() -> &'static [PathBuf] {
    static DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let bases = icon_theme_bases();
        let mut queue: VecDeque<String> = VecDeque::new();
        if let Some(active) = active_icon_theme_name() {
            queue.push_back(active);
        }
        for fallback in ["Adwaita", "Zorin", "hicolor"] {
            queue.push_back(fallback.to_string());
        }

        let mut seen_themes = HashSet::new();
        let mut themes = Vec::new();
        while let Some(theme) = queue.pop_front() {
            if themes.len() >= 14 || !seen_themes.insert(theme.clone()) {
                continue;
            }
            for base in &bases {
                let dir = base.join(&theme);
                if dir.is_dir() {
                    for parent in read_theme_inherits(&dir) {
                        if !seen_themes.contains(&parent) {
                            queue.push_back(parent);
                        }
                    }
                }
            }
            themes.push(theme);
        }

        const SUBDIRS: &[&str] = &[
            "apps/scalable",
            "scalable/apps",
            "apps/48",
            "apps/64",
            "apps/128",
            "apps/32",
            "48x48/apps",
            "64x64/apps",
            "128x128/apps",
            "256x256/apps",
            "32x32/apps",
            "apps/48x48",
            "apps/64x64",
            "categories/scalable",
            "scalable/categories",
            "places/scalable",
            "scalable/places",
            "devices/scalable",
            "scalable/devices",
            "48x48/categories",
            "48x48/places",
            "48x48/devices",
        ];

        let mut dirs = Vec::new();
        let mut seen_dirs = HashSet::new();
        for theme in &themes {
            for base in &bases {
                let theme_root = base.join(theme);
                if !theme_root.is_dir() {
                    continue;
                }
                for sub in SUBDIRS {
                    let cand = theme_root.join(sub);
                    if cand.is_dir() && seen_dirs.insert(cand.clone()) {
                        dirs.push(cand);
                    }
                }
            }
        }

        let pixmaps = PathBuf::from("/usr/share/pixmaps");
        if pixmaps.is_dir() {
            dirs.push(pixmaps);
        }
        dirs
    })
}

fn mime_for_icon_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "svg" => Some("image/svg+xml"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

fn encode_icon_file(path: &Path) -> Option<String> {
    let mime = mime_for_icon_path(path)?;
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_ICON_BYTES as u64 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

fn resolve_icon_path(icon_key: &str) -> Option<PathBuf> {
    let as_path = Path::new(icon_key);
    if as_path.is_absolute() {
        if as_path.is_file() && mime_for_icon_path(as_path).is_some() {
            return Some(as_path.to_path_buf());
        }
        for ext in ["svg", "png", "webp"] {
            let with_ext = PathBuf::from(format!("{icon_key}.{ext}"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
        return None;
    }

    let has_supported_ext = mime_for_icon_path(as_path).is_some();
    for dir in ordered_icon_search_dirs() {
        if has_supported_ext {
            let cand = dir.join(icon_key);
            if cand.is_file() {
                return Some(cand);
            }
        } else {
            for ext in ["svg", "png", "webp"] {
                let cand = dir.join(format!("{icon_key}.{ext}"));
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn resolve_icon_to_data_uri(icon_key: &str) -> Option<String> {
    let path = resolve_icon_path(icon_key)?;
    encode_icon_file(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_desktop_entry() {
        let sample = "\
[Desktop Entry]
Type=Application
Name=Firefox
GenericName=Web Browser
Comment=Browse the Web
Keywords=Internet;Browser;
Exec=firefox %u
Icon=firefox
NoDisplay=false
[Desktop Action new-window]
Name=New Window
Exec=firefox --new-window
";
        let app = parse_desktop_entry("app:firefox", sample).expect("should parse");
        assert_eq!(app.name, "Firefox");
        assert_eq!(app.exec, "firefox %u");
        assert_eq!(app.keywords, vec!["Internet", "Browser"]);
    }

    #[test]
    fn skips_nodisplay_and_hidden() {
        let sample = "[Desktop Entry]\nType=Application\nName=HiddenApp\nExec=foo\nNoDisplay=true\n";
        assert!(parse_desktop_entry("app:hidden", sample).is_none());
    }

    #[test]
    fn strips_field_codes_and_respects_quotes() {
        let tokens = parse_exec_tokens("\"/opt/My App/bin\" --flag=\"a b\" --fmt=%%u %U");
        assert_eq!(tokens, vec!["/opt/My App/bin", "--flag=a b", "--fmt=%u"]);
    }

    #[test]
    fn honors_only_show_in_and_not_show_in() {
        let kde_only = "[Desktop Entry]\nType=Application\nName=KCalc\nExec=kcalc\nOnlyShowIn=KDE;\n";
        assert!(parse_desktop_entry("app:kcalc", kde_only).is_none());

        let not_gnome = "[Desktop Entry]\nType=Application\nName=Other\nExec=other\nNotShowIn=GNOME;\n";
        assert!(parse_desktop_entry("app:other", not_gnome).is_none());

        let gnome_ok = "[Desktop Entry]\nType=Application\nName=Files\nExec=nautilus\nOnlyShowIn=GNOME;XFCE;\n";
        assert!(parse_desktop_entry("app:nautilus", gnome_ok).is_some());
    }

    #[test]
    fn ranks_prefix_above_substring() {
        let ghostty = DesktopApp {
            id: "app:ghostty".into(),
            name: "Ghostty".into(),
            generic_name: Some("Terminal".into()),
            comment: None,
            keywords: vec![],
            exec: "ghostty".into(),
            icon: None,
            working_dir: None,
            terminal: false,
        };
        let other = DesktopApp {
            id: "app:other".into(),
            name: "My Ghostty Notes".into(),
            generic_name: None,
            comment: None,
            keywords: vec![],
            exec: "notes".into(),
            icon: None,
            working_dir: None,
            terminal: false,
        };

        assert!(score_app(&ghostty, "ghost").unwrap() > score_app(&other, "ghost").unwrap());
    }
}
