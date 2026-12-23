use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherCategory {
    App,
    File,
    Math,
    Currency,
    Convert,
    Devtool,
    Bang,
    Emoji,
    Clipboard,
    Bookmark,
    Calendar,
    Note,
    Timer,
    Audio,
    Color,
    System,
    Todoist,
    Spotify,
    Bitwarden,
    Flight,
    Disney,
    Weather,
    Dictionary,
    Contact,
    Spell,
    Terminal,
    Settings,
    Ai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherActionType {
    Execute,
    Copy,
    CopySensitive,
    OpenPath,
    RevealPath,
    OpenInTerminal,
    OpenUrl,
    PickColor,
    TakeScreenshot,
    OpenSettings,
    AiAsk,
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherAction {
    #[serde(rename = "type")]
    pub action_type: LauncherActionType,
    pub payload: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherItem {
    pub id: String,
    pub category: LauncherCategory,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub score: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_confirm: Option<bool>,
    pub action: LauncherAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchRoute {
    Empty,
    Math,
    Prefix,
    General,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub query: String,
    pub route: SearchRoute,
    pub items: Vec<LauncherItem>,
    pub file_search_active: bool,
    pub plugin_search_active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteOutcome {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub keep_open: bool,
    pub refresh_query: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_secret: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretStatuses {
    pub gemini: bool,
    pub todoist: bool,
    pub airlabs: bool,
    pub flightaware: bool,
    pub calendar_ics: bool,
}
