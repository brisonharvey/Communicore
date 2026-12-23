use crate::commands::system::{execute_system_action, PowerCmd, SystemAction};
use crate::config::is_valid_gemini_model_name;
use crate::plugins::PluginRegistry;
use crate::security::secrets;
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use futures_util::StreamExt;
use serde::Serialize;
use serde_json::{json, Value};
use std::env;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};

pub const GEMINI_EVENT: &str = "communicore://gemini-event";
const DEFAULT_GEMINI_MODEL: &str = "gemini-flash-latest";
const FALLBACK_GEMINI_MODEL: &str = "gemini-2.5-flash";

fn gemini_http_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    match CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(90))
            .build()
            .map_err(|err| format!("Failed to initialize HTTP client: {err}"))
    }) {
        Ok(client) => Ok(client),
        Err(err) => Err(err.clone()),
    }
}

#[derive(Default)]
pub struct GeminiState {
    next_id: AtomicU64,
    active: Mutex<Option<(u64, JoinHandle<()>)>>,
}

impl GeminiState {
    pub fn next_request_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn set_active(&self, request_id: u64, handle: JoinHandle<()>) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some((_prev_id, prev_handle)) = guard.replace((request_id, handle)) {
                prev_handle.abort();
            }
        }
    }

    pub fn cancel_active(&self) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some((_id, handle)) = guard.take() {
                handle.abort();
            }
        }
    }

    pub fn clear_if_matches(&self, request_id: u64) {
        if let Ok(mut guard) = self.active.lock() {
            if guard.as_ref().map(|(id, _)| *id) == Some(request_id) {
                *guard = None;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeminiIntent {
    System(SystemAction),
    Plugin { plugin: String, command: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GeminiStreamEvent {
    Start {
        #[serde(rename = "requestId")]
        request_id: u64,
        prompt: String,
        model: String,
    },
    Chunk {
        #[serde(rename = "requestId")]
        request_id: u64,
        text: String,
    },
    ActionExecuted {
        #[serde(rename = "requestId")]
        request_id: u64,
        title: String,
        message: String,
    },
    ConfirmRequired {
        #[serde(rename = "requestId")]
        request_id: u64,
        item: LauncherItem,
    },
    PluginIntent {
        #[serde(rename = "requestId")]
        request_id: u64,
        plugin: String,
        command: String,
        message: String,
    },
    Done {
        #[serde(rename = "requestId")]
        request_id: u64,
    },
    Error {
        #[serde(rename = "requestId")]
        request_id: u64,
        message: String,
        #[serde(rename = "missingKey")]
        missing_key: bool,
    },
}

fn emit_event(app: &AppHandle, event: GeminiStreamEvent) {
    let _ = app.emit(GEMINI_EVENT, event);
}

fn candidate_models(configured_model: Option<&str>) -> Vec<String> {
    if let Ok(pinned) = env::var("COMMUNICORE_GEMINI_MODEL") {
        let trimmed = pinned.trim();
        if is_valid_gemini_model_name(trimmed) {
            return vec![trimmed.to_string()];
        }
    }
    let primary = configured_model
        .map(str::trim)
        .filter(|s| is_valid_gemini_model_name(s))
        .unwrap_or(DEFAULT_GEMINI_MODEL)
        .to_string();
    let mut list = vec![primary.clone()];
    if primary != FALLBACK_GEMINI_MODEL {
        list.push(FALLBACK_GEMINI_MODEL.to_string());
    }
    list
}

fn build_request_body(prompt: &str) -> Value {
    json!({
        "systemInstruction": {
            "parts": [{
                "text": "You are Communicore, a concise desktop command assistant on Zorin OS (Ubuntu/GNOME). \
Answer questions directly in clean Markdown (short paragraphs, bullet lists, or compact code blocks). \
When the user asks to change a desktop setting (dark/light mode, audio volume/mute, Wi-Fi, Bluetooth, lock/suspend/logout/reboot/shutdown) \
or invoke Todoist/Spotify, call the matching declared tool instead of outputting shell commands. Never suggest destructive shell commands."
            }]
        },
        "contents": [{
            "role": "user",
            "parts": [{ "text": prompt }]
        }],
        "tools": [{
            "functionDeclarations": [
                {
                    "name": "set_dark_mode",
                    "description": "Enable dark mode (true) or light mode (false) on GNOME.",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "enabled": { "type": "BOOLEAN", "description": "true for dark mode, false for light mode" }
                        },
                        "required": ["enabled"]
                    }
                },
                {
                    "name": "toggle_dark_mode",
                    "description": "Toggle between GNOME dark mode and light mode.",
                    "parameters": { "type": "OBJECT", "properties": {} }
                },
                {
                    "name": "set_volume",
                    "description": "Set system audio volume percentage (0 to 100).",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "percent": { "type": "INTEGER", "description": "Target volume percentage between 0 and 100" }
                        },
                        "required": ["percent"]
                    }
                },
                {
                    "name": "adjust_volume",
                    "description": "Adjust system audio volume relatively by delta_percent (-100 to 100).",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "delta_percent": { "type": "INTEGER", "description": "Relative volume change, e.g. 10 or -15" }
                        },
                        "required": ["delta_percent"]
                    }
                },
                {
                    "name": "set_mute",
                    "description": "Mute (true) or unmute (false) system audio.",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "muted": { "type": "BOOLEAN", "description": "true to mute, false to unmute" }
                        },
                        "required": ["muted"]
                    }
                },
                {
                    "name": "toggle_mute",
                    "description": "Toggle system audio mute state.",
                    "parameters": { "type": "OBJECT", "properties": {} }
                },
                {
                    "name": "set_wifi",
                    "description": "Turn Wi-Fi radio on (true) or off (false).",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "enabled": { "type": "BOOLEAN", "description": "true to turn Wi-Fi on, false to turn off" }
                        },
                        "required": ["enabled"]
                    }
                },
                {
                    "name": "set_bluetooth",
                    "description": "Turn Bluetooth adapter on (true) or off (false).",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "enabled": { "type": "BOOLEAN", "description": "true to turn Bluetooth on, false to turn off" }
                        },
                        "required": ["enabled"]
                    }
                },
                {
                    "name": "power_action",
                    "description": "Perform a desktop power action: lock, suspend, logout, reboot, or shutdown.",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "action": {
                                "type": "STRING",
                                "enum": ["lock", "suspend", "logout", "reboot", "shutdown"],
                                "description": "Power action to perform"
                            }
                        },
                        "required": ["action"]
                    }
                },
                {
                    "name": "plugin_intent",
                    "description": "Route a natural-language Todoist, Spotify, or Flight Tracking request to a Communicore plugin.",
                    "parameters": {
                        "type": "OBJECT",
                        "properties": {
                            "plugin": {
                                "type": "STRING",
                                "enum": ["todoist", "spotify", "flights"],
                                "description": "Target plugin name"
                            },
                            "command": {
                                "type": "STRING",
                                "description": "Normalized plugin command, e.g. 'add Buy groceries', 'today', 'play', 'pause', 'next', 'DL123'"
                            }
                        },
                        "required": ["plugin", "command"]
                    }
                }
            ]
        }]
    })
}

/// Strictly parses a Gemini `functionCall` into a whitelisted system action or plugin intent.
pub fn parse_gemini_tool_call(name: &str, args: &Value) -> Result<GeminiIntent, String> {
    match name {
        "set_dark_mode" => {
            let enabled = args
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or_else(|| "Missing boolean argument `enabled` for set_dark_mode.".to_string())?;
            Ok(GeminiIntent::System(SystemAction::SetDarkMode(enabled)))
        }
        "toggle_dark_mode" => Ok(GeminiIntent::System(SystemAction::ToggleDarkMode)),
        "set_volume" => {
            let raw = args
                .get("percent")
                .and_then(Value::as_i64)
                .ok_or_else(|| "Missing integer argument `percent` for set_volume.".to_string())?;
            let clamped = raw.clamp(0, 100) as u8;
            Ok(GeminiIntent::System(SystemAction::SetVolume(clamped)))
        }
        "adjust_volume" => {
            let raw = args
                .get("delta_percent")
                .and_then(Value::as_i64)
                .ok_or_else(|| {
                    "Missing integer argument `delta_percent` for adjust_volume.".to_string()
                })?;
            let clamped = raw.clamp(-100, 100) as i8;
            Ok(GeminiIntent::System(SystemAction::AdjustVolume(clamped)))
        }
        "set_mute" => {
            let muted = args
                .get("muted")
                .and_then(Value::as_bool)
                .ok_or_else(|| "Missing boolean argument `muted` for set_mute.".to_string())?;
            Ok(GeminiIntent::System(SystemAction::SetMute(muted)))
        }
        "toggle_mute" => Ok(GeminiIntent::System(SystemAction::ToggleMute)),
        "set_wifi" => {
            let enabled = args
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or_else(|| "Missing boolean argument `enabled` for set_wifi.".to_string())?;
            Ok(GeminiIntent::System(SystemAction::SetWifi(enabled)))
        }
        "set_bluetooth" => {
            let enabled = args
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or_else(|| {
                    "Missing boolean argument `enabled` for set_bluetooth.".to_string()
                })?;
            Ok(GeminiIntent::System(SystemAction::SetBluetooth(enabled)))
        }
        "power_action" => {
            let action = args
                .get("action")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing string argument `action` for power_action.".to_string())?;
            let cmd = match action.trim().to_ascii_lowercase().as_str() {
                "lock" => PowerCmd::Lock,
                "suspend" => PowerCmd::Suspend,
                "logout" => PowerCmd::Logout,
                "reboot" => PowerCmd::Reboot,
                "shutdown" => PowerCmd::Shutdown,
                other => return Err(format!("Disallowed power action from model: {other}")),
            };
            Ok(GeminiIntent::System(SystemAction::Power(cmd)))
        }
        "plugin_intent" => {
            let plugin = args
                .get("plugin")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| matches!(s.as_str(), "todoist" | "spotify" | "flights"))
                .ok_or_else(|| "Invalid or unsupported plugin in plugin_intent.".to_string())?;
            let command = args
                .get("command")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing `command` in plugin_intent.".to_string())?
                .to_string();
            Ok(GeminiIntent::Plugin { plugin, command })
        }
        other => Err(format!("Rejected unknown tool call from model: {other}")),
    }
}

pub fn confirm_item_for_power_cmd(cmd: PowerCmd) -> LauncherItem {
    let (payload, subtitle) = match cmd {
        PowerCmd::Logout => (
            "system:power:logout",
            "Gemini requested to end the current session via loginctl.",
        ),
        PowerCmd::Reboot => (
            "system:power:reboot",
            "Gemini requested to restart the computer via systemctl reboot.",
        ),
        PowerCmd::Shutdown => (
            "system:power:shutdown",
            "Gemini requested to power off the computer via systemctl poweroff.",
        ),
        PowerCmd::Suspend => ("system:power:suspend", "Put system to sleep."),
        PowerCmd::Lock => ("system:power:lock", "Lock current desktop session."),
    };

    LauncherItem {
        id: payload.to_string(),
        category: LauncherCategory::System,
        title: cmd.label().to_string(),
        subtitle: Some(subtitle.to_string()),
        icon: None,
        score: 1000,
        requires_confirm: cmd.is_destructive().then_some(true),
        action: LauncherAction {
            action_type: LauncherActionType::Execute,
            payload: payload.to_string(),
        },
    }
}

#[derive(Debug, PartialEq)]
enum ParsedPart {
    Text(String),
    FunctionCall { name: String, args: Value },
}

fn extract_parts_from_sse_json(data: &str) -> Vec<ParsedPart> {
    let Ok(val) = serde_json::from_str::<Value>(data) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let Some(candidates) = val.get("candidates").and_then(Value::as_array) else {
        return out;
    };

    for candidate in candidates {
        let Some(parts) = candidate
            .get("content")
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array)
        else {
            continue;
        };

        for part in parts {
            // Skip internal reasoning/thought tokens emitted by newer Flash models.
            if part.get("thought").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            if let Some(text) = part.get("text").and_then(Value::as_str) {
                if !text.is_empty() {
                    out.push(ParsedPart::Text(text.to_string()));
                }
            }
            if let Some(fc) = part.get("functionCall") {
                if let Some(name) = fc.get("name").and_then(Value::as_str) {
                    let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                    out.push(ParsedPart::FunctionCall {
                        name: name.to_string(),
                        args,
                    });
                }
            }
        }
    }

    out
}

/// Drains complete newline-terminated lines from raw SSE `bytes`, decoding UTF-8
/// only on newline boundaries so multi-byte characters split across network chunks
/// are never corrupted.
fn drain_sse_data_lines(buffer: &mut Vec<u8>) -> Vec<String> {
    let mut payloads = Vec::new();
    while let Some(newline_pos) = buffer.iter().position(|&b| b == b'\n') {
        let mut line_bytes: Vec<u8> = buffer.drain(..=newline_pos).collect();
        if line_bytes.ends_with(b"\n") {
            line_bytes.pop();
        }
        if line_bytes.ends_with(b"\r") {
            line_bytes.pop();
        }
        let line = String::from_utf8_lossy(&line_bytes);
        if let Some(data) = line.strip_prefix("data:") {
            let trimmed = data.trim();
            if !trimmed.is_empty() && trimmed != "[DONE]" {
                payloads.push(trimmed.to_string());
            }
        }
    }
    payloads
}

/// Starts a streaming Gemini query and emits incremental events on `communicore://gemini-event`.
pub async fn start_gemini_stream(
    app: AppHandle,
    prompt: String,
    configured_model: Option<String>,
    state: &GeminiState,
) -> Result<u64, String> {
    let clean_prompt = prompt.trim().to_string();
    if clean_prompt.is_empty() {
        return Err("Enter a question or instruction for Gemini.".to_string());
    }

    // Cancel any previously active request immediately so stale tool calls cannot
    // continue executing while reading the keyring or when the key is missing.
    state.cancel_active();
    let request_id = state.next_request_id();
    let key_result = tokio::task::spawn_blocking(secrets::get_gemini_api_key)
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?;

    let api_key = match key_result {
        Ok(Some(key)) => key,
        Ok(None) => {
            emit_event(
                &app,
                GeminiStreamEvent::Error {
                    request_id,
                    message: "No Gemini API key found in GNOME Keyring. Add your key below to enable Gemini."
                        .to_string(),
                    missing_key: true,
                },
            );
            return Ok(request_id);
        }
        Err(err) => {
            emit_event(
                &app,
                GeminiStreamEvent::Error {
                    request_id,
                    message: err,
                    missing_key: false,
                },
            );
            return Ok(request_id);
        }
    };

    let models = candidate_models(configured_model.as_deref());
    let initial_model = models
        .first()
        .cloned()
        .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string());

    emit_event(
        &app,
        GeminiStreamEvent::Start {
            request_id,
            prompt: clean_prompt.clone(),
            model: initial_model,
        },
    );

    let app_for_task = app.clone();
    let handle = tauri::async_runtime::spawn(async move {
        if let Err(err) =
            run_gemini_stream(&app_for_task, request_id, &api_key, &clean_prompt, &models).await
        {
            emit_event(
                &app_for_task,
                GeminiStreamEvent::Error {
                    request_id,
                    message: err,
                    missing_key: false,
                },
            );
        } else {
            emit_event(&app_for_task, GeminiStreamEvent::Done { request_id });
        }
        app_for_task
            .state::<GeminiState>()
            .clear_if_matches(request_id);
    });

    state.set_active(request_id, handle);
    Ok(request_id)
}

async fn run_gemini_stream(
    app: &AppHandle,
    request_id: u64,
    api_key: &str,
    prompt: &str,
    models: &[String],
) -> Result<(), String> {
    let client = gemini_http_client()?;

    let request_body = build_request_body(prompt);
    let mut active_response = None;
    let mut last_error = String::from("No Gemini models configured.");

    for (idx, model) in models.iter().enumerate() {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent?alt=sse"
        );

        let response = client
            .post(&url)
            .header("x-goog-api-key", api_key)
            .header("content-type", "application/json")
            .json(&request_body)
            .send()
            .await
            .map_err(|err| format!("Network error contacting Gemini: {err}"))?;

        let status = response.status();
        if status.is_success() {
            if idx > 0 {
                emit_event(
                    app,
                    GeminiStreamEvent::Start {
                        request_id,
                        prompt: prompt.to_string(),
                        model: model.clone(),
                    },
                );
            }
            active_response = Some(response);
            break;
        }

        let body = response.text().await.unwrap_or_default();
        let detail = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("Gemini API returned HTTP {status} for {model}"));

        // Automatically fall back to the next free-tier model on 429 (quota/rate limit) or 404 (unavailable).
        let can_fallback = matches!(status.as_u16(), 404 | 429) && idx + 1 < models.len();
        last_error = detail;
        if !can_fallback {
            return Err(last_error);
        }
    }

    let response = active_response.ok_or(last_error)?;

    let mut stream = response.bytes_stream();
    let mut sse_buffer: Vec<u8> = Vec::new();
    let mut emitted_anything = false;

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|err| format!("Error reading Gemini stream: {err}"))?;
        sse_buffer.extend_from_slice(&chunk);

        for data_line in drain_sse_data_lines(&mut sse_buffer) {
            for part in extract_parts_from_sse_json(&data_line) {
                emitted_anything = true;
                handle_parsed_part(app, request_id, part).await;
            }
        }
    }

    // Flush any trailing line without newline
    if sse_buffer.iter().any(|b| !b.is_ascii_whitespace()) {
        sse_buffer.push(b'\n');
        for data_line in drain_sse_data_lines(&mut sse_buffer) {
            for part in extract_parts_from_sse_json(&data_line) {
                emitted_anything = true;
                handle_parsed_part(app, request_id, part).await;
            }
        }
    }

    if !emitted_anything {
        emit_event(
            app,
            GeminiStreamEvent::Chunk {
                request_id,
                text: "Gemini returned an empty response.".to_string(),
            },
        );
    }

    Ok(())
}

async fn handle_parsed_part(app: &AppHandle, request_id: u64, part: ParsedPart) {
    match part {
        ParsedPart::Text(text) => {
            emit_event(app, GeminiStreamEvent::Chunk { request_id, text });
        }
        ParsedPart::FunctionCall { name, args } => match parse_gemini_tool_call(&name, &args) {
            Ok(GeminiIntent::System(action)) => {
                if action.requires_confirm() {
                    if let SystemAction::Power(cmd) = action {
                        emit_event(
                            app,
                            GeminiStreamEvent::ConfirmRequired {
                                request_id,
                                item: confirm_item_for_power_cmd(cmd),
                            },
                        );
                    }
                    return;
                }

                let exec_res =
                    tokio::task::spawn_blocking(move || execute_system_action(action, false))
                        .await
                        .map_err(|err| format!("Task join error: {err}"))
                        .and_then(|res| res);

                match exec_res {
                    Ok(message) => {
                        emit_event(
                            app,
                            GeminiStreamEvent::ActionExecuted {
                                request_id,
                                title: name,
                                message,
                            },
                        );
                    }
                    Err(err) => {
                        emit_event(
                            app,
                            GeminiStreamEvent::Error {
                                request_id,
                                message: format!("System action failed: {err}"),
                                missing_key: false,
                            },
                        );
                    }
                }
            }
            Ok(GeminiIntent::Plugin { plugin, command }) => {
                let registry = app.state::<PluginRegistry>().inner().clone();
                match registry.execute_intent(&plugin, &command).await {
                    Ok(result) => {
                        emit_event(
                            app,
                            GeminiStreamEvent::PluginIntent {
                                request_id,
                                message: result.message,
                                plugin,
                                command,
                            },
                        );
                    }
                    Err(err) => {
                        emit_event(
                            app,
                            GeminiStreamEvent::Error {
                                request_id,
                                message: format!("Plugin `{plugin}` failed: {err}"),
                                missing_key: false,
                            },
                        );
                    }
                }
            }
            Err(err) => {
                emit_event(
                    app,
                    GeminiStreamEvent::Error {
                        request_id,
                        message: err,
                        missing_key: false,
                    },
                );
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_whitelisted_system_tool_calls() {
        assert_eq!(
            parse_gemini_tool_call("set_dark_mode", &json!({ "enabled": true })).unwrap(),
            GeminiIntent::System(SystemAction::SetDarkMode(true))
        );
        assert_eq!(
            parse_gemini_tool_call("set_volume", &json!({ "percent": 150 })).unwrap(),
            GeminiIntent::System(SystemAction::SetVolume(100))
        );
        assert_eq!(
            parse_gemini_tool_call("set_wifi", &json!({ "enabled": false })).unwrap(),
            GeminiIntent::System(SystemAction::SetWifi(false))
        );
        assert_eq!(
            parse_gemini_tool_call("power_action", &json!({ "action": "reboot" })).unwrap(),
            GeminiIntent::System(SystemAction::Power(PowerCmd::Reboot))
        );
        assert_eq!(
            parse_gemini_tool_call(
                "plugin_intent",
                &json!({ "plugin": "todoist", "command": "add Buy milk" })
            )
            .unwrap(),
            GeminiIntent::Plugin {
                plugin: "todoist".to_string(),
                command: "add Buy milk".to_string(),
            }
        );
    }

    #[test]
    fn rejects_disallowed_tool_calls() {
        assert!(parse_gemini_tool_call("run_shell", &json!({ "cmd": "rm -rf /" })).is_err());
        assert!(parse_gemini_tool_call("power_action", &json!({ "action": "format_disk" })).is_err());
        assert!(parse_gemini_tool_call("plugin_intent", &json!({ "plugin": "bash", "command": "id" })).is_err());
    }

    #[test]
    fn destructive_power_item_requires_confirm() {
        let item = confirm_item_for_power_cmd(PowerCmd::Shutdown);
        assert_eq!(item.requires_confirm, Some(true));
        assert_eq!(item.action.payload, "system:power:shutdown");
    }

    #[test]
    fn parses_sse_chunks_across_partial_buffers_and_split_utf8() {
        // Include a 4-byte emoji split right across two raw byte chunks.
        let full_line = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Hello — 🚀\"}]}}]}\r\n";
        let bytes = full_line.as_bytes();
        let split_at = bytes.len() - 4; // splits inside the 4-byte UTF-8 sequence for 🚀

        let mut buf = Vec::new();
        buf.extend_from_slice(&bytes[..split_at]);
        assert!(drain_sse_data_lines(&mut buf).is_empty());

        buf.extend_from_slice(&bytes[split_at..]);
        buf.extend_from_slice(
            b"\r\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"set_dark_mode\",\"args\":{\"enabled\":true}}}]}}]}",
        );

        let lines = drain_sse_data_lines(&mut buf);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            extract_parts_from_sse_json(&lines[0]),
            vec![ParsedPart::Text("Hello — 🚀".to_string())]
        );

        buf.push(b'\n');
        let rest = drain_sse_data_lines(&mut buf);
        assert_eq!(rest.len(), 1);
        assert_eq!(
            extract_parts_from_sse_json(&rest[0]),
            vec![ParsedPart::FunctionCall {
                name: "set_dark_mode".to_string(),
                args: json!({ "enabled": true }),
            }]
        );
    }

    #[test]
    fn skips_internal_thought_parts_and_uses_free_tier_defaults() {
        let payload = r#"{"candidates":[{"content":{"parts":[{"text":"hidden chain","thought":true},{"text":"Visible answer"}]}}]}"#;
        assert_eq!(
            extract_parts_from_sse_json(payload),
            vec![ParsedPart::Text("Visible answer".to_string())]
        );

        assert_eq!(DEFAULT_GEMINI_MODEL, "gemini-flash-latest");
        assert_eq!(FALLBACK_GEMINI_MODEL, "gemini-2.5-flash");
    }
}
