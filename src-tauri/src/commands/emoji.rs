use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

const MAX_RECENT_EMOJIS: usize = 24;
const MAX_EMOJI_RESULTS: usize = 40;

const POPULAR_FALLBACK_GLYPHS: &[&str] = &[
    "🚀", "✨", "🔥", "👍", "❤️", "😂", "🎉", "🙏", "✅", "👀", "💡", "⚡", "🎯", "🧠", "📌",
    "🛠️", "💻", "📦", "✈️", "🔐", "🎵", "📅", "☕", "🌟", "🙌", "🤝", "😎", "🤔", "💯", "🥳",
    "🔔", "📎",
];

#[derive(Clone)]
pub struct EmojiStore {
    recents: Arc<RwLock<Vec<String>>>,
}

impl Default for EmojiStore {
    fn default() -> Self {
        Self::load()
    }
}

impl EmojiStore {
    pub fn load() -> Self {
        let recents = recent_file_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default();
        Self {
            recents: Arc::new(RwLock::new(recents)),
        }
    }

    pub fn record_use(&self, glyph: &str) {
        let trimmed = glyph.trim();
        if trimmed.is_empty() {
            return;
        }
        let snapshot = {
            let Ok(mut guard) = self.recents.write() else {
                return;
            };
            guard.retain(|g| g != trimmed);
            guard.insert(0, trimmed.to_string());
            guard.truncate(MAX_RECENT_EMOJIS);
            guard.clone()
        };
        if let Some(path) = recent_file_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string(&snapshot) {
                let tmp = path.with_extension("json.tmp");
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::rename(&tmp, &path);
                } else {
                    let _ = fs::remove_file(&tmp);
                }
            }
        }
    }

    pub fn search(&self, query: &str) -> Vec<LauncherItem> {
        let needle = query.trim().to_lowercase().replace(':', "");

        if needle.is_empty() {
            let mut seen = HashSet::new();
            let mut items = Vec::new();
            let recents = self
                .recents
                .read()
                .map(|g| g.clone())
                .unwrap_or_default();

            for (idx, glyph) in recents.iter().enumerate() {
                if let Some(e) = emojis::get(glyph) {
                    if seen.insert(e.as_str()) {
                        items.push(emoji_to_item(e, 980 - idx as i32));
                    }
                }
            }
            for (idx, glyph) in POPULAR_FALLBACK_GLYPHS.iter().enumerate() {
                if items.len() >= MAX_EMOJI_RESULTS {
                    break;
                }
                if let Some(e) = emojis::get(glyph) {
                    if seen.insert(e.as_str()) {
                        items.push(emoji_to_item(e, 900 - idx as i32));
                    }
                }
            }
            return items;
        }

        let mut scored: Vec<(i32, &emojis::Emoji)> = Vec::new();
        for e in emojis::iter() {
            if let Some(score) = score_emoji(e, &needle) {
                scored.push((score, e));
            }
        }

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name().cmp(b.1.name())));
        scored.truncate(MAX_EMOJI_RESULTS);

        scored
            .into_iter()
            .map(|(score, e)| emoji_to_item(e, score))
            .collect()
    }
}

fn score_emoji(e: &emojis::Emoji, needle: &str) -> Option<i32> {
    if e.as_str() == needle {
        return Some(1000);
    }

    let mut best: Option<i32> = None;
    for sc in e.shortcodes() {
        let sc_lower = sc.to_lowercase();
        let sc_spaced = sc_lower.replace('_', " ");
        if sc_lower == needle || sc_spaced == needle {
            return Some(980);
        }
        if sc_lower.starts_with(needle) || sc_spaced.starts_with(needle) {
            best = Some(best.map_or(920, |b| b.max(920)));
        } else if sc_lower.contains(needle) || sc_spaced.contains(needle) {
            best = Some(best.map_or(820, |b| b.max(820)));
        }
    }

    let name = e.name().to_lowercase();
    if name == needle {
        return Some(970);
    }
    if name.starts_with(needle) {
        best = Some(best.map_or(900, |b| b.max(900)));
    } else if name.split_whitespace().any(|w| w.starts_with(needle)) {
        best = Some(best.map_or(850, |b| b.max(850)));
    } else if name.contains(needle) {
        best = Some(best.map_or(760, |b| b.max(760)));
    }

    best
}

fn emoji_to_item(e: &emojis::Emoji, score: i32) -> LauncherItem {
    let shortcode = e
        .shortcode()
        .map(|s| format!(":{s}:"))
        .unwrap_or_default();
    let subtitle = if shortcode.is_empty() {
        e.name().to_string()
    } else {
        format!("{shortcode} · {}", e.name())
    };
    let glyph = e.as_str().to_string();

    LauncherItem {
        id: format!("emoji:{glyph}"),
        category: LauncherCategory::Emoji,
        title: glyph.clone(),
        subtitle: Some(subtitle),
        icon: None,
        score,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::Copy,
            payload: glyph,
        },
    }
}

fn recent_file_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        return Some(
            PathBuf::from(xdg)
                .join("communicore")
                .join("recent_emoji.json"),
        );
    }
    env::var_os("HOME").filter(|v| !v.is_empty()).map(|home| {
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("communicore")
            .join("recent_emoji.json")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_emoji_by_shortcode_and_name() {
        let store = EmojiStore {
            recents: Arc::new(RwLock::new(Vec::new())),
        };
        let rocket = store.search("rocket");
        assert!(!rocket.is_empty());
        assert_eq!(rocket[0].title, "🚀");

        let popular = store.search("");
        assert!(popular.len() >= 20);
    }
}
