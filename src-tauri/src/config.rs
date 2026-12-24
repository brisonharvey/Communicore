use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandAlias {
    pub id: String,
    pub alias: String,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebBang {
    pub id: String,
    pub trigger: String,
    pub name: String,
    pub url_template: String,
}

pub fn default_web_bangs() -> Vec<WebBang> {
    vec![
        WebBang {
            id: "bang:g".into(),
            trigger: "g".into(),
            name: "Google Search".into(),
            url_template: "https://www.google.com/search?q={query}".into(),
        },
        WebBang {
            id: "bang:yt".into(),
            trigger: "yt".into(),
            name: "YouTube".into(),
            url_template: "https://www.youtube.com/results?search_query={query}".into(),
        },
        WebBang {
            id: "bang:gh".into(),
            trigger: "gh".into(),
            name: "GitHub".into(),
            url_template: "https://github.com/search?q={query}".into(),
        },
        WebBang {
            id: "bang:w".into(),
            trigger: "w".into(),
            name: "Wikipedia".into(),
            url_template: "https://en.wikipedia.org/w/index.php?search={query}".into(),
        },
        WebBang {
            id: "bang:maps".into(),
            trigger: "maps".into(),
            name: "Google Maps".into(),
            url_template: "https://www.google.com/maps/search/{query}".into(),
        },
        WebBang {
            id: "bang:reddit".into(),
            trigger: "reddit".into(),
            name: "Reddit".into(),
            url_template: "https://www.reddit.com/search/?q={query}".into(),
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FallbackSearch {
    pub id: String,
    pub name: String,
    pub url_template: String,
}

pub fn default_fallback_searches() -> Vec<FallbackSearch> {
    vec![
        FallbackSearch {
            id: "fallback:google".into(),
            name: "Search Google".into(),
            url_template: "https://www.google.com/search?q={query}".into(),
        },
        FallbackSearch {
            id: "fallback:ddg".into(),
            name: "Search DuckDuckGo".into(),
            url_template: "https://duckduckgo.com/?q={query}".into(),
        },
        FallbackSearch {
            id: "fallback:wiki".into(),
            name: "Search Wikipedia".into(),
            url_template: "https://en.wikipedia.org/w/index.php?search={query}".into(),
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppHotkeys {
    #[serde(default = "default_open_settings")]
    pub open_settings: String,
    #[serde(default = "default_ask_gemini")]
    pub ask_gemini: String,
    #[serde(default = "default_copy_response")]
    pub copy_response: String,
    #[serde(default = "default_secondary_action")]
    pub secondary_action: String,
    #[serde(default = "default_open_in_ghostty")]
    pub open_in_ghostty: String,
    #[serde(default = "default_totp_action")]
    pub totp_action: String,
    #[serde(default = "default_clear_query")]
    pub clear_query: String,
    #[serde(default = "default_pin_item")]
    pub pin_item: String,
    #[serde(default = "default_delete_item")]
    pub delete_item: String,
    #[serde(default = "default_file_actions")]
    pub file_actions: String,
    #[serde(default = "default_quick_preview")]
    pub quick_preview: String,
    #[serde(default = "default_stage_file")]
    pub stage_file: String,
    #[serde(default = "default_merge_clipboard")]
    pub merge_clipboard: String,
}

fn default_open_settings() -> String {
    "Ctrl+,".to_string()
}
fn default_ask_gemini() -> String {
    "Tab".to_string()
}
fn default_copy_response() -> String {
    "Ctrl+C".to_string()
}
fn default_secondary_action() -> String {
    "Ctrl+Enter".to_string()
}
fn default_open_in_ghostty() -> String {
    "Alt+G".to_string()
}
fn default_totp_action() -> String {
    "Alt+Enter".to_string()
}
fn default_clear_query() -> String {
    "Ctrl+L".to_string()
}
fn default_pin_item() -> String {
    "Ctrl+P".to_string()
}
fn default_delete_item() -> String {
    "Ctrl+Backspace".to_string()
}
fn default_file_actions() -> String {
    "Ctrl+K".to_string()
}
fn default_quick_preview() -> String {
    "Alt+P".to_string()
}
fn default_stage_file() -> String {
    "Alt+B".to_string()
}
fn default_merge_clipboard() -> String {
    "Ctrl+M".to_string()
}

impl Default for AppHotkeys {
    fn default() -> Self {
        Self {
            open_settings: default_open_settings(),
            ask_gemini: default_ask_gemini(),
            copy_response: default_copy_response(),
            secondary_action: default_secondary_action(),
            open_in_ghostty: default_open_in_ghostty(),
            totp_action: default_totp_action(),
            clear_query: default_clear_query(),
            pin_item: default_pin_item(),
            delete_item: default_delete_item(),
            file_actions: default_file_actions(),
            quick_preview: default_quick_preview(),
            stage_file: default_stage_file(),
            merge_clipboard: default_merge_clipboard(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefixConfig {
    #[serde(default = "default_prefix_gemini")]
    pub gemini: String,
    #[serde(default = "default_prefix_todoist_add")]
    pub todoist_add: String,
    #[serde(default = "default_prefix_todoist_today")]
    pub todoist_today: String,
    #[serde(default = "default_prefix_spotify")]
    pub spotify: String,
    #[serde(default = "default_prefix_emoji")]
    pub emoji: String,
    #[serde(default = "default_prefix_clipboard")]
    pub clipboard: String,
    #[serde(default = "default_prefix_bitwarden")]
    pub bitwarden: String,
    #[serde(default = "default_prefix_flights")]
    pub flights: String,
    #[serde(default = "default_prefix_disney")]
    pub disney: String,
    #[serde(default = "default_prefix_notes")]
    pub notes: String,
    #[serde(default = "default_prefix_timers")]
    pub timers: String,
    #[serde(default = "default_prefix_audio")]
    pub audio: String,
    #[serde(default = "default_prefix_mic")]
    pub mic: String,
    #[serde(default = "default_prefix_weather")]
    pub weather: String,
    #[serde(default = "default_prefix_dictionary")]
    pub dictionary: String,
    #[serde(default = "default_prefix_bookmarks")]
    pub bookmarks: String,
    #[serde(default = "default_prefix_calendar")]
    pub calendar: String,
    #[serde(default = "default_prefix_content_search")]
    pub content_search: String,
    #[serde(default = "default_prefix_spell")]
    pub spell: String,
    #[serde(default = "default_prefix_contacts")]
    pub contacts: String,
    #[serde(default = "default_prefix_terminal")]
    pub terminal: String,
    #[serde(default = "default_prefix_settings")]
    pub settings: String,
}

fn default_prefix_gemini() -> String {
    "?".to_string()
}
fn default_prefix_todoist_add() -> String {
    "t".to_string()
}
fn default_prefix_todoist_today() -> String {
    "td".to_string()
}
fn default_prefix_spotify() -> String {
    "sp".to_string()
}
fn default_prefix_emoji() -> String {
    ":".to_string()
}
fn default_prefix_clipboard() -> String {
    "cb".to_string()
}
fn default_prefix_bitwarden() -> String {
    "bw".to_string()
}
fn default_prefix_flights() -> String {
    "fl".to_string()
}
fn default_prefix_disney() -> String {
    "wdw".to_string()
}
fn default_prefix_notes() -> String {
    "n".to_string()
}
fn default_prefix_timers() -> String {
    "tm".to_string()
}
fn default_prefix_audio() -> String {
    "audio".to_string()
}
fn default_prefix_mic() -> String {
    "mic".to_string()
}
fn default_prefix_weather() -> String {
    "wx".to_string()
}
fn default_prefix_dictionary() -> String {
    "def".to_string()
}
fn default_prefix_bookmarks() -> String {
    "bm".to_string()
}
fn default_prefix_calendar() -> String {
    "cal".to_string()
}
fn default_prefix_content_search() -> String {
    "in".to_string()
}
fn default_prefix_spell() -> String {
    "spell".to_string()
}
fn default_prefix_contacts() -> String {
    "ct".to_string()
}
fn default_prefix_terminal() -> String {
    ">".to_string()
}
fn default_prefix_settings() -> String {
    ",".to_string()
}

impl Default for PrefixConfig {
    fn default() -> Self {
        Self {
            gemini: default_prefix_gemini(),
            todoist_add: default_prefix_todoist_add(),
            todoist_today: default_prefix_todoist_today(),
            spotify: default_prefix_spotify(),
            emoji: default_prefix_emoji(),
            clipboard: default_prefix_clipboard(),
            bitwarden: default_prefix_bitwarden(),
            flights: default_prefix_flights(),
            disney: default_prefix_disney(),
            notes: default_prefix_notes(),
            timers: default_prefix_timers(),
            audio: default_prefix_audio(),
            mic: default_prefix_mic(),
            weather: default_prefix_weather(),
            dictionary: default_prefix_dictionary(),
            bookmarks: default_prefix_bookmarks(),
            calendar: default_prefix_calendar(),
            content_search: default_prefix_content_search(),
            spell: default_prefix_spell(),
            contacts: default_prefix_contacts(),
            terminal: default_prefix_terminal(),
            settings: default_prefix_settings(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardPrefs {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_max_clipboard_items")]
    pub max_items: usize,
    #[serde(default = "default_true")]
    pub ignore_sensitive: bool,
    /// 0 = Forever; otherwise prune non-pinned entries older than N days (1, 7, 30).
    #[serde(default)]
    pub retention_days: u32,
}

fn default_true() -> bool {
    true
}
fn default_max_clipboard_items() -> usize {
    100
}

impl Default for ClipboardPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            max_items: default_max_clipboard_items(),
            ignore_sensitive: true,
            retention_days: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContactsSource {
    #[default]
    Auto,
    Evolution,
    Thunderbird,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FlightProvider {
    #[default]
    Airlabs,
    Flightaware,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    #[default]
    BeaconOfMagic,
    Epcot82,
    Monorail,
    TronGrid,
    HauntedMansion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MonorailStripe {
    #[default]
    Coral,
    Lime,
    Teal,
    Gold,
    Blue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WeatherUnit {
    #[default]
    Fahrenheit,
    Celsius,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PreferredTerminal {
    #[default]
    Auto,
    Ghostty,
    GnomeTerminal,
    Kgx,
    Kitty,
    Alacritty,
    Wezterm,
    XTerminalEmulator,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnabledPlugins {
    #[serde(default = "default_true")]
    pub spotify: bool,
    #[serde(default = "default_true")]
    pub weather: bool,
    #[serde(default = "default_true")]
    pub dictionary: bool,
    #[serde(default)]
    pub gemini: bool,
    #[serde(default)]
    pub todoist: bool,
    #[serde(default)]
    pub bitwarden: bool,
    #[serde(default)]
    pub flights: bool,
    #[serde(default)]
    pub disney: bool,
}

impl Default for EnabledPlugins {
    fn default() -> Self {
        Self {
            spotify: true,
            weather: true,
            dictionary: true,
            gemini: false,
            todoist: false,
            bitwarden: false,
            flights: false,
            disney: false,
        }
    }
}

fn default_notes_path() -> String {
    "~/Notes/inbox.md".to_string()
}

fn default_gemini_model() -> String {
    "gemini-flash-latest".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default)]
    pub aliases: Vec<CommandAlias>,
    #[serde(default = "default_web_bangs")]
    pub web_bangs: Vec<WebBang>,
    #[serde(default = "default_fallback_searches")]
    pub fallback_searches: Vec<FallbackSearch>,
    #[serde(default)]
    pub hotkeys: AppHotkeys,
    #[serde(default)]
    pub prefixes: PrefixConfig,
    #[serde(default)]
    pub clipboard: ClipboardPrefs,
    #[serde(default = "default_notes_path")]
    pub notes_path: String,
    #[serde(default = "default_true")]
    pub notes_timestamped: bool,
    #[serde(default)]
    pub weather_city: String,
    #[serde(default)]
    pub weather_unit: WeatherUnit,
    #[serde(default)]
    pub theme: ThemePreset,
    #[serde(default)]
    pub monorail_stripe: MonorailStripe,
    #[serde(default)]
    pub time_of_day_atmosphere: bool,
    #[serde(default = "default_true")]
    pub show_zero_query_home: bool,
    #[serde(default)]
    pub calendar_ics_path: String,
    #[serde(default)]
    pub contacts_source: ContactsSource,
    #[serde(default)]
    pub contacts_custom_path: String,
    #[serde(default)]
    pub flight_provider: FlightProvider,
    #[serde(default = "default_gemini_model")]
    pub gemini_model: String,
    #[serde(default)]
    pub preferred_terminal: PreferredTerminal,
    #[serde(default)]
    pub enabled_plugins: EnabledPlugins,
    #[serde(default)]
    pub onboarding_completed: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            aliases: Vec::new(),
            web_bangs: default_web_bangs(),
            fallback_searches: default_fallback_searches(),
            hotkeys: AppHotkeys::default(),
            prefixes: PrefixConfig::default(),
            clipboard: ClipboardPrefs::default(),
            notes_path: default_notes_path(),
            notes_timestamped: true,
            weather_city: String::new(),
            weather_unit: WeatherUnit::default(),
            theme: ThemePreset::default(),
            monorail_stripe: MonorailStripe::default(),
            time_of_day_atmosphere: false,
            show_zero_query_home: true,
            calendar_ics_path: String::new(),
            contacts_source: ContactsSource::default(),
            contacts_custom_path: String::new(),
            flight_provider: FlightProvider::default(),
            gemini_model: default_gemini_model(),
            preferred_terminal: PreferredTerminal::default(),
            enabled_plugins: EnabledPlugins::default(),
            onboarding_completed: false,
        }
    }
}

impl AppConfig {
    /// Normalizes and validates user-provided configuration before persisting.
    pub fn sanitize(mut self) -> Self {
        let defaults = Self::default();

        self.aliases = self
            .aliases
            .into_iter()
            .filter_map(|mut item| {
                item.alias = item.alias.trim().to_string();
                item.target = item.target.trim().to_string();
                item.description = item
                    .description
                    .map(|d| d.trim().to_string())
                    .filter(|d| !d.is_empty());
                if item.alias.is_empty() || item.target.is_empty() {
                    return None;
                }
                if item.id.trim().is_empty() {
                    item.id = format!("alias:{}", item.alias.to_lowercase());
                }
                Some(item)
            })
            .collect();

        let mut seen_bang_triggers = std::collections::HashSet::new();
        self.web_bangs = self
            .web_bangs
            .into_iter()
            .filter_map(|mut bang| {
                bang.trigger = bang.trigger.trim().to_ascii_lowercase();
                bang.name = bang.name.trim().to_string();
                bang.url_template = bang.url_template.trim().to_string();
                let valid_scheme = bang.url_template.starts_with("https://")
                    || bang.url_template.starts_with("http://");
                let has_bad_chars = bang
                    .url_template
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace());
                if bang.trigger.is_empty()
                    || bang.trigger.chars().any(char::is_whitespace)
                    || bang.name.is_empty()
                    || !valid_scheme
                    || has_bad_chars
                    || !seen_bang_triggers.insert(bang.trigger.clone())
                {
                    return None;
                }
                if bang.id.trim().is_empty() {
                    bang.id = format!("bang:{}", bang.trigger);
                }
                Some(bang)
            })
            .collect();

        self.fallback_searches = self
            .fallback_searches
            .into_iter()
            .filter_map(|mut fb| {
                fb.name = fb.name.trim().to_string();
                fb.url_template = fb.url_template.trim().to_string();
                let valid_scheme = fb.url_template.starts_with("https://")
                    || fb.url_template.starts_with("http://");
                let has_bad_chars = fb
                    .url_template
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace());
                if fb.name.is_empty() || !valid_scheme || has_bad_chars {
                    return None;
                }
                if fb.id.trim().is_empty() {
                    fb.id = format!("fallback:{}", fb.name.to_lowercase().replace(' ', "-"));
                }
                Some(fb)
            })
            .take(5)
            .collect();

        sanitize_non_empty(&mut self.hotkeys.open_settings, &defaults.hotkeys.open_settings);
        sanitize_non_empty(&mut self.hotkeys.ask_gemini, &defaults.hotkeys.ask_gemini);
        sanitize_non_empty(&mut self.hotkeys.copy_response, &defaults.hotkeys.copy_response);
        sanitize_non_empty(
            &mut self.hotkeys.secondary_action,
            &defaults.hotkeys.secondary_action,
        );
        sanitize_non_empty(
            &mut self.hotkeys.open_in_ghostty,
            &defaults.hotkeys.open_in_ghostty,
        );
        sanitize_non_empty(&mut self.hotkeys.totp_action, &defaults.hotkeys.totp_action);
        sanitize_non_empty(&mut self.hotkeys.clear_query, &defaults.hotkeys.clear_query);
        sanitize_non_empty(&mut self.hotkeys.pin_item, &defaults.hotkeys.pin_item);
        sanitize_non_empty(&mut self.hotkeys.delete_item, &defaults.hotkeys.delete_item);
        sanitize_non_empty(&mut self.hotkeys.file_actions, &defaults.hotkeys.file_actions);
        sanitize_non_empty(&mut self.hotkeys.quick_preview, &defaults.hotkeys.quick_preview);
        sanitize_non_empty(&mut self.hotkeys.stage_file, &defaults.hotkeys.stage_file);
        sanitize_non_empty(&mut self.hotkeys.merge_clipboard, &defaults.hotkeys.merge_clipboard);

        sanitize_prefix(&mut self.prefixes.gemini, &defaults.prefixes.gemini);
        sanitize_prefix(&mut self.prefixes.todoist_add, &defaults.prefixes.todoist_add);
        sanitize_prefix(&mut self.prefixes.todoist_today, &defaults.prefixes.todoist_today);
        sanitize_prefix(&mut self.prefixes.spotify, &defaults.prefixes.spotify);
        sanitize_prefix(&mut self.prefixes.emoji, &defaults.prefixes.emoji);
        sanitize_prefix(&mut self.prefixes.clipboard, &defaults.prefixes.clipboard);
        sanitize_prefix(&mut self.prefixes.bitwarden, &defaults.prefixes.bitwarden);
        sanitize_prefix(&mut self.prefixes.flights, &defaults.prefixes.flights);
        sanitize_prefix(&mut self.prefixes.disney, &defaults.prefixes.disney);
        sanitize_prefix(&mut self.prefixes.notes, &defaults.prefixes.notes);
        sanitize_prefix(&mut self.prefixes.timers, &defaults.prefixes.timers);
        sanitize_prefix(&mut self.prefixes.audio, &defaults.prefixes.audio);
        sanitize_prefix(&mut self.prefixes.mic, &defaults.prefixes.mic);
        sanitize_prefix(&mut self.prefixes.weather, &defaults.prefixes.weather);
        sanitize_prefix(&mut self.prefixes.dictionary, &defaults.prefixes.dictionary);
        sanitize_prefix(&mut self.prefixes.bookmarks, &defaults.prefixes.bookmarks);
        sanitize_prefix(&mut self.prefixes.calendar, &defaults.prefixes.calendar);
        sanitize_prefix(&mut self.prefixes.content_search, &defaults.prefixes.content_search);
        sanitize_prefix(&mut self.prefixes.spell, &defaults.prefixes.spell);
        sanitize_prefix(&mut self.prefixes.contacts, &defaults.prefixes.contacts);
        sanitize_prefix(&mut self.prefixes.terminal, &defaults.prefixes.terminal);
        sanitize_prefix(&mut self.prefixes.settings, &defaults.prefixes.settings);

        self.clipboard.max_items = self.clipboard.max_items.clamp(10, 500);
        self.clipboard.retention_days = match self.clipboard.retention_days {
            0 | 1 | 7 | 30 => self.clipboard.retention_days,
            other => other.min(365),
        };
        sanitize_non_empty(&mut self.notes_path, &defaults.notes_path);
        self.weather_city = self.weather_city.trim().to_string();
        self.calendar_ics_path = self.calendar_ics_path.trim().to_string();
        self.contacts_custom_path = self.contacts_custom_path.trim().to_string();
        sanitize_model_name(&mut self.gemini_model, &defaults.gemini_model);

        self
    }
}

pub fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push_str("%20"),
            b => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

pub fn build_bang_url(template: &str, query: &str) -> String {
    let encoded = percent_encode_query(query.trim());
    if template.contains("{query}") {
        template.replace("{query}", &encoded)
    } else if template.contains("%s") {
        template.replace("%s", &encoded)
    } else {
        format!("{template}{encoded}")
    }
}

fn sanitize_non_empty(field: &mut String, fallback: &str) {
    let trimmed = field.trim();
    if trimmed.is_empty() {
        *field = fallback.to_string();
    } else if trimmed.len() != field.len() {
        *field = trimmed.to_string();
    }
}

pub fn is_valid_gemini_model_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn sanitize_model_name(field: &mut String, fallback: &str) {
    let trimmed = field.trim();
    if is_valid_gemini_model_name(trimmed) {
        if trimmed.len() != field.len() {
            *field = trimmed.to_string();
        }
    } else {
        *field = fallback.to_string();
    }
}

fn sanitize_prefix(field: &mut String, fallback: &str) {
    let trimmed = field.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) || trimmed.len() > 12 {
        *field = fallback.to_string();
    } else if trimmed.len() != field.len() {
        *field = trimmed.to_string();
    }
}

/// Expands a user alias (single-pass, case-insensitive) into its target command.
/// Supports both exact aliases (`"dk"` -> `"dark mode"`) and argument-forwarding
/// aliases (`"w off"` -> `"wifi off"` when alias `"w"` targets `"wifi"`).
pub fn resolve_alias(query: &str, aliases: &[CommandAlias]) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || aliases.is_empty() {
        return None;
    }

    let lower = trimmed.to_lowercase();

    // 1. Exact alias match
    for item in aliases {
        if item.alias.to_lowercase() == lower {
            return Some(item.target.clone());
        }
    }

    // 2. Prefix alias match (`<alias> <rest>`)
    if let Some((first_word, rest)) = trimmed.split_once(char::is_whitespace) {
        let first_lower = first_word.to_lowercase();
        let rest_trimmed = rest.trim_start();
        for item in aliases {
            if item.alias.to_lowercase() == first_lower {
                if rest_trimmed.is_empty() {
                    return Some(item.target.clone());
                }
                if item.target.ends_with(' ') {
                    return Some(format!("{}{}", item.target, rest_trimmed));
                }
                return Some(format!("{} {}", item.target, rest_trimmed));
            }
        }
    }

    None
}

pub fn config_file_path() -> Result<PathBuf, String> {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(xdg).join("communicore").join("config.json"));
    }
    let home = env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| "Neither XDG_CONFIG_HOME nor HOME is set.".to_string())?;
    Ok(PathBuf::from(home)
        .join(".config")
        .join("communicore")
        .join("config.json"))
}

pub fn load_config_from(path: &Path) -> AppConfig {
    let Ok(raw) = fs::read_to_string(path) else {
        return AppConfig::default();
    };
    match serde_json::from_str::<AppConfig>(&raw) {
        Ok(mut cfg) => {
            // Smooth migration for existing pre-1.0 users upgrading from v0.6:
            // preserve previously active plugins and skip forced first-run wizard.
            if !raw.contains("\"onboardingCompleted\"") {
                cfg.onboarding_completed = true;
            }
            if !raw.contains("\"enabledPlugins\"") {
                cfg.enabled_plugins = EnabledPlugins {
                    spotify: true,
                    weather: true,
                    dictionary: true,
                    gemini: true,
                    todoist: true,
                    bitwarden: true,
                    flights: true,
                    disney: true,
                };
            }
            cfg.sanitize()
        }
        Err(err) => {
            let bak = path.with_extension("json.bak");
            let _ = fs::copy(path, &bak);
            eprintln!(
                "communicore: invalid config JSON at {} ({err}); backed up to {}",
                path.display(),
                bak.display()
            );
            AppConfig::default()
        }
    }
}

pub fn save_config_to(path: &Path, config: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create config directory: {err}"))?;
    }

    let json = serde_json::to_string_pretty(config)
        .map_err(|err| format!("Failed to serialize config: {err}"))?;

    let tmp_path = path.with_extension("json.tmp");
    {
        let mut file = fs::File::create(&tmp_path)
            .map_err(|err| format!("Failed to create temporary config file: {err}"))?;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
        file.write_all(json.as_bytes())
            .map_err(|err| format!("Failed to write config file: {err}"))?;
        file.sync_all()
            .map_err(|err| format!("Failed to flush config file: {err}"))?;
    }

    fs::rename(&tmp_path, path).map_err(|err| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed to replace config file: {err}")
    })?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    Ok(())
}

#[derive(Clone)]
pub struct ConfigState {
    inner: Arc<RwLock<AppConfig>>,
}

impl ConfigState {
    pub fn load_or_default() -> Self {
        let cfg = config_file_path()
            .map(|p| load_config_from(&p))
            .unwrap_or_default();
        Self {
            inner: Arc::new(RwLock::new(cfg)),
        }
    }

    pub fn snapshot(&self) -> AppConfig {
        self.inner
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn update(&self, next: AppConfig) -> Result<AppConfig, String> {
        let sanitized = next.sanitize();
        let path = config_file_path()?;
        save_config_to(&path, &sanitized)?;
        if let Ok(mut guard) = self.inner.write() {
            *guard = sanitized.clone();
        }
        Ok(sanitized)
    }

    pub fn reset(&self) -> Result<AppConfig, String> {
        self.update(AppConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_exact_and_prefix_aliases() {
        let aliases = vec![
            CommandAlias {
                id: "1".into(),
                alias: "dk".into(),
                target: "dark mode".into(),
                description: None,
            },
            CommandAlias {
                id: "2".into(),
                alias: "w".into(),
                target: "wifi".into(),
                description: Some("Wi-Fi shortcut".into()),
            },
        ];

        assert_eq!(resolve_alias("dk", &aliases).as_deref(), Some("dark mode"));
        assert_eq!(resolve_alias("DK", &aliases).as_deref(), Some("dark mode"));
        assert_eq!(resolve_alias("w off", &aliases).as_deref(), Some("wifi off"));
        assert_eq!(resolve_alias("firefox", &aliases), None);
    }

    #[test]
    fn sanitizes_invalid_fields_and_clamps_limits() {
        let mut cfg = AppConfig::default();
        cfg.clipboard.max_items = 9999;
        cfg.prefixes.emoji = "bad space".into();
        cfg.hotkeys.open_settings = "   ".into();
        cfg.aliases.push(CommandAlias {
            id: "".into(),
            alias: "  g ".into(),
            target: " ghostty ".into(),
            description: Some(" ".into()),
        });
        cfg.aliases.push(CommandAlias {
            id: "empty".into(),
            alias: " ".into(),
            target: "ignored".into(),
            description: None,
        });

        let clean = cfg.sanitize();
        assert_eq!(clean.clipboard.max_items, 500);
        assert_eq!(clean.prefixes.emoji, ":");
        assert_eq!(clean.hotkeys.open_settings, "Ctrl+,");
        assert_eq!(clean.aliases.len(), 1);
        assert_eq!(clean.aliases[0].alias, "g");
        assert_eq!(clean.aliases[0].target, "ghostty");
        assert_eq!(clean.aliases[0].description, None);
    }

    #[test]
    fn deserializes_partial_json_with_defaults() {
        let partial = r#"{"geminiModel":"gemini-flash-latest"}"#;
        let parsed: AppConfig = serde_json::from_str(partial).unwrap();
        assert_eq!(parsed.gemini_model, "gemini-flash-latest");
        assert_eq!(parsed.hotkeys.open_settings, "Ctrl+,");
        assert_eq!(parsed.prefixes.flights, "fl");
        assert_eq!(parsed.flight_provider, FlightProvider::Airlabs);
    }
}
