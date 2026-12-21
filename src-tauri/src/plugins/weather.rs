use crate::config::{percent_encode_query, ConfigState, WeatherUnit};
use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use chrono::NaiveDate;
use serde::Serialize;
use serde_json::Value;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

const GEOIP_PRIMARY: &str = "https://ipwho.is/";
const GEOIP_FALLBACK: &str = "https://get.geojs.io/v1/ip/geo.json";
const OPEN_METEO_GEOCODE: &str = "https://geocoding-api.open-meteo.com/v1/search";
const OPEN_METEO_FORECAST: &str = "https://api.open-meteo.com/v1/forecast";

fn weather_http_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    match CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(16))
            .build()
            .map_err(|err| format!("HTTP client error: {err}"))
    }) {
        Ok(client) => Ok(client),
        Err(err) => Err(err.clone()),
    }
}

#[derive(Debug, Clone)]
struct ResolvedLocation {
    name: String,
    lat: f64,
    lon: f64,
    auto_detected: bool,
    cached_at: Instant,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeWeatherSummary {
    pub location: String,
    pub icon: String,
    pub temperature: i32,
    pub temp_unit: String,
    pub condition: String,
}

#[derive(Clone, Default)]
pub struct WeatherCache {
    auto_location: Arc<RwLock<Option<ResolvedLocation>>>,
    last_summary: Arc<RwLock<Option<(Instant, HomeWeatherSummary)>>>,
}

impl WeatherCache {
    pub fn cached_summary(&self) -> Option<HomeWeatherSummary> {
        let guard = self.last_summary.read().ok()?;
        guard
            .as_ref()
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(30 * 60))
            .map(|(_, s)| s.clone())
    }

    pub fn store_summary(&self, detail: &WeatherDetail) {
        if let Ok(mut guard) = self.last_summary.write() {
            *guard = Some((
                Instant::now(),
                HomeWeatherSummary {
                    location: detail.location.clone(),
                    icon: detail.icon.clone(),
                    temperature: detail.temperature,
                    temp_unit: detail.temp_unit.clone(),
                    condition: detail.condition.clone(),
                },
            ));
        }
    }

    pub fn invalidate_summary(&self) {
        if let Ok(mut guard) = self.last_summary.write() {
            *guard = None;
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyForecast {
    pub date: String,
    pub day_name: String,
    pub condition: String,
    pub icon: String,
    pub high: i32,
    pub low: i32,
    pub precip_chance: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherDetail {
    pub location: String,
    pub auto_detected: bool,
    pub condition: String,
    pub icon: String,
    pub temperature: i32,
    pub feels_like: i32,
    pub humidity: i32,
    pub wind_speed: i32,
    pub temp_unit: String,
    pub wind_unit: String,
    pub days: Vec<DailyForecast>,
}

pub fn wmo_description(code: i64) -> (&'static str, &'static str) {
    match code {
        0 => ("Clear Sky", "☀"),
        1 => ("Mainly Clear", "🌤"),
        2 => ("Partly Cloudy", "⛅"),
        3 => ("Overcast", "☁"),
        45 | 48 => ("Fog", "🌫"),
        51 | 53 | 55 => ("Drizzle", "🌦"),
        56 | 57 => ("Freezing Drizzle", "🌧"),
        61 | 63 => ("Rain", "🌧"),
        65 => ("Heavy Rain", "⛈"),
        66 | 67 => ("Freezing Rain", "🌧"),
        71 | 73 | 75 => ("Snow", "❄"),
        77 => ("Snow Grains", "❄"),
        80..=82 => ("Rain Showers", "🌦"),
        85 | 86 => ("Snow Showers", "🌨"),
        95 => ("Thunderstorm", "⛈"),
        96 | 99 => ("Severe Thunderstorm", "⛈"),
        _ => ("Mixed Conditions", "🌡"),
    }
}

async fn detect_machine_location(
    client: &reqwest::Client,
    cache: &WeatherCache,
) -> Result<ResolvedLocation, String> {
    if let Ok(guard) = cache.auto_location.read() {
        if let Some(loc) = guard.as_ref() {
            if loc.cached_at.elapsed() < Duration::from_secs(30 * 60) {
                return Ok(loc.clone());
            }
        }
    }

    // 1. Primary: ipwho.is (HTTPS, zero key)
    if let Ok(resp) = client.get(GEOIP_PRIMARY).send().await {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if v.get("success").and_then(Value::as_bool) != Some(false) {
                    if let (Some(lat), Some(lon)) = (
                        v.get("latitude").and_then(Value::as_f64),
                        v.get("longitude").and_then(Value::as_f64),
                    ) {
                        let city = v.get("city").and_then(Value::as_str).unwrap_or("Local");
                        let region = v
                            .get("region_code")
                            .and_then(Value::as_str)
                            .or_else(|| v.get("region").and_then(Value::as_str))
                            .unwrap_or("");
                        let name = if region.is_empty() {
                            city.to_string()
                        } else {
                            format!("{city}, {region}")
                        };
                        let loc = ResolvedLocation {
                            name,
                            lat,
                            lon,
                            auto_detected: true,
                            cached_at: Instant::now(),
                        };
                        if let Ok(mut guard) = cache.auto_location.write() {
                            *guard = Some(loc.clone());
                        }
                        return Ok(loc);
                    }
                }
            }
        }
    }

    // 2. Fallback: geojs.io (HTTPS, zero key)
    let resp = client
        .get(GEOIP_FALLBACK)
        .send()
        .await
        .map_err(|err| format!("Could not auto-detect machine location: {err}"))?;
    if !resp.status().is_success() {
        return Err(format!("GeoIP fallback returned HTTP {}", resp.status()));
    }
    let v: Value = resp
        .json()
        .await
        .map_err(|err| format!("Invalid GeoIP response: {err}"))?;

    let lat: f64 = v
        .get("latitude")
        .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        .ok_or_else(|| "Could not determine machine latitude.".to_string())?;
    let lon: f64 = v
        .get("longitude")
        .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        .ok_or_else(|| "Could not determine machine longitude.".to_string())?;
    let city = v.get("city").and_then(Value::as_str).unwrap_or("Local");
    let region = v.get("region").and_then(Value::as_str).unwrap_or("");
    let name = if region.is_empty() {
        city.to_string()
    } else {
        format!("{city}, {region}")
    };

    let loc = ResolvedLocation {
        name,
        lat,
        lon,
        auto_detected: true,
        cached_at: Instant::now(),
    };
    if let Ok(mut guard) = cache.auto_location.write() {
        *guard = Some(loc.clone());
    }
    Ok(loc)
}

async fn geocode_city(client: &reqwest::Client, city: &str) -> Result<ResolvedLocation, String> {
    let encoded = percent_encode_query(city.trim());
    let url = format!("{OPEN_METEO_GEOCODE}?name={encoded}&count=1&language=en&format=json");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|err| format!("Failed geocoding city \"{city}\": {err}"))?;

    if !resp.status().is_success() {
        return Err(format!("Open-Meteo geocoding HTTP {}", resp.status()));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|err| format!("Invalid Open-Meteo geocoding JSON: {err}"))?;

    let first = body
        .get("results")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .ok_or_else(|| format!("No location found matching \"{city}\"."))?;

    let lat = first
        .get("latitude")
        .and_then(Value::as_f64)
        .ok_or_else(|| "Missing latitude in geocoding result.".to_string())?;
    let lon = first
        .get("longitude")
        .and_then(Value::as_f64)
        .ok_or_else(|| "Missing longitude in geocoding result.".to_string())?;
    let name = first.get("name").and_then(Value::as_str).unwrap_or(city);
    let admin = first.get("admin1").and_then(Value::as_str).unwrap_or("");
    let country = first.get("country_code").and_then(Value::as_str).unwrap_or("");
    let display = match (admin.is_empty(), country.is_empty()) {
        (false, _) => format!("{name}, {admin}"),
        (true, false) => format!("{name}, {country}"),
        (true, true) => name.to_string(),
    };

    Ok(ResolvedLocation {
        name: display,
        lat,
        lon,
        auto_detected: false,
        cached_at: Instant::now(),
    })
}

pub async fn fetch_weather_detail(
    cache: &WeatherCache,
    config_state: &ConfigState,
    city_override: Option<&str>,
) -> Result<WeatherDetail, String> {
    let cfg = config_state.snapshot();
    let city_query = city_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let trimmed = cfg.weather_city.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });

    let client = weather_http_client()?;

    let loc = match city_query {
        Some(city) => geocode_city(client, city).await?,
        None => detect_machine_location(client, cache).await?,
    };

    let (temp_param, wind_param, temp_unit, wind_unit) = match cfg.weather_unit {
        WeatherUnit::Fahrenheit => ("fahrenheit", "mph", "°F", "mph"),
        WeatherUnit::Celsius => ("celsius", "kmh", "°C", "km/h"),
    };

    let url = format!(
        "{OPEN_METEO_FORECAST}?latitude={:.4}&longitude={:.4}&current=temperature_2m,relative_humidity_2m,apparent_temperature,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&temperature_unit={temp_param}&wind_speed_unit={wind_param}&timezone=auto&forecast_days=5",
        loc.lat, loc.lon
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|err| format!("Failed contacting Open-Meteo: {err}"))?;

    if !resp.status().is_success() {
        return Err(format!("Open-Meteo forecast HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|err| format!("Invalid Open-Meteo forecast JSON: {err}"))?;

    let detail =
        parse_open_meteo_response(&loc.name, loc.auto_detected, temp_unit, wind_unit, &body)?;
    if city_override.map(str::trim).unwrap_or("").is_empty() {
        cache.store_summary(&detail);
    }
    Ok(detail)
}

fn parse_open_meteo_response(
    location: &str,
    auto_detected: bool,
    temp_unit: &str,
    wind_unit: &str,
    body: &Value,
) -> Result<WeatherDetail, String> {
    let cur = body
        .get("current")
        .ok_or_else(|| "Open-Meteo response missing `current` telemetry.".to_string())?;

    let code = cur.get("weather_code").and_then(Value::as_i64).unwrap_or(0);
    let (condition, icon) = wmo_description(code);
    let temperature = cur
        .get("temperature_2m")
        .and_then(Value::as_f64)
        .map(|v| v.round() as i32)
        .unwrap_or(0);
    let feels_like = cur
        .get("apparent_temperature")
        .and_then(Value::as_f64)
        .map(|v| v.round() as i32)
        .unwrap_or(temperature);
    let humidity = cur
        .get("relative_humidity_2m")
        .and_then(Value::as_f64)
        .map(|v| v.round() as i32)
        .unwrap_or(0);
    let wind_speed = cur
        .get("wind_speed_10m")
        .and_then(Value::as_f64)
        .map(|v| v.round() as i32)
        .unwrap_or(0);

    let mut days = Vec::new();
    if let Some(daily) = body.get("daily") {
        let dates = daily.get("time").and_then(Value::as_array);
        let codes = daily.get("weather_code").and_then(Value::as_array);
        let highs = daily.get("temperature_2m_max").and_then(Value::as_array);
        let lows = daily.get("temperature_2m_min").and_then(Value::as_array);
        let precips = daily
            .get("precipitation_probability_max")
            .and_then(Value::as_array);

        if let Some(dates) = dates {
            for (idx, d) in dates.iter().take(5).enumerate() {
                let date_str = d.as_str().unwrap_or("").to_string();
                let day_name = if idx == 0 {
                    "Today".to_string()
                } else {
                    NaiveDate::parse_from_str(&date_str, "%Y-%m-%d")
                        .map(|nd| nd.format("%a").to_string())
                        .unwrap_or_else(|_| date_str.clone())
                };
                let d_code = codes
                    .and_then(|c| c.get(idx))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let (d_cond, d_icon) = wmo_description(d_code);
                let high = highs
                    .and_then(|h| h.get(idx))
                    .and_then(Value::as_f64)
                    .map(|v| v.round() as i32)
                    .unwrap_or(0);
                let low = lows
                    .and_then(|l| l.get(idx))
                    .and_then(Value::as_f64)
                    .map(|v| v.round() as i32)
                    .unwrap_or(0);
                let precip_chance = precips
                    .and_then(|p| p.get(idx))
                    .and_then(Value::as_f64)
                    .map(|v| v.round() as i32);

                days.push(DailyForecast {
                    date: date_str,
                    day_name,
                    condition: d_cond.to_string(),
                    icon: d_icon.to_string(),
                    high,
                    low,
                    precip_chance,
                });
            }
        }
    }

    Ok(WeatherDetail {
        location: location.to_string(),
        auto_detected,
        condition: condition.to_string(),
        icon: icon.to_string(),
        temperature,
        feels_like,
        humidity,
        wind_speed,
        temp_unit: temp_unit.to_string(),
        wind_unit: wind_unit.to_string(),
        days,
    })
}

pub struct WeatherPlugin {
    cache: WeatherCache,
    config: ConfigState,
}

impl WeatherPlugin {
    pub fn new(cache: WeatherCache, config: ConfigState) -> Self {
        Self { cache, config }
    }
}

impl Plugin for WeatherPlugin {
    fn name(&self) -> &'static str {
        "weather"
    }

    fn matches_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let lower = start.to_ascii_lowercase();
        lower == "wx" || lower.starts_with("wx ") || lower == "weather" || lower.starts_with("weather ")
    }

    fn supports_async_query(&self, _query: &str) -> bool {
        false
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let start = query.trim_start();
        let lower = start.to_ascii_lowercase();
        let rest = if lower.starts_with("weather ") {
            start[8..].trim()
        } else if lower == "weather" {
            ""
        } else if lower.starts_with("wx ") {
            start[3..].trim()
        } else {
            ""
        };

        let cfg = self.config.snapshot();
        let default_label = if cfg.weather_city.trim().is_empty() {
            "Current Location (Auto)".to_string()
        } else {
            cfg.weather_city.trim().to_string()
        };

        let (title, payload) = if rest.is_empty() {
            (
                format!("Weather Forecast — {default_label}"),
                "weather:fetch:".to_string(),
            )
        } else {
            (
                format!("Weather Forecast — {rest}"),
                format!("weather:fetch:{rest}"),
            )
        };

        vec![LauncherItem {
            id: format!("weather:{rest}"),
            category: LauncherCategory::Weather,
            title,
            subtitle: Some("Open-Meteo live forecast & 5-day outlook (zero API key) · ↵ Open".to_string()),
            icon: None,
            score: 975,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload,
            },
        }]
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        let items = self.query_local(query);
        Box::pin(async move { Ok(items) })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if let Some(city) = payload.strip_prefix("weather:fetch:") {
                let city_opt = if city.trim().is_empty() { None } else { Some(city.trim()) };
                let detail = fetch_weather_detail(&self.cache, &self.config, city_opt).await?;
                return Ok(PluginExecutionResult::done(format!(
                    "{}: {}{} · {}",
                    detail.location, detail.temperature, detail.temp_unit, detail.condition
                )));
            }
            Err(format!("Unknown weather action: {payload}"))
        })
    }

    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            let city_opt = if command.trim().is_empty() {
                None
            } else {
                Some(command.trim())
            };
            let detail = fetch_weather_detail(&self.cache, &self.config, city_opt).await?;
            Ok(PluginExecutionResult::done(format!(
                "{}: {}{} · {}",
                detail.location, detail.temperature, detail.temp_unit, detail.condition
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_open_meteo_forecast_payload() {
        let sample = json!({
            "current": {
                "temperature_2m": 74.6,
                "apparent_temperature": 76.2,
                "relative_humidity_2m": 62,
                "weather_code": 2,
                "wind_speed_10m": 8.4
            },
            "daily": {
                "time": ["2026-12-20", "2026-12-21"],
                "weather_code": [2, 61],
                "temperature_2m_max": [79.1, 72.4],
                "temperature_2m_min": [61.3, 58.9],
                "precipitation_probability_max": [10, 70]
            }
        });

        let detail = parse_open_meteo_response("Orlando, FL", true, "°F", "mph", &sample)
            .expect("parse weather");
        assert_eq!(detail.temperature, 75);
        assert_eq!(detail.feels_like, 76);
        assert_eq!(detail.condition, "Partly Cloudy");
        assert!(detail.auto_detected);
        assert_eq!(detail.days.len(), 2);
        assert_eq!(detail.days[0].day_name, "Today");
        assert_eq!(detail.days[1].precip_chance, Some(70));
    }
}
