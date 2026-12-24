use crate::commands::apps::AppCache;
use crate::commands::bookmarks::BookmarkCache;
use crate::commands::clipboard::ClipboardStore;
use crate::commands::color::try_color;
use crate::commands::contacts::ContactsCache;
use crate::commands::convert::try_convert;
use crate::commands::currency::CurrencyCache;
use crate::commands::devtools::try_devtool;
use crate::commands::emoji::EmojiStore;
use crate::commands::files::browse_directory;
use crate::commands::frecency::FrecencyStore;
use crate::commands::math::evaluate_math;
use crate::commands::notes::query_notes;
use crate::commands::spell::check_spelling;
use crate::commands::system::search_system_commands;
use crate::commands::timers::TimerManager;
use crate::config::{build_bang_url, resolve_alias, AppConfig, EnabledPlugins, PrefixConfig};
use crate::plugins::PluginRegistry;
use crate::types::{
    LauncherAction, LauncherActionType, LauncherCategory, LauncherItem, SearchResponse,
    SearchRoute,
};

fn matches_prefix<'a>(query: &'a str, prefix: &str) -> Option<&'a str> {
    let start = query.trim_start();
    let trimmed = start.trim_end();
    if trimmed.eq_ignore_ascii_case(prefix) {
        return Some("");
    }
    if start.len() > prefix.len()
        && start
            .get(..prefix.len())
            .map(|head| head.eq_ignore_ascii_case(prefix))
            .unwrap_or(false)
    {
        let after = &start[prefix.len()..];
        if let Some(rest) = after.strip_prefix(' ') {
            return Some(rest.trim());
        }
        // Allow compact `:rocket` for single-punctuation emoji prefix
        if prefix == ":" && !after.trim().is_empty() {
            return Some(after.trim());
        }
    }
    None
}

/// Translates user-configured plugin prefixes into canonical plugin prefixes
/// (`t `, `td`, `sp`, etc.), returning `None` if no plugin prefix matches.
/// Hardcoded aliases (e.g. `epcot`, `calendar`) only match when their primary
/// prefix is still set to its default so customization genuinely disables old triggers.
#[cfg(test)]
pub fn route_plugin_query(query: &str, prefixes: &PrefixConfig) -> Option<String> {
    let all_enabled = EnabledPlugins {
        spotify: true,
        weather: true,
        dictionary: true,
        gemini: true,
        todoist: true,
        bitwarden: true,
        flights: true,
        disney: true,
    };
    route_plugin_query_with_enabled(query, prefixes, &all_enabled)
}

pub fn route_plugin_query_with_enabled(
    query: &str,
    prefixes: &PrefixConfig,
    enabled: &EnabledPlugins,
) -> Option<String> {
    if enabled.todoist {
        if let Some(rest) = matches_prefix(query, &prefixes.todoist_today) {
            return Some(if rest.is_empty() {
                "td".to_string()
            } else {
                format!("td {rest}")
            });
        }
        if let Some(rest) = matches_prefix(query, &prefixes.todoist_add) {
            if !rest.is_empty() || query.trim_start().ends_with(' ') {
                return Some(format!("t {rest}"));
            }
        }
    }
    if enabled.spotify {
        if let Some(rest) = matches_prefix(query, &prefixes.spotify) {
            return Some(if rest.is_empty() {
                "sp".to_string()
            } else {
                format!("sp {rest}")
            });
        }
    }
    if enabled.bitwarden {
        if let Some(rest) = matches_prefix(query, &prefixes.bitwarden) {
            return Some(if rest.is_empty() {
                "bw".to_string()
            } else {
                format!("bw {rest}")
            });
        }
    }
    if enabled.flights {
        if let Some(rest) = matches_prefix(query, &prefixes.flights) {
            return Some(if rest.is_empty() {
                "fl".to_string()
            } else {
                format!("fl {rest}")
            });
        }
        if prefixes.flights.eq_ignore_ascii_case("fl") {
            if let Some(rest) = matches_prefix(query, "flight") {
                return Some(if rest.is_empty() {
                    "fl".to_string()
                } else {
                    format!("fl {rest}")
                });
            }
        }
    }
    if enabled.disney {
        if let Some(rest) = matches_prefix(query, &prefixes.disney) {
            return Some(if rest.is_empty() {
                "wdw".to_string()
            } else {
                format!("wdw {rest}")
            });
        }
        if prefixes.disney.eq_ignore_ascii_case("wdw") {
            for alias in [
                "epcot", "ep", "mk", "magic", "hs", "dhs", "hollywood", "ak", "dak", "animal",
                "dl", "dlr", "disneyland", "dca", "disney",
            ] {
                if let Some(rest) = matches_prefix(query, alias) {
                    return Some(if rest.is_empty() {
                        alias.to_string()
                    } else {
                        format!("{alias} {rest}")
                    });
                }
            }
        }
    }
    if let Some(rest) = matches_prefix(query, &prefixes.audio) {
        return Some(if rest.is_empty() {
            "audio".to_string()
        } else {
            format!("audio {rest}")
        });
    }
    if let Some(rest) = matches_prefix(query, &prefixes.mic) {
        return Some(if rest.is_empty() {
            "mic".to_string()
        } else {
            format!("mic {rest}")
        });
    }
    if enabled.weather {
        if let Some(rest) = matches_prefix(query, &prefixes.weather) {
            return Some(if rest.is_empty() {
                "wx".to_string()
            } else {
                format!("wx {rest}")
            });
        }
        if prefixes.weather.eq_ignore_ascii_case("wx") {
            if let Some(rest) = matches_prefix(query, "weather") {
                return Some(if rest.is_empty() {
                    "wx".to_string()
                } else {
                    format!("wx {rest}")
                });
            }
        }
    }
    if enabled.dictionary {
        if let Some(rest) = matches_prefix(query, &prefixes.dictionary) {
            return Some(if rest.is_empty() {
                "def".to_string()
            } else {
                format!("def {rest}")
            });
        }
        if prefixes.dictionary.eq_ignore_ascii_case("def") {
            if let Some(rest) = matches_prefix(query, "define") {
                return Some(if rest.is_empty() {
                    "def".to_string()
                } else {
                    format!("def {rest}")
                });
            }
        }
    }
    if let Some(rest) = matches_prefix(query, &prefixes.calendar) {
        return Some(if rest.is_empty() {
            "cal".to_string()
        } else {
            format!("cal {rest}")
        });
    }
    if prefixes.calendar.eq_ignore_ascii_case("cal") {
        if let Some(rest) = matches_prefix(query, "calendar") {
            return Some(if rest.is_empty() {
                "cal".to_string()
            } else {
                format!("cal {rest}")
            });
        }
    }
    None
}

/// Applies a single-pass user alias expansion if any configured alias matches `query`.
pub fn expand_query_with_config(query: &str, config: &AppConfig) -> String {
    resolve_alias(query, &config.aliases).unwrap_or_else(|| query.to_string())
}

fn settings_item(subtitle: &str, score: i32) -> LauncherItem {
    LauncherItem {
        id: "settings:open".to_string(),
        category: LauncherCategory::Settings,
        title: "Communicore Settings".to_string(),
        subtitle: Some(subtitle.to_string()),
        icon: None,
        score,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::OpenSettings,
            payload: "aliases".to_string(),
        },
    }
}

pub struct RouterServices<'a> {
    pub app_cache: &'a AppCache,
    pub plugins: &'a PluginRegistry,
    pub currency: &'a CurrencyCache,
    pub emoji: &'a EmojiStore,
    pub clipboard: &'a ClipboardStore,
    pub bookmarks: &'a BookmarkCache,
    pub contacts: &'a ContactsCache,
    pub timers: &'a TimerManager,
    pub frecency: &'a FrecencyStore,
    pub config: &'a AppConfig,
}

/// Local-first command router following AGENTS.md Rule 1:
/// 0. Single-pass user alias expansion
/// 1. Currency & Math expressions -> instant synchronous evaluation
/// 2. Explicit prefixes (Settings, Emoji, Clipboard, Gemini, Plugins)
/// 3. General fuzzy query -> cached apps + whitelisted system controls (+ debounced `fd` files)
/// 4. Never invoke LLMs automatically on every keystroke.
pub fn route_local_query(raw_query: &str, svc: &RouterServices<'_>) -> SearchResponse {
    if raw_query.trim().is_empty() {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Empty,
            items: Vec::new(),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    let expanded = expand_query_with_config(raw_query, svc.config);
    let trimmed = expanded.trim();

    // 0b. Interactive Filesystem Browser (`/` or `~/` or `~`)
    if let Some(dir_items) = browse_directory(trimmed) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: dir_items,
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 1a. Inline currency conversion (instant, synchronous, cached rates)
    if let Some(fx_item) = svc.currency.evaluate(trimmed) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Math,
            items: vec![fx_item],
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 1b. Inline unit, timezone, & Unix epoch conversions (instant, synchronous)
    if let Some(conv_item) = try_convert(trimmed) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Math,
            items: vec![conv_item],
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 1c. Math / arithmetic (instant, synchronous)
    if let Some(math_item) = evaluate_math(trimmed) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Math,
            items: vec![math_item],
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 1d. Offline developer micro-tools (uuid, pass, b64, url, sha256, jwt, lorem)
    if let Some(dev_items) = try_devtool(trimmed) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: dev_items,
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 1e. Inline color converter (#hex, rgb, hsl) & Wayland eyedropper trigger
    if let Some(color_items) = try_color(trimmed) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: color_items,
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2a. Explicit Settings prefix (default `,`)
    if matches_prefix(&expanded, &svc.config.prefixes.settings).is_some() {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: vec![settings_item(
                "Manage Communicore aliases, hotkeys, prefixes, and integrations",
                980,
            )],
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2a2. Built-in Command Cheatsheet (`help` / `cheatsheet`)
    if trimmed.eq_ignore_ascii_case("help") || trimmed.eq_ignore_ascii_case("cheatsheet") {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: vec![LauncherItem {
                id: "ui:help".to_string(),
                category: LauncherCategory::System,
                title: "Command Cheatsheet & Shortcuts".to_string(),
                subtitle: Some(
                    "Browse all active prefixes, hotkeys, and examples (F1) · ↵ Open".to_string(),
                ),
                icon: None,
                score: 980,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "ui:open_help".to_string(),
                },
            }],
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2b. Explicit Emoji prefix (default `:`)
    if let Some(emoji_query) = matches_prefix(&expanded, &svc.config.prefixes.emoji) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: svc.emoji.search(emoji_query),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2c. Explicit Clipboard History prefix (default `cb`)
    if let Some(clip_query) = matches_prefix(&expanded, &svc.config.prefixes.clipboard) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: svc
                .clipboard
                .search_with_retention(clip_query, svc.config.clipboard.retention_days),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2c1. Full-Text File Content Search (`in <text>`)
    if let Some(content_q) = matches_prefix(&expanded, &svc.config.prefixes.content_search) {
        let trimmed_q = content_q.trim();
        let placeholder = if trimmed_q.len() < 2 {
            LauncherItem {
                id: "files:in:hint".to_string(),
                category: LauncherCategory::File,
                title: "Search Inside Files".to_string(),
                subtitle: Some("Type at least 2 characters after `in ` (uses ripgrep or grep)".to_string()),
                icon: None,
                score: 940,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "files:noop".to_string(),
                },
            }
        } else {
            LauncherItem {
                id: "files:in:searching".to_string(),
                category: LauncherCategory::File,
                title: format!("Searching inside files for \"{trimmed_q}\"…"),
                subtitle: Some("Scanning ~/ text files via ripgrep / grep".to_string()),
                icon: None,
                score: 940,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "files:noop".to_string(),
                },
            }
        };
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: vec![placeholder],
            file_search_active: trimmed_q.len() >= 2,
            plugin_search_active: false,
        };
    }

    // 2c1b. Offline Spell Check (`spell <word>`)
    if let Some(spell_q) = matches_prefix(&expanded, &svc.config.prefixes.spell) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: check_spelling(spell_q),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2c1c. Local Contacts (`ct <name/email/phone>`)
    if let Some(ct_q) = matches_prefix(&expanded, &svc.config.prefixes.contacts) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: svc.contacts.search(svc.config, ct_q),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2c1d. Quick Ghostty Terminal Command (`> <cmd>`)
    if let Some(term_q) = matches_prefix(&expanded, &svc.config.prefixes.terminal) {
        let cmd_text = term_q.trim();
        let item = if cmd_text.is_empty() {
            LauncherItem {
                id: "terminal:hint".to_string(),
                category: LauncherCategory::Terminal,
                title: "Run Command in Terminal".to_string(),
                subtitle: Some("Type `> <command>` (e.g. `> htop`, `> ls -la`) · ↵ Launch".to_string()),
                icon: None,
                score: 950,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "files:noop".to_string(),
                },
            }
        } else {
            LauncherItem {
                id: format!("terminal:run:{cmd_text}"),
                category: LauncherCategory::Terminal,
                title: format!("Run in Terminal: {cmd_text}"),
                subtitle: Some("Opens your preferred terminal running this command · ↵ Launch".to_string()),
                icon: None,
                score: 970,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: format!("terminal:run:{cmd_text}"),
                },
            }
        };
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: vec![item],
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2c2. Quick Notes prefix (default `n`)
    if let Some(note_query) = matches_prefix(&expanded, &svc.config.prefixes.notes) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: query_notes(svc.config, note_query),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2c3. Timers & Pomodoro prefix (default `tm`)
    if let Some(timer_query) = matches_prefix(&expanded, &svc.config.prefixes.timers) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: svc.timers.query(timer_query),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2c4. Local Browser Bookmarks prefix (default `bm`)
    if let Some(bm_query) = matches_prefix(&expanded, &svc.config.prefixes.bookmarks) {
        return SearchResponse {
            query: raw_query.to_string(),
            route: SearchRoute::Prefix,
            items: svc.bookmarks.search(bm_query),
            file_search_active: false,
            plugin_search_active: false,
        };
    }

    // 2d. Explicit Gemini prefix (default `?`, when Gemini plugin is enabled)
    if svc.config.enabled_plugins.gemini {
        if let Some(prompt_clean) = matches_prefix(&expanded, &svc.config.prefixes.gemini) {
            let title = if prompt_clean.is_empty() {
                "Ask Gemini...".to_string()
            } else {
                format!("Ask Gemini: {prompt_clean}")
            };
            return SearchResponse {
                query: raw_query.to_string(),
                route: SearchRoute::Prefix,
                items: vec![LauncherItem {
                    id: "ai:ask".to_string(),
                    category: LauncherCategory::Ai,
                    title,
                    subtitle: Some(
                        "Press Enter to stream response or route desktop intent".to_string(),
                    ),
                    icon: None,
                    score: 950,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::AiAsk,
                        payload: prompt_clean.to_string(),
                    },
                }],
                file_search_active: false,
                plugin_search_active: false,
            };
        }
    }

    // 2e. Modular plugin prefixes (honoring custom prefixes & opt-in enabledPlugins)
    if let Some(normalized_plugin) = route_plugin_query_with_enabled(
        &expanded,
        &svc.config.prefixes,
        &svc.config.enabled_plugins,
    ) {
        if let Some((plugin_items, async_active)) = svc.plugins.route_local(&normalized_plugin) {
            return SearchResponse {
                query: raw_query.to_string(),
                route: SearchRoute::Prefix,
                items: plugin_items,
                file_search_active: false,
                plugin_search_active: async_active,
            };
        }
    }

    // 2f. Web Search Bangs (`g rust`, `yt lofi`, `gh tauri`, etc.)
    if let Some((first_word, rest)) = trimmed.split_once(' ') {
        let rest_trimmed = rest.trim();
        if !rest_trimmed.is_empty() {
            if let Some(bang) = svc
                .config
                .web_bangs
                .iter()
                .find(|b| b.trigger.eq_ignore_ascii_case(first_word))
            {
                let url = build_bang_url(&bang.url_template, rest_trimmed);
                return SearchResponse {
                    query: raw_query.to_string(),
                    route: SearchRoute::Prefix,
                    items: vec![LauncherItem {
                        id: format!("bang:{}:{}", bang.trigger, rest_trimmed),
                        category: LauncherCategory::Bang,
                        title: format!("Search {} for \"{rest_trimmed}\"", bang.name),
                        subtitle: Some(format!("{} · ↵ Open in browser", bang.url_template)),
                        icon: None,
                        score: 960,
                        requires_confirm: None,
                        action: LauncherAction {
                            action_type: LauncherActionType::OpenUrl,
                            payload: url,
                        },
                    }],
                    file_search_active: false,
                    plugin_search_active: false,
                };
            }
        }
    }

    // 3. General fuzzy query (cached apps + whitelisted system controls + settings match)
    let mut items = svc.app_cache.search(trimmed, 12);
    items.extend(search_system_commands(trimmed));

    let lower = trimmed.to_lowercase();
    if "settings".starts_with(&lower)
        || "preferences".starts_with(&lower)
        || "aliases".starts_with(&lower)
        || "hotkeys".starts_with(&lower)
    {
        items.push(settings_item(
            "Manage Communicore aliases, hotkeys, prefixes, and integrations",
            910,
        ));
    }

    for item in &mut items {
        item.score += svc.frecency.boost_for(&item.id);
        item.score += svc.frecency.query_boost_for(&expanded, &item.id);
    }

    items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    items.truncate(16);

    SearchResponse {
        query: raw_query.to_string(),
        route: SearchRoute::General,
        items,
        file_search_active: trimmed.len() >= 2,
        plugin_search_active: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CommandAlias;

    #[test]
    fn custom_prefixes_normalize_for_plugins() {
        let prefixes = PrefixConfig {
            spotify: "m".into(),
            todoist_today: "today".into(),
            disney: "parks".into(),
            ..Default::default()
        };
        assert_eq!(route_plugin_query("m next", &prefixes).as_deref(), Some("sp next"));
        assert_eq!(route_plugin_query("today", &prefixes).as_deref(), Some("td"));
        assert_eq!(route_plugin_query("sp next", &prefixes), None);
        assert_eq!(route_plugin_query("epcot", &prefixes), None);
        assert_eq!(route_plugin_query("parks", &prefixes).as_deref(), Some("wdw"));
    }

    #[test]
    fn alias_expansion_and_phase8_routes_work() {
        let mut cfg = AppConfig::default();
        cfg.aliases.push(CommandAlias {
            id: "1".into(),
            alias: "dk".into(),
            target: "dark mode".into(),
            description: None,
        });
        let cache = AppCache::default();
        let plugins = PluginRegistry::new();
        let currency = CurrencyCache::default();
        let emoji = EmojiStore::default();
        let clipboard = ClipboardStore::default();
        let bookmarks = BookmarkCache::default();
        let contacts = ContactsCache::default();
        let timers = TimerManager::default();
        let frecency = FrecencyStore::default();
        let svc = RouterServices {
            app_cache: &cache,
            plugins: &plugins,
            currency: &currency,
            emoji: &emoji,
            clipboard: &clipboard,
            bookmarks: &bookmarks,
            contacts: &contacts,
            timers: &timers,
            frecency: &frecency,
            config: &cfg,
        };

        let res = route_local_query("dk", &svc);
        assert_eq!(res.route, SearchRoute::General);
        assert!(res.items.iter().any(|i| i.id == "system:dark_mode:on"));

        let fx_res = route_local_query("100 usd to eur", &svc);
        assert_eq!(fx_res.route, SearchRoute::Math);
        assert_eq!(fx_res.items[0].category, LauncherCategory::Currency);

        let emoji_res = route_local_query(":rocket", &svc);
        assert_eq!(emoji_res.route, SearchRoute::Prefix);
        assert_eq!(emoji_res.items[0].title, "🚀");

        let settings_res = route_local_query(",", &svc);
        assert_eq!(settings_res.route, SearchRoute::Prefix);
        assert_eq!(
            settings_res.items[0].action.action_type,
            LauncherActionType::OpenSettings
        );
    }

    #[test]
    fn disabled_plugins_are_skipped_by_router() {
        let prefixes = PrefixConfig::default();
        let enabled = EnabledPlugins::default();
        assert!(route_plugin_query_with_enabled("wdw epcot", &prefixes, &enabled).is_none());
        assert!(route_plugin_query_with_enabled("t Buy milk", &prefixes, &enabled).is_none());
        assert!(route_plugin_query_with_enabled("bw github", &prefixes, &enabled).is_none());
        assert!(route_plugin_query_with_enabled("fl DL123", &prefixes, &enabled).is_none());
        assert_eq!(
            route_plugin_query_with_enabled("sp next", &prefixes, &enabled).as_deref(),
            Some("sp next")
        );
        assert_eq!(
            route_plugin_query_with_enabled("wx Orlando", &prefixes, &enabled).as_deref(),
            Some("wx Orlando")
        );
    }
}
