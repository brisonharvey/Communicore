use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FRANKFURTER_URL: &str = "https://api.frankfurter.dev/v1/latest?base=USD";
const FALLBACK_FX_URL: &str = "https://open.er-api.com/v6/latest/USD";
const REFRESH_INTERVAL_SECS: u64 = 6 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedRates {
    base: String,
    date: String,
    source: String,
    fetched_at: u64,
    rates: HashMap<String, f64>,
}

#[derive(Clone)]
pub struct CurrencyCache {
    inner: Arc<RwLock<CachedRates>>,
}

impl Default for CurrencyCache {
    fn default() -> Self {
        Self::load_or_fallback()
    }
}

impl CurrencyCache {
    pub fn load_or_fallback() -> Self {
        let initial = cache_file_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<CachedRates>(&raw).ok())
            .filter(|c| !c.rates.is_empty())
            .unwrap_or_else(fallback_rates);

        Self {
            inner: Arc::new(RwLock::new(initial)),
        }
    }

    pub fn spawn_background_refresh(&self) {
        let cache = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let stale = {
                    let now = now_unix();
                    cache
                        .inner
                        .read()
                        .map(|g| now.saturating_sub(g.fetched_at) >= REFRESH_INTERVAL_SECS)
                        .unwrap_or(true)
                };
                let mut next_sleep_secs = REFRESH_INTERVAL_SECS;
                if stale {
                    if let Ok(fresh) = fetch_live_rates().await {
                        if let Some(path) = cache_file_path() {
                            if let Some(parent) = path.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            if let Ok(json) = serde_json::to_string_pretty(&fresh) {
                                let tmp = path.with_extension("json.tmp");
                                if fs::write(&tmp, json).is_ok() {
                                    let _ = fs::rename(&tmp, &path);
                                } else {
                                    let _ = fs::remove_file(&tmp);
                                }
                            }
                        }
                        if let Ok(mut guard) = cache.inner.write() {
                            *guard = fresh;
                        }
                    } else {
                        // Retry sooner (5 min) when offline at boot or after transient failure
                        next_sleep_secs = 300;
                    }
                }
                tokio::time::sleep(Duration::from_secs(next_sleep_secs)).await;
            }
        });
    }

    /// Synchronously evaluates inline currency conversions such as:
    /// `100 usd to eur`, `$50 in jpy`, `€19.99 cad`, `= 45 usd to gbp`.
    pub fn evaluate(&self, raw_query: &str) -> Option<LauncherItem> {
        let parsed = parse_currency_query(raw_query)?;
        let guard = self.inner.read().ok()?;

        let from_rate = guard.rates.get(parsed.from.as_str()).copied()?;
        let to_rate = guard.rates.get(parsed.to.as_str()).copied()?;
        if from_rate <= 0.0 || to_rate <= 0.0 {
            return None;
        }

        let converted = (parsed.amount / from_rate) * to_rate;
        let unit_rate = to_rate / from_rate;
        let formatted_value = format_currency_amount(converted, &parsed.to);
        let title = format!("{formatted_value} {}", parsed.to);
        let formatted_input = format_input_amount(parsed.amount);

        Some(LauncherItem {
            id: format!("currency:{}:{}:{}", formatted_input, parsed.from, parsed.to),
            category: LauncherCategory::Currency,
            title: title.clone(),
            subtitle: Some(format!(
                "{formatted_input} {} · 1 {} = {:.4} {} ({} {}) · ↵ Copy",
                parsed.from, parsed.from, unit_rate, parsed.to, guard.source, guard.date
            )),
            icon: None,
            score: 1005,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: title,
            },
        })
    }
}

#[derive(Debug, PartialEq)]
struct ParsedCurrencyQuery {
    amount: f64,
    from: String,
    to: String,
}

fn map_currency_symbol(ch: char) -> Option<&'static str> {
    match ch {
        '$' => Some("USD"),
        '€' => Some("EUR"),
        '£' => Some("GBP"),
        '¥' => Some("JPY"),
        '₹' => Some("INR"),
        '₩' => Some("KRW"),
        _ => None,
    }
}

fn is_supported_code(code: &str) -> bool {
    matches!(
        code,
        "USD"
            | "EUR"
            | "GBP"
            | "JPY"
            | "CAD"
            | "AUD"
            | "CHF"
            | "CNY"
            | "INR"
            | "MXN"
            | "BRL"
            | "KRW"
            | "SEK"
            | "NOK"
            | "DKK"
            | "NZD"
            | "SGD"
            | "HKD"
            | "PLN"
            | "CZK"
            | "HUF"
            | "TRY"
            | "ZAR"
            | "ILS"
            | "THB"
            | "PHP"
            | "IDR"
            | "MYR"
            | "RON"
            | "BGN"
            | "ISK"
            | "TWD"
    )
}

fn parse_amount_token(raw: &str) -> Option<(f64, Option<&'static str>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut chars = trimmed.chars();
    let first = chars.next()?;
    let (sym_code, num_str) = if let Some(code) = map_currency_symbol(first) {
        (Some(code), chars.as_str())
    } else {
        (None, trimmed)
    };

    if num_str.is_empty() {
        return None;
    }

    // Also allow compact suffix like "100usd"
    let split_idx = num_str
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(num_str.len());
    let (digits_part, suffix_part) = num_str.split_at(split_idx);
    if digits_part.is_empty() {
        return None;
    }

    let cleaned = digits_part.replace(',', "");
    let amount: f64 = cleaned.parse().ok()?;
    if !amount.is_finite() || amount < 0.0 {
        return None;
    }

    if !suffix_part.is_empty() {
        let up = suffix_part.to_ascii_uppercase();
        if is_supported_code(&up) {
            return Some((amount, Some(intern_code(&up)?)));
        }
        return None;
    }

    Some((amount, sym_code))
}

fn intern_code(code: &str) -> Option<&'static str> {
    const CODES: &[&str] = &[
        "USD", "EUR", "GBP", "JPY", "CAD", "AUD", "CHF", "CNY", "INR", "MXN", "BRL", "KRW", "SEK",
        "NOK", "DKK", "NZD", "SGD", "HKD", "PLN", "CZK", "HUF", "TRY", "ZAR", "ILS", "THB", "PHP",
        "IDR", "MYR", "RON", "BGN", "ISK", "TWD",
    ];
    CODES.iter().copied().find(|&c| c == code)
}

fn parse_currency_query(raw: &str) -> Option<ParsedCurrencyQuery> {
    let trimmed = raw.trim().strip_prefix('=').unwrap_or(raw).trim();
    if trimmed.is_empty() {
        return None;
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() < 2 || tokens.len() > 4 {
        return None;
    }

    let (amount, embedded_from) = parse_amount_token(tokens[0])?;

    let (from_code, rest_idx) = if let Some(code) = embedded_from {
        (code.to_string(), 1)
    } else {
        let up = tokens.get(1)?.to_ascii_uppercase();
        if !is_supported_code(&up) {
            return None;
        }
        (up, 2)
    };

    let remaining = tokens.get(rest_idx..)?;
    let to_raw = match remaining {
        [connector, target]
            if connector.eq_ignore_ascii_case("to")
                || connector.eq_ignore_ascii_case("in")
                || *connector == "->" =>
        {
            *target
        }
        [target] => *target,
        _ => return None,
    };

    let to_code = if to_raw.chars().count() == 1 {
        map_currency_symbol(to_raw.chars().next()?)?.to_string()
    } else {
        let up = to_raw.to_ascii_uppercase();
        if !is_supported_code(&up) {
            return None;
        }
        up
    };

    if from_code == to_code {
        return None;
    }

    Some(ParsedCurrencyQuery {
        amount,
        from: from_code,
        to: to_code,
    })
}

fn format_currency_amount(val: f64, code: &str) -> String {
    let decimals = match code {
        "JPY" | "KRW" | "HUF" | "ISK" => 0,
        _ => 2,
    };
    let raw = format!("{val:.decimals$}");
    add_thousands_separators(&raw)
}

fn format_input_amount(val: f64) -> String {
    if val.fract() == 0.0 {
        add_thousands_separators(&format!("{val:.0}"))
    } else {
        let s = format!("{val:.4}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        add_thousands_separators(trimmed)
    }
}

fn add_thousands_separators(num: &str) -> String {
    let (int_part, frac_part) = match num.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (num, None),
    };
    let mut out = String::with_capacity(num.len() + 4);
    let chars: Vec<char> = int_part.chars().collect();
    for (idx, ch) in chars.iter().enumerate() {
        if idx > 0 && (chars.len() - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*ch);
    }
    if let Some(frac) = frac_part {
        out.push('.');
        out.push_str(frac);
    }
    out
}

fn cache_file_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("communicore").join("fx_rates.json"));
    }
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(|home| PathBuf::from(home).join(".cache").join("communicore").join("fx_rates.json"))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fallback_rates() -> CachedRates {
    let pairs: &[(&str, f64)] = &[
        ("USD", 1.0),
        ("EUR", 0.92),
        ("GBP", 0.79),
        ("JPY", 152.0),
        ("CAD", 1.39),
        ("AUD", 1.53),
        ("CHF", 0.88),
        ("CNY", 7.22),
        ("INR", 84.5),
        ("MXN", 20.1),
        ("BRL", 5.85),
        ("KRW", 1390.0),
        ("SEK", 10.7),
        ("NOK", 11.0),
        ("DKK", 6.88),
        ("NZD", 1.68),
        ("SGD", 1.34),
        ("HKD", 7.78),
        ("PLN", 4.02),
        ("CZK", 23.4),
        ("HUF", 378.0),
        ("TRY", 34.5),
        ("ZAR", 18.1),
        ("ILS", 3.72),
        ("THB", 34.4),
        ("PHP", 58.6),
        ("IDR", 15850.0),
        ("MYR", 4.44),
        ("RON", 4.58),
        ("BGN", 1.80),
        ("ISK", 138.0),
        ("TWD", 32.4),
    ];
    let rates = pairs.iter().map(|&(k, v)| (k.to_string(), v)).collect();
    CachedRates {
        base: "USD".to_string(),
        date: "offline".to_string(),
        source: "Cached".to_string(),
        fetched_at: 0,
        rates,
    }
}

async fn fetch_live_rates() -> Result<CachedRates, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|err| format!("FX HTTP client error: {err}"))?;

    // Primary: Frankfurter (ECB daily rates, zero API key)
    if let Ok(resp) = client.get(FRANKFURTER_URL).send().await {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(map) = val.get("rates").and_then(|v| v.as_object()) {
                    let mut rates = HashMap::new();
                    rates.insert("USD".to_string(), 1.0);
                    for (k, v) in map {
                        if let Some(num) = v.as_f64() {
                            rates.insert(k.to_ascii_uppercase(), num);
                        }
                    }
                    let date = val
                        .get("date")
                        .and_then(|v| v.as_str())
                        .unwrap_or("latest")
                        .to_string();
                    if rates.len() > 5 {
                        return Ok(CachedRates {
                            base: "USD".to_string(),
                            date,
                            source: "ECB".to_string(),
                            fetched_at: now_unix(),
                            rates,
                        });
                    }
                }
            }
        }
    }

    // Fallback: open.er-api.com (zero API key)
    let resp = client
        .get(FALLBACK_FX_URL)
        .send()
        .await
        .map_err(|err| format!("FX fallback error: {err}"))?;
    if !resp.status().is_success() {
        return Err(format!("FX fallback HTTP {}", resp.status()));
    }
    let val = resp
        .json::<serde_json::Value>()
        .await
        .map_err(|err| format!("FX parse error: {err}"))?;
    let map = val
        .get("rates")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "Missing rates in fallback FX response".to_string())?;
    let mut rates = HashMap::new();
    for (k, v) in map {
        if let Some(num) = v.as_f64() {
            rates.insert(k.to_ascii_uppercase(), num);
        }
    }
    rates.insert("USD".to_string(), 1.0);
    Ok(CachedRates {
        base: "USD".to_string(),
        date: "latest".to_string(),
        source: "ER-API".to_string(),
        fetched_at: now_unix(),
        rates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_natural_currency_queries() {
        assert_eq!(
            parse_currency_query("100 usd to eur"),
            Some(ParsedCurrencyQuery {
                amount: 100.0,
                from: "USD".into(),
                to: "EUR".into(),
            })
        );
        assert_eq!(
            parse_currency_query("$50 in jpy"),
            Some(ParsedCurrencyQuery {
                amount: 50.0,
                from: "USD".into(),
                to: "JPY".into(),
            })
        );
        assert_eq!(
            parse_currency_query("€1,250.50 cad"),
            Some(ParsedCurrencyQuery {
                amount: 1250.5,
                from: "EUR".into(),
                to: "CAD".into(),
            })
        );
        assert!(parse_currency_query("100 usd to usd").is_none());
        assert!(parse_currency_query("firefox").is_none());
    }

    #[test]
    fn converts_using_offline_fallback_rates() {
        let cache = CurrencyCache {
            inner: Arc::new(RwLock::new(fallback_rates())),
        };
        let item = cache.evaluate("100 usd to eur").expect("should convert");
        assert_eq!(item.category, LauncherCategory::Currency);
        assert_eq!(item.title, "92.00 EUR");
        assert_eq!(item.action.action_type, LauncherActionType::Copy);
    }
}
