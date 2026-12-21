use crate::commands::files;
use crate::config::{ConfigState, FlightProvider};
use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::security::secrets::{self, SecretKey};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const AIRLABS_FLIGHT_URL: &str = "https://airlabs.co/api/v9/flight";
const FLIGHTAWARE_BASE_URL: &str = "https://aeroapi.flightaware.com/aeroapi/flights";

fn flights_http_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    match CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(18))
            .build()
            .map_err(|err| format!("HTTP client error: {err}"))
    }) {
        Ok(client) => Ok(client),
        Err(err) => Err(err.clone()),
    }
}

fn sanitize_reqwest_error(provider: &str, err: &reqwest::Error) -> String {
    if err.is_timeout() {
        format!("Request to {provider} timed out.")
    } else if err.is_connect() {
        format!("Could not connect to {provider}.")
    } else if err.is_request() {
        format!("Failed sending request to {provider}.")
    } else {
        format!("Network error contacting {provider}.")
    }
}

/// Full US domestic mainline & regional IATA airline lookup table.
pub fn us_airline_name(code: &str) -> Option<&'static str> {
    match code {
        "AA" => Some("American Airlines"),
        "DL" => Some("Delta Air Lines"),
        "UA" => Some("United Airlines"),
        "WN" => Some("Southwest Airlines"),
        "B6" => Some("JetBlue"),
        "AS" => Some("Alaska Airlines"),
        "NK" => Some("Spirit Airlines"),
        "F9" => Some("Frontier Airlines"),
        "G4" => Some("Allegiant Air"),
        "SY" => Some("Sun Country Airlines"),
        "MX" => Some("Breeze Airways"),
        "XP" => Some("Avelo Airlines"),
        "HA" => Some("Hawaiian Airlines"),
        "OO" => Some("SkyWest Airlines"),
        "YX" => Some("Republic Airways"),
        "MQ" => Some("Envoy Air"),
        "9E" => Some("Endeavor Air"),
        "OH" => Some("PSA Airlines"),
        "YV" => Some("Mesa Airlines"),
        "QX" => Some("Horizon Air"),
        "ZW" => Some("Air Wisconsin"),
        "PT" => Some("Piedmont Airlines"),
        "G7" => Some("GoJet Airlines"),
        "C5" => Some("CommuteAir"),
        "9K" => Some("Cape Air"),
        "3M" => Some("Silver Airways"),
        "KG" => Some("Denver Air Connection"),
        _ => None,
    }
}

/// Normalizes inputs like `"DL 123"`, `"wn2410"`, `"9E 4812"` into `("DL", "123", "DL123")`.
pub fn parse_flight_code(raw: &str) -> Option<(String, String, String)> {
    let compact: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if !compact.is_ascii() || compact.len() < 3 || compact.len() > 7 {
        return None;
    }

    let prefix = &compact[..2];
    let number = &compact[2..];
    if !prefix.chars().all(|c| c.is_ascii_alphanumeric())
        || !prefix.chars().any(|c| c.is_ascii_alphabetic())
    {
        return None;
    }
    if number.is_empty() || number.len() > 4 || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    Some((prefix.to_string(), number.to_string(), compact))
}

pub fn flightaware_web_url(flight_code: &str) -> String {
    format!("https://www.flightaware.com/live/flight/{flight_code}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFlight {
    pub flight_code: String,
    pub airline: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_status: Option<String>,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlightDetail {
    pub flight_code: String,
    pub airline: String,
    pub status: String,
    pub origin: String,
    pub destination: String,
    pub dep_time: String,
    pub arr_time: String,
    pub dep_gate: Option<String>,
    pub arr_gate: Option<String>,
    pub delay_minutes: Option<i64>,
    pub progress_percent: Option<u8>,
    pub flightaware_url: String,
    pub live_source: String,
    pub note: Option<String>,
}

#[derive(Clone)]
pub struct FlightStore {
    items: Arc<RwLock<Vec<SavedFlight>>>,
}

impl Default for FlightStore {
    fn default() -> Self {
        Self::load()
    }
}

impl FlightStore {
    pub fn load() -> Self {
        let items = flights_file_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Vec<SavedFlight>>(&raw).ok())
            .unwrap_or_default();
        Self {
            items: Arc::new(RwLock::new(items)),
        }
    }

    pub fn list(&self) -> Vec<SavedFlight> {
        self.items
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn upsert(
        &self,
        flight_code: &str,
        airline: &str,
        route: Option<String>,
        status: Option<String>,
    ) -> SavedFlight {
        let now = now_unix();
        let (entry, snapshot) = {
            let mut guard = self.items.write().unwrap_or_else(|e| e.into_inner());
            let existing = guard
                .iter()
                .find(|f| f.flight_code.eq_ignore_ascii_case(flight_code))
                .cloned();
            guard.retain(|f| !f.flight_code.eq_ignore_ascii_case(flight_code));

            let next = SavedFlight {
                flight_code: flight_code.to_string(),
                airline: airline.to_string(),
                route: route.or_else(|| existing.as_ref().and_then(|e| e.route.clone())),
                last_status: status
                    .or_else(|| existing.as_ref().and_then(|e| e.last_status.clone())),
                updated_at: now,
            };
            guard.insert(0, next.clone());
            guard.truncate(30);
            (next, guard.clone())
        };
        save_flights(&snapshot);
        entry
    }

    pub fn remove(&self, flight_code: &str) -> bool {
        let (removed, snapshot) = {
            let mut guard = self.items.write().unwrap_or_else(|e| e.into_inner());
            let before = guard.len();
            guard.retain(|f| !f.flight_code.eq_ignore_ascii_case(flight_code));
            (guard.len() < before, guard.clone())
        };
        if removed {
            save_flights(&snapshot);
        }
        removed
    }
}

pub struct FlightPlugin {
    store: FlightStore,
    config: ConfigState,
}

impl FlightPlugin {
    pub fn new(store: FlightStore, config: ConfigState) -> Self {
        Self { store, config }
    }
}

pub async fn fetch_flight_detail(
    store: &FlightStore,
    config_state: &ConfigState,
    raw_code: &str,
) -> Result<FlightDetail, String> {
    let (prefix, _num, code) = parse_flight_code(raw_code)
        .ok_or_else(|| format!("Invalid flight number: {raw_code} (example: DL123 or WN2410)"))?;
    let airline_default = us_airline_name(&prefix).unwrap_or(&prefix).to_string();
    let web_url = flightaware_web_url(&code);

    let preferred = config_state.snapshot().flight_provider;
    let (airlabs_key, fa_key) = tokio::task::spawn_blocking(|| {
        (
            secrets::get_secret(SecretKey::AirlabsApiKey).ok().flatten(),
            secrets::get_secret(SecretKey::FlightawareApiKey)
                .ok()
                .flatten(),
        )
    })
    .await
    .map_err(|err| format!("Keyring task failed: {err}"))?;

    let chosen = match preferred {
        FlightProvider::Airlabs => airlabs_key
            .map(|k| (FlightProvider::Airlabs, k))
            .or_else(|| fa_key.map(|k| (FlightProvider::Flightaware, k))),
        FlightProvider::Flightaware => fa_key
            .map(|k| (FlightProvider::Flightaware, k))
            .or_else(|| airlabs_key.map(|k| (FlightProvider::Airlabs, k))),
    };

    let Some((provider, key)) = chosen else {
        store.upsert(&code, &airline_default, None, None);
        return Ok(FlightDetail {
            flight_code: code.clone(),
            airline: airline_default,
            status: "Saved (No API Key)".to_string(),
            origin: "—".to_string(),
            destination: "—".to_string(),
            dep_time: "—".to_string(),
            arr_time: "—".to_string(),
            dep_gate: None,
            arr_gate: None,
            delay_minutes: None,
            progress_percent: None,
            flightaware_url: web_url,
            live_source: "FlightAware Link Fallback".to_string(),
            note: Some(
                "Add an AirLabs or FlightAware AeroAPI key in Settings → Integrations for live gates & times, or open FlightAware below."
                    .to_string(),
            ),
        });
    };

    let detail = match provider {
        FlightProvider::Airlabs => fetch_airlabs(&code, &airline_default, &web_url, &key).await?,
        FlightProvider::Flightaware => {
            fetch_flightaware(&code, &airline_default, &web_url, &key).await?
        }
    };

    let route = if detail.origin != "—" && detail.destination != "—" {
        Some(format!("{} → {}", detail.origin, detail.destination))
    } else {
        None
    };
    store.upsert(&code, &detail.airline, route, Some(detail.status.clone()));
    Ok(detail)
}

async fn fetch_airlabs(
    code: &str,
    airline_default: &str,
    web_url: &str,
    api_key: &str,
) -> Result<FlightDetail, String> {
    let client = flights_http_client()?;

    let resp = client
        .get(AIRLABS_FLIGHT_URL)
        .query(&[("flight_iata", code), ("api_key", api_key)])
        .send()
        .await
        .map_err(|err| sanitize_reqwest_error("AirLabs", &err))?;

    if !resp.status().is_success() {
        return Err(format!("AirLabs API returned HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|_| "Invalid AirLabs JSON response.".to_string())?;
    Ok(parse_airlabs_json(code, airline_default, web_url, &body))
}

fn parse_airlabs_json(
    code: &str,
    airline_default: &str,
    web_url: &str,
    body: &Value,
) -> FlightDetail {
    let Some(r) = body.get("response").filter(|v| v.is_object()) else {
        return FlightDetail {
            flight_code: code.to_string(),
            airline: airline_default.to_string(),
            status: "Not Active".to_string(),
            origin: "—".to_string(),
            destination: "—".to_string(),
            dep_time: "—".to_string(),
            arr_time: "—".to_string(),
            dep_gate: None,
            arr_gate: None,
            delay_minutes: None,
            progress_percent: None,
            flightaware_url: web_url.to_string(),
            live_source: "AirLabs".to_string(),
            note: Some("Flight is not currently active in AirLabs live feed. Open FlightAware for full schedule.".to_string()),
        };
    };

    let airline = r
        .get("airline_name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(airline_default)
        .to_string();
    let status = r
        .get("status")
        .and_then(Value::as_str)
        .map(prettify_status)
        .unwrap_or_else(|| "Scheduled".to_string());
    let origin = r
        .get("dep_iata")
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_string();
    let destination = r
        .get("arr_iata")
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_string();
    let dep_time = r
        .get("dep_estimated")
        .or_else(|| r.get("dep_time"))
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_string();
    let arr_time = r
        .get("arr_estimated")
        .or_else(|| r.get("arr_time"))
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_string();
    let dep_gate = format_terminal_gate(
        r.get("dep_terminal").and_then(Value::as_str),
        r.get("dep_gate").and_then(Value::as_str),
    );
    let arr_gate = format_terminal_gate(
        r.get("arr_terminal").and_then(Value::as_str),
        r.get("arr_gate").and_then(Value::as_str),
    );
    let delay_minutes = r.get("delayed").and_then(Value::as_i64).filter(|&d| d > 0);
    let progress_percent = r
        .get("percent")
        .and_then(Value::as_u64)
        .map(|p| p.min(100) as u8);

    FlightDetail {
        flight_code: code.to_string(),
        airline,
        status,
        origin,
        destination,
        dep_time,
        arr_time,
        dep_gate,
        arr_gate,
        delay_minutes,
        progress_percent,
        flightaware_url: web_url.to_string(),
        live_source: "AirLabs Live".to_string(),
        note: None,
    }
}

async fn fetch_flightaware(
    code: &str,
    airline_default: &str,
    web_url: &str,
    api_key: &str,
) -> Result<FlightDetail, String> {
    let client = flights_http_client()?;

    let url = format!("{FLIGHTAWARE_BASE_URL}/{code}");
    let resp = client
        .get(&url)
        .header("x-apikey", api_key)
        .send()
        .await
        .map_err(|err| sanitize_reqwest_error("FlightAware", &err))?;

    if !resp.status().is_success() {
        return Err(format!("FlightAware AeroAPI returned HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|_| "Invalid FlightAware JSON response.".to_string())?;
    Ok(parse_flightaware_json(code, airline_default, web_url, &body))
}

fn parse_flightaware_json(
    code: &str,
    airline_default: &str,
    web_url: &str,
    body: &Value,
) -> FlightDetail {
    let Some(f) = body
        .get("flights")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
    else {
        return FlightDetail {
            flight_code: code.to_string(),
            airline: airline_default.to_string(),
            status: "No Recent Flights".to_string(),
            origin: "—".to_string(),
            destination: "—".to_string(),
            dep_time: "—".to_string(),
            arr_time: "—".to_string(),
            dep_gate: None,
            arr_gate: None,
            delay_minutes: None,
            progress_percent: None,
            flightaware_url: web_url.to_string(),
            live_source: "FlightAware AeroAPI".to_string(),
            note: Some("No matching flights found for today. Open FlightAware web page for schedule.".to_string()),
        };
    };

    let status = f
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("Scheduled")
        .to_string();
    let origin = f
        .get("origin")
        .and_then(|o| o.get("code_iata").or_else(|| o.get("code")))
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_string();
    let destination = f
        .get("destination")
        .and_then(|d| d.get("code_iata").or_else(|| d.get("code")))
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_string();
    let dep_time = f
        .get("estimated_out")
        .or_else(|| f.get("scheduled_out"))
        .and_then(Value::as_str)
        .unwrap_or("—")
        .replace('T', " ");
    let arr_time = f
        .get("estimated_in")
        .or_else(|| f.get("scheduled_in"))
        .and_then(Value::as_str)
        .unwrap_or("—")
        .replace('T', " ");
    let dep_gate = format_terminal_gate(
        f.get("terminal_origin").and_then(Value::as_str),
        f.get("gate_origin").and_then(Value::as_str),
    );
    let arr_gate = format_terminal_gate(
        f.get("terminal_destination").and_then(Value::as_str),
        f.get("gate_destination").and_then(Value::as_str),
    );
    let delay_minutes = f
        .get("arrival_delay")
        .and_then(Value::as_i64)
        .map(|secs| secs / 60)
        .filter(|&m| m > 0);
    let progress_percent = f
        .get("progress_percent")
        .and_then(Value::as_u64)
        .map(|p| p.min(100) as u8);

    FlightDetail {
        flight_code: code.to_string(),
        airline: airline_default.to_string(),
        status,
        origin,
        destination,
        dep_time,
        arr_time,
        dep_gate,
        arr_gate,
        delay_minutes,
        progress_percent,
        flightaware_url: web_url.to_string(),
        live_source: "FlightAware AeroAPI".to_string(),
        note: None,
    }
}

fn format_terminal_gate(terminal: Option<&str>, gate: Option<&str>) -> Option<String> {
    let t = terminal.map(str::trim).filter(|s| !s.is_empty());
    let g = gate.map(str::trim).filter(|s| !s.is_empty());
    match (t, g) {
        (Some(t), Some(g)) => Some(format!("T{t} · Gate {g}")),
        (Some(t), None) => Some(format!("Term {t}")),
        (None, Some(g)) => Some(format!("Gate {g}")),
        (None, None) => None,
    }
}

fn prettify_status(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "en-route" | "active" => "In Flight".to_string(),
        "landed" => "Landed".to_string(),
        "scheduled" => "Scheduled".to_string(),
        "cancelled" => "Cancelled".to_string(),
        other => other.to_string(),
    }
}

impl Plugin for FlightPlugin {
    fn name(&self) -> &'static str {
        "flights"
    }

    fn matches_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let trimmed = start.trim_end();
        trimmed.eq_ignore_ascii_case("fl")
            || start.to_ascii_lowercase().starts_with("fl ")
            || start.to_ascii_lowercase().starts_with("flight ")
    }

    fn supports_async_query(&self, _query: &str) -> bool {
        false
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let start = query.trim_start();
        let lower_start = start.to_ascii_lowercase();
        let rest = if lower_start.starts_with("flight ") {
            start[7..].trim()
        } else if lower_start == "fl" {
            ""
        } else if lower_start.starts_with("fl ") {
            start[3..].trim()
        } else {
            ""
        };

        let rest_lower = rest.to_ascii_lowercase();
        if rest_lower.starts_with("rm ") || rest_lower.starts_with("remove ") {
            let cut = if rest_lower.starts_with("remove ") { 7 } else { 3 };
            let target = rest[cut..].trim().to_ascii_uppercase();
            return vec![LauncherItem {
                id: format!("flights:remove:{target}"),
                category: LauncherCategory::Flight,
                title: format!("Remove watched flight {target}"),
                subtitle: Some("Delete from local watched flights list".to_string()),
                icon: None,
                score: 960,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: format!("flights:remove:{target}"),
                },
            }];
        }

        let mut items = Vec::new();
        if let Some((prefix, _num, code)) = parse_flight_code(rest) {
            let airline = us_airline_name(&prefix).unwrap_or(&prefix);
            items.push(LauncherItem {
                id: format!("flights:track:{code}"),
                category: LauncherCategory::Flight,
                title: format!("Track Flight {code} ({airline})"),
                subtitle: Some("↵ Live flight status card · Ctrl+↵ Open FlightAware".to_string()),
                icon: None,
                score: 980,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: format!("flights:track:{code}"),
                },
            });
        }

        let needle = rest.to_lowercase();
        for (idx, saved) in self.store.list().into_iter().enumerate() {
            let matches_filter = needle.is_empty()
                || saved.flight_code.to_lowercase().contains(&needle)
                || saved.airline.to_lowercase().contains(&needle);
            if !matches_filter {
                continue;
            }
            let route_str = saved.route.as_deref().unwrap_or("US Domestic");
            let status_str = saved.last_status.as_deref().unwrap_or("Watched flight");
            items.push(LauncherItem {
                id: format!("flights:saved:{}", saved.flight_code),
                category: LauncherCategory::Flight,
                title: format!("{} · {}", saved.flight_code, saved.airline),
                subtitle: Some(format!(
                    "{route_str} · {status_str} · ↵ Live Status · Ctrl+↵ Web · Ctrl+⌫ Del"
                )),
                icon: None,
                score: 920 - idx as i32,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: format!("flights:track:{}", saved.flight_code),
                },
            });
        }

        if items.is_empty() {
            items.push(LauncherItem {
                id: "flights:hint".to_string(),
                category: LauncherCategory::Flight,
                title: "Track Any US Domestic Flight".to_string(),
                subtitle: Some(
                    "Type `fl <flight>` (e.g. `fl DL123`, `fl WN2410`, `fl AA456`, `fl UA890`)"
                        .to_string(),
                ),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: "flights:noop".to_string(),
                },
            });
        }

        items
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        Box::pin(async move { Ok(self.query_local(query)) })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if payload == "flights:noop" {
                return Ok(PluginExecutionResult::keep_open_and_refresh(
                    "Enter a flight number after `fl `",
                ));
            }
            if let Some(target) = payload.strip_prefix("flights:remove:") {
                let removed = self.store.remove(target.trim());
                return Ok(PluginExecutionResult::keep_open_and_refresh(if removed {
                    format!("Removed flight {}", target.trim())
                } else {
                    "Flight not found".to_string()
                }));
            }
            if let Some(code) = payload.strip_prefix("flights:open:") {
                let (_, _, norm) = parse_flight_code(code)
                    .ok_or_else(|| format!("Invalid flight code: {code}"))?;
                files::open_url(&flightaware_web_url(&norm))?;
                return Ok(PluginExecutionResult::done(format!(
                    "Opened FlightAware for {norm}"
                )));
            }
            if let Some(code) = payload.strip_prefix("flights:track:") {
                let detail = fetch_flight_detail(&self.store, &self.config, code).await?;
                return Ok(PluginExecutionResult::done(format!(
                    "{} ({} → {}): {}",
                    detail.flight_code, detail.origin, detail.destination, detail.status
                )));
            }
            Err(format!("Unknown flight action: {payload}"))
        })
    }

    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            let candidate = command
                .split_whitespace()
                .find(|w| parse_flight_code(w).is_some())
                .unwrap_or(command.trim());
            let detail = fetch_flight_detail(&self.store, &self.config, candidate).await?;
            Ok(PluginExecutionResult::done(format!(
                "{} ({}) {} → {} — {}",
                detail.flight_code, detail.airline, detail.origin, detail.destination, detail.status
            )))
        })
    }
}

fn flights_file_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("communicore").join("flights.json"));
    }
    env::var_os("HOME").filter(|v| !v.is_empty()).map(|home| {
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("communicore")
            .join("flights.json")
    })
}

fn save_flights(items: &[SavedFlight]) {
    let Some(path) = flights_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_string_pretty(items) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    let created = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp);
    if let Ok(mut file) = created {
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
    use serde_json::json;

    #[test]
    fn parses_us_domestic_flight_numbers_and_regional_carriers() {
        assert_eq!(
            parse_flight_code("DL 123"),
            Some(("DL".into(), "123".into(), "DL123".into()))
        );
        assert_eq!(
            parse_flight_code("9e4812"),
            Some(("9E".into(), "4812".into(), "9E4812".into()))
        );
        assert_eq!(us_airline_name("WN"), Some("Southwest Airlines"));
        assert_eq!(us_airline_name("9E"), Some("Endeavor Air"));
        assert!(parse_flight_code("hello").is_none());
        assert!(parse_flight_code("✈1").is_none());
        assert!(parse_flight_code("€12").is_none());
    }

    #[test]
    fn parses_airlabs_and_flightaware_responses() {
        let airlabs = json!({
            "response": {
                "airline_name": "Delta Air Lines",
                "status": "en-route",
                "dep_iata": "ATL",
                "arr_iata": "MCO",
                "dep_estimated": "2026-12-20 14:10",
                "arr_estimated": "2026-12-20 15:40",
                "dep_terminal": "S",
                "dep_gate": "B12",
                "percent": 64
            }
        });
        let d1 = parse_airlabs_json("DL123", "Delta Air Lines", "https://fa.test", &airlabs);
        assert_eq!(d1.status, "In Flight");
        assert_eq!(d1.origin, "ATL");
        assert_eq!(d1.destination, "MCO");
        assert_eq!(d1.dep_gate.as_deref(), Some("TS · Gate B12"));
        assert_eq!(d1.progress_percent, Some(64));

        let fa = json!({
            "flights": [{
                "status": "En Route / On Time",
                "origin": { "code_iata": "JFK" },
                "destination": { "code_iata": "LAX" },
                "estimated_out": "2026-12-20T09:00:00Z",
                "estimated_in": "2026-12-20T12:15:00Z",
                "terminal_origin": "4",
                "gate_origin": "B22",
                "progress_percent": 42
            }]
        });
        let d2 = parse_flightaware_json("B6123", "JetBlue", "https://fa.test", &fa);
        assert_eq!(d2.origin, "JFK");
        assert_eq!(d2.destination, "LAX");
        assert_eq!(d2.progress_percent, Some(42));
    }
}
