pub mod bitwarden;
pub mod dictionary;
pub mod disney;
pub mod flights;
pub mod spotify;
pub mod todoist;
pub mod weather;

use crate::commands::calendar::{CalendarCache, CalendarPlugin};
use crate::commands::clipboard::ClipboardStore;
use crate::config::ConfigState;
use crate::types::LauncherItem;
use disney::DisneyCache;
use flights::FlightStore;
use serde::Serialize;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use weather::WeatherCache;

pub type PluginFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginExecutionResult {
    pub message: String,
    pub keep_open: bool,
    pub refresh_query: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_secret: Option<String>,
}

impl PluginExecutionResult {
    pub fn done(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            keep_open: false,
            refresh_query: false,
            missing_secret: None,
        }
    }

    pub fn keep_open_and_refresh(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            keep_open: true,
            refresh_query: true,
            missing_secret: None,
        }
    }

    pub fn needs_secret(secret: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            keep_open: true,
            refresh_query: false,
            missing_secret: Some(secret.into()),
        }
    }
}

pub trait Plugin: Send + Sync {
    /// Unique identifier for the plugin (e.g. `"todoist"`, `"spotify"`, `"bitwarden"`).
    fn name(&self) -> &'static str;

    /// Returns true if this plugin owns the raw user query.
    fn matches_query(&self, query: &str) -> bool;

    /// Returns true if an async query should follow the instant local response.
    fn supports_async_query(&self, query: &str) -> bool;

    /// Zero-latency local items returned synchronously on every keystroke.
    fn query_local(&self, query: &str) -> Vec<LauncherItem>;

    /// Async live items (e.g. today's Todoist tasks, Spotify metadata, Bitwarden search).
    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>>;

    /// Executes a plugin action payload (always prefixed with `<name>:`).
    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>>;

    /// Executes a normalized intent routed from Gemini function calling.
    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>>;
}

#[derive(Clone)]
pub struct PluginRegistry {
    plugins: Arc<Vec<Arc<dyn Plugin>>>,
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self::with_services(
            ClipboardStore::default(),
            FlightStore::default(),
            WeatherCache::default(),
            DisneyCache::default(),
            CalendarCache::default(),
            ConfigState::load_or_default(),
        )
    }

    pub fn with_services(
        clipboard: ClipboardStore,
        flights: FlightStore,
        weather_cache: WeatherCache,
        disney_cache: DisneyCache,
        calendar_cache: CalendarCache,
        config: ConfigState,
    ) -> Self {
        let plugins: Vec<Arc<dyn Plugin>> = vec![
            Arc::new(todoist::TodoistPlugin::new()),
            Arc::new(spotify::SpotifyPlugin::new()),
            Arc::new(bitwarden::BitwardenPlugin::new(clipboard)),
            Arc::new(flights::FlightPlugin::new(flights, config.clone())),
            Arc::new(crate::commands::audio::AudioPlugin::new()),
            Arc::new(weather::WeatherPlugin::new(weather_cache, config.clone())),
            Arc::new(dictionary::DictionaryPlugin::new()),
            Arc::new(disney::DisneyPlugin::new(disney_cache)),
            Arc::new(CalendarPlugin::new(calendar_cache, config)),
        ];
        Self {
            plugins: Arc::new(plugins),
        }
    }

    pub fn find_for_query(&self, query: &str) -> Option<Arc<dyn Plugin>> {
        self.plugins
            .iter()
            .find(|p| p.matches_query(query))
            .cloned()
    }

    pub fn find_by_name(&self, name: &str) -> Option<Arc<dyn Plugin>> {
        let lower = name.trim().to_ascii_lowercase();
        self.plugins.iter().find(|p| p.name() == lower).cloned()
    }

    /// Routes a prefix query synchronously if any plugin matches.
    /// Returns `Some((items, needs_async_refresh))`.
    pub fn route_local(&self, query: &str) -> Option<(Vec<LauncherItem>, bool)> {
        let plugin = self.find_for_query(query)?;
        let items = plugin.query_local(query);
        let async_active = plugin.supports_async_query(query);
        Some((items, async_active))
    }

    pub async fn query_async(&self, query: &str) -> Result<Vec<LauncherItem>, String> {
        let Some(plugin) = self.find_for_query(query) else {
            return Ok(Vec::new());
        };
        if !plugin.supports_async_query(query) {
            return Ok(plugin.query_local(query));
        }
        plugin.query_async(query).await
    }

    pub async fn execute(&self, payload: &str) -> Result<PluginExecutionResult, String> {
        let Some((plugin_name, _rest)) = payload.split_once(':') else {
            return Err(format!("Malformed plugin payload: {payload}"));
        };
        let plugin = self
            .find_by_name(plugin_name)
            .ok_or_else(|| format!("Unknown plugin: {plugin_name}"))?;
        plugin.execute(payload).await
    }

    pub async fn execute_intent(
        &self,
        plugin_name: &str,
        command: &str,
    ) -> Result<PluginExecutionResult, String> {
        let plugin = self
            .find_by_name(plugin_name)
            .ok_or_else(|| format!("Unknown plugin: {plugin_name}"))?;
        plugin.execute_intent(command).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_all_registered_plugin_prefixes() {
        let reg = PluginRegistry::new();

        let (t_items, t_async) = reg.route_local("t Buy groceries").expect("todoist match");
        assert!(!t_async);
        assert_eq!(t_items.len(), 1);
        assert!(t_items[0].action.payload.starts_with("todoist:add:"));

        let (_td_items, td_async) = reg.route_local("td").expect("todoist today match");
        assert!(td_async);

        let (sp_items, sp_async) = reg.route_local("sp").expect("spotify match");
        assert!(sp_async);
        assert!(!sp_items.is_empty());

        let (_bw_items, bw_async) = reg.route_local("bw github").expect("bitwarden match");
        assert!(bw_async);

        let (fl_items, _) = reg.route_local("fl DL123").expect("flight match");
        assert!(fl_items[0].title.contains("Delta Air Lines"));

        assert!(reg.route_local("firefox").is_none());
    }
}
