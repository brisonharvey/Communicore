use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

const THEMEPARKS_BASE: &str = "https://api.themeparks.wiki/v1/entity";
const LIVE_CACHE_TTL: Duration = Duration::from_secs(180);
const SCHEDULE_CACHE_TTL: Duration = Duration::from_secs(900);

fn disney_http_client() -> Result<&'static reqwest::Client, String> {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisneyPark {
    pub code: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub resort: &'static str,
    pub entity_id: &'static str,
    pub tz: Tz,
}

pub const DISNEY_PARKS: &[DisneyPark] = &[
    DisneyPark {
        code: "epcot",
        name: "EPCOT",
        short_name: "EPCOT",
        resort: "Walt Disney World",
        entity_id: "47f90d2c-e191-4239-a466-5892ef59a88b",
        tz: chrono_tz::America::New_York,
    },
    DisneyPark {
        code: "mk",
        name: "Magic Kingdom Park",
        short_name: "Magic Kingdom",
        resort: "Walt Disney World",
        entity_id: "75ea578a-adc8-4116-a54d-dccb60765ef9",
        tz: chrono_tz::America::New_York,
    },
    DisneyPark {
        code: "hs",
        name: "Disney's Hollywood Studios",
        short_name: "Hollywood Studios",
        resort: "Walt Disney World",
        entity_id: "288747d1-8b4f-4a64-867e-ea7c9b27bad8",
        tz: chrono_tz::America::New_York,
    },
    DisneyPark {
        code: "ak",
        name: "Disney's Animal Kingdom",
        short_name: "Animal Kingdom",
        resort: "Walt Disney World",
        entity_id: "1c84a229-8862-4648-9c71-378ddd2c7693",
        tz: chrono_tz::America::New_York,
    },
    DisneyPark {
        code: "dl",
        name: "Disneyland Park",
        short_name: "Disneyland",
        resort: "Disneyland Resort",
        entity_id: "7340550b-c14d-4def-80bb-acdb51d49a66",
        tz: chrono_tz::America::Los_Angeles,
    },
    DisneyPark {
        code: "dca",
        name: "Disney California Adventure",
        short_name: "California Adventure",
        resort: "Disneyland Resort",
        entity_id: "832fcd51-ea19-4e77-85c7-75d5843b127c",
        tz: chrono_tz::America::Los_Angeles,
    },
];

pub fn find_park(code: &str) -> Option<&'static DisneyPark> {
    let lower = code.trim().to_ascii_lowercase();
    match lower.as_str() {
        "epcot" | "ep" => Some(&DISNEY_PARKS[0]),
        "mk" | "magic" => Some(&DISNEY_PARKS[1]),
        "hs" | "dhs" | "hollywood" => Some(&DISNEY_PARKS[2]),
        "ak" | "dak" | "animal" => Some(&DISNEY_PARKS[3]),
        "dl" | "dlr" | "disneyland" => Some(&DISNEY_PARKS[4]),
        "dca" => Some(&DISNEY_PARKS[5]),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisneyAttraction {
    pub name: String,
    pub park_name: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_minutes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub single_rider_minutes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lightning_lane: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisneyShow {
    pub name: String,
    pub status: String,
    pub times: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisneyParkDetail {
    pub park_code: String,
    pub park_name: String,
    pub resort: String,
    pub local_date: String,
    pub regular_hours: String,
    pub extra_hours: Vec<String>,
    pub lightning_lane_prices: Vec<String>,
    pub operating_count: usize,
    pub down_count: usize,
    pub attractions: Vec<DisneyAttraction>,
    pub shows: Vec<DisneyShow>,
}

#[derive(Debug, Clone)]
struct CachedLive {
    fetched_at: Instant,
    attractions: Vec<DisneyAttraction>,
    shows: Vec<DisneyShow>,
}

#[derive(Debug, Clone)]
struct CachedSchedule {
    fetched_at: Instant,
    local_date: String,
    regular_hours: String,
    extra_hours: Vec<String>,
    lightning_lane_prices: Vec<String>,
}

#[derive(Clone, Default)]
pub struct DisneyCache {
    live: Arc<RwLock<HashMap<&'static str, CachedLive>>>,
    schedule: Arc<RwLock<HashMap<&'static str, CachedSchedule>>>,
}

fn format_iso_clock(iso: &str, tz: Tz) -> Option<String> {
    let dt = DateTime::parse_from_rfc3339(iso).ok()?;
    Some(
        dt.with_timezone(&tz)
            .format("%-I:%M %p")
            .to_string(),
    )
}

fn format_status(raw: &str) -> String {
    match raw.trim().to_ascii_uppercase().as_str() {
        "OPERATING" => "Operating".to_string(),
        "DOWN" => "Down".to_string(),
        "CLOSED" => "Closed".to_string(),
        "REFURBISHMENT" => "Refurbishment".to_string(),
        other if !other.is_empty() => other.to_string(),
        _ => "Unknown".to_string(),
    }
}

fn parse_lightning_lane(queue: &Value, tz: Tz) -> Option<String> {
    for key in ["RETURN_TIME", "PAID_RETURN_TIME"] {
        let Some(ll) = queue.get(key) else {
            continue;
        };
        let state = ll.get("state").and_then(Value::as_str).unwrap_or("");
        if let Some(start) = ll
            .get("returnStart")
            .and_then(Value::as_str)
            .and_then(|s| format_iso_clock(s, tz))
        {
            let prefix = if key == "PAID_RETURN_TIME" { "LL$" } else { "LL" };
            return Some(format!("{prefix} {start}"));
        }
        if state.eq_ignore_ascii_case("FINISHED") {
            return Some("LL Sold Out".to_string());
        }
    }
    None
}

pub fn parse_live_payload(
    park: &DisneyPark,
    body: &Value,
) -> (Vec<DisneyAttraction>, Vec<DisneyShow>) {
    let mut attractions = Vec::new();
    let mut shows = Vec::new();

    let Some(entries) = body.get("liveData").and_then(Value::as_array) else {
        return (attractions, shows);
    };

    for item in entries {
        let entity_type = item
            .get("entityType")
            .and_then(Value::as_str)
            .unwrap_or("");
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let status_raw = item.get("status").and_then(Value::as_str).unwrap_or("CLOSED");
        let status = format_status(status_raw);

        if entity_type == "ATTRACTION" {
            let queue = item.get("queue");
            let wait_minutes = queue
                .and_then(|q| q.get("STANDBY"))
                .and_then(|s| s.get("waitTime"))
                .and_then(Value::as_i64);
            let single_rider_minutes = queue
                .and_then(|q| q.get("SINGLE_RIDER"))
                .and_then(|s| s.get("waitTime"))
                .and_then(Value::as_i64);
            let lightning_lane = queue.and_then(|q| parse_lightning_lane(q, park.tz));

            attractions.push(DisneyAttraction {
                name,
                park_name: park.short_name.to_string(),
                status,
                wait_minutes,
                single_rider_minutes,
                lightning_lane,
            });
        } else if entity_type == "SHOW" {
            let cutoff = Utc::now() - chrono::Duration::minutes(15);
            let parsed_times: Vec<(DateTime<Utc>, String)> = item
                .get("showtimes")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|st| {
                            let raw = st.get("startTime").and_then(Value::as_str)?;
                            let dt = DateTime::parse_from_rfc3339(raw).ok()?.with_timezone(&Utc);
                            let label = format_iso_clock(raw, park.tz)?;
                            Some((dt, label))
                        })
                        .collect()
                })
                .unwrap_or_default();

            let upcoming: Vec<String> = parsed_times
                .iter()
                .filter(|(dt, _)| *dt >= cutoff)
                .map(|(_, label)| label.clone())
                .take(8)
                .collect();
            let times = if upcoming.is_empty() {
                parsed_times.into_iter().map(|(_, label)| label).take(8).collect()
            } else {
                upcoming
            };

            if !times.is_empty() {
                shows.push(DisneyShow {
                    name,
                    status,
                    times,
                });
            }
        }
    }

    // Sort attractions: Operating w/ wait time (highest first), then Down, then Operating (no posted wait), then Closed/Refurb
    attractions.sort_by(|a, b| {
        let rank = |x: &DisneyAttraction| -> (u8, i64) {
            if x.status == "Operating" {
                if let Some(w) = x.wait_minutes {
                    return (0, -w);
                }
                return (2, 0);
            }
            if x.status == "Down" {
                return (1, 0);
            }
            (3, 0)
        };
        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
    });

    shows.sort_by(|a, b| a.name.cmp(&b.name));
    (attractions, shows)
}

pub fn parse_schedule_payload(
    park: &DisneyPark,
    today_iso: &str,
    body: &Value,
) -> (String, Vec<String>, Vec<String>) {
    let mut regular_hours = "Check park calendar".to_string();
    let mut extra_hours = Vec::new();
    let mut ll_prices = Vec::new();

    let Some(entries) = body.get("schedule").and_then(Value::as_array) else {
        return (regular_hours, extra_hours, ll_prices);
    };

    for entry in entries {
        let date = entry.get("date").and_then(Value::as_str).unwrap_or("");
        if date != today_iso {
            continue;
        }
        let kind = entry.get("type").and_then(Value::as_str).unwrap_or("");
        let open = entry
            .get("openingTime")
            .and_then(Value::as_str)
            .and_then(|s| format_iso_clock(s, park.tz));
        let close = entry
            .get("closingTime")
            .and_then(Value::as_str)
            .and_then(|s| format_iso_clock(s, park.tz));

        if kind == "OPERATING" {
            if let (Some(o), Some(c)) = (open, close) {
                regular_hours = format!("{o} – {c}");
            }
            if let Some(purchases) = entry.get("purchases").and_then(Value::as_array) {
                for p in purchases.iter().take(4) {
                    let pname = p.get("name").and_then(Value::as_str).unwrap_or("");
                    let price = p
                        .get("price")
                        .and_then(|pr| pr.get("formatted"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !pname.is_empty() && !price.is_empty() {
                        let short_label = pname
                            .strip_prefix("Lightning Lane for ")
                            .unwrap_or(pname);
                        ll_prices.push(format!("{short_label} · {price}"));
                    }
                }
            }
        } else if let (Some(o), Some(c)) = (open, close) {
            let desc = entry
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or(kind);
            extra_hours.push(format!("{desc}: {o} – {c}"));
        }
    }

    (regular_hours, extra_hours, ll_prices)
}

async fn get_park_live(
    cache: &DisneyCache,
    park: &'static DisneyPark,
) -> Result<(Vec<DisneyAttraction>, Vec<DisneyShow>), String> {
    if let Ok(guard) = cache.live.read() {
        if let Some(hit) = guard.get(park.code) {
            if hit.fetched_at.elapsed() < LIVE_CACHE_TTL {
                return Ok((hit.attractions.clone(), hit.shows.clone()));
            }
        }
    }

    let client = disney_http_client()?;

    let url = format!("{THEMEPARKS_BASE}/{}/live", park.entity_id);
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|err| format!("Failed contacting ThemeParks.wiki: {err}"))?;

    if !resp.status().is_success() {
        return Err(format!("ThemeParks.wiki live HTTP {}", resp.status()));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|err| format!("Invalid ThemeParks.wiki JSON: {err}"))?;

    let (attractions, shows) = parse_live_payload(park, &body);
    if let Ok(mut guard) = cache.live.write() {
        guard.insert(
            park.code,
            CachedLive {
                fetched_at: Instant::now(),
                attractions: attractions.clone(),
                shows: shows.clone(),
            },
        );
    }
    Ok((attractions, shows))
}

async fn get_park_schedule(
    cache: &DisneyCache,
    park: &'static DisneyPark,
) -> CachedSchedule {
    let today_iso = Utc::now()
        .with_timezone(&park.tz)
        .format("%Y-%m-%d")
        .to_string();

    if let Ok(guard) = cache.schedule.read() {
        if let Some(hit) = guard.get(park.code) {
            if hit.fetched_at.elapsed() < SCHEDULE_CACHE_TTL && hit.local_date == today_iso {
                return hit.clone();
            }
        }
    }

    let fallback = CachedSchedule {
        fetched_at: Instant::now(),
        local_date: today_iso.clone(),
        regular_hours: "Hours unavailable".to_string(),
        extra_hours: Vec::new(),
        lightning_lane_prices: Vec::new(),
    };

    let Ok(client) = disney_http_client() else {
        return fallback;
    };

    let url = format!("{THEMEPARKS_BASE}/{}/schedule", park.entity_id);
    let Ok(resp) = client.get(&url).send().await else {
        return fallback;
    };
    if !resp.status().is_success() {
        return fallback;
    }
    let Ok(body) = resp.json::<Value>().await else {
        return fallback;
    };

    let (regular_hours, extra_hours, lightning_lane_prices) =
        parse_schedule_payload(park, &today_iso, &body);
    let entry = CachedSchedule {
        fetched_at: Instant::now(),
        local_date: today_iso,
        regular_hours,
        extra_hours,
        lightning_lane_prices,
    };

    if let Ok(mut guard) = cache.schedule.write() {
        guard.insert(park.code, entry.clone());
    }
    entry
}

pub async fn fetch_park_detail(
    cache: &DisneyCache,
    park_code: &str,
) -> Result<DisneyParkDetail, String> {
    let park = find_park(park_code)
        .ok_or_else(|| format!("Unknown Disney park code: {park_code}"))?;

    let (live_res, sched) = tokio::join!(get_park_live(cache, park), get_park_schedule(cache, park));
    let (attractions, shows) = live_res?;

    let operating_count = attractions.iter().filter(|a| a.status == "Operating").count();
    let down_count = attractions.iter().filter(|a| a.status == "Down").count();

    Ok(DisneyParkDetail {
        park_code: park.code.to_string(),
        park_name: park.name.to_string(),
        resort: park.resort.to_string(),
        local_date: sched.local_date,
        regular_hours: sched.regular_hours,
        extra_hours: sched.extra_hours,
        lightning_lane_prices: sched.lightning_lane_prices,
        operating_count,
        down_count,
        attractions,
        shows,
    })
}

/// Returns `(specific_park_opt, search_all_us_parks, rest)`.
fn parse_disney_query(query: &str) -> Option<(Option<&'static DisneyPark>, bool, &str)> {
    let start = query.trim_start();
    let lower = start.to_ascii_lowercase();

    for (prefix, park, all_us) in [
        ("epcot", Some(&DISNEY_PARKS[0]), false),
        ("ep", Some(&DISNEY_PARKS[0]), false),
        ("mk", Some(&DISNEY_PARKS[1]), false),
        ("magic", Some(&DISNEY_PARKS[1]), false),
        ("hs", Some(&DISNEY_PARKS[2]), false),
        ("dhs", Some(&DISNEY_PARKS[2]), false),
        ("hollywood", Some(&DISNEY_PARKS[2]), false),
        ("ak", Some(&DISNEY_PARKS[3]), false),
        ("dak", Some(&DISNEY_PARKS[3]), false),
        ("animal", Some(&DISNEY_PARKS[3]), false),
        ("dl", Some(&DISNEY_PARKS[4]), false),
        ("dlr", Some(&DISNEY_PARKS[4]), false),
        ("disneyland", Some(&DISNEY_PARKS[4]), false),
        ("dca", Some(&DISNEY_PARKS[5]), false),
        ("wdw", None, false),
        ("disney", None, true),
    ] {
        if lower == prefix {
            return Some((park, all_us, ""));
        }
        if lower.starts_with(prefix) && start.as_bytes().get(prefix.len()) == Some(&b' ') {
            return Some((park, all_us, start[prefix.len() + 1..].trim()));
        }
    }
    None
}

fn attraction_to_item(attr: &DisneyAttraction, park_code: &str, score: i32) -> LauncherItem {
    let wait_badge = if attr.status == "Down" {
        "DOWN".to_string()
    } else if attr.status == "Refurbishment" {
        "REFURB".to_string()
    } else if attr.status == "Closed" {
        "Closed".to_string()
    } else if let Some(w) = attr.wait_minutes {
        format!("{w} min")
    } else {
        "Operating".to_string()
    };

    let mut meta_parts = vec![attr.park_name.clone(), attr.status.clone()];
    if let Some(sr) = attr.single_rider_minutes {
        meta_parts.push(format!("Single Rider {sr}m"));
    }
    if let Some(ll) = &attr.lightning_lane {
        meta_parts.push(ll.clone());
    }
    meta_parts.push("↵ Park dashboard".to_string());

    LauncherItem {
        id: format!("disney:ride:{park_code}:{}", attr.name),
        category: LauncherCategory::Disney,
        title: format!("{} — {wait_badge}", attr.name),
        subtitle: Some(meta_parts.join(" · ")),
        icon: None,
        score,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::Plugin,
            payload: format!("disney:park:{park_code}"),
        },
    }
}

pub struct DisneyPlugin {
    cache: DisneyCache,
}

impl DisneyPlugin {
    pub fn new(cache: DisneyCache) -> Self {
        Self { cache }
    }
}

impl Plugin for DisneyPlugin {
    fn name(&self) -> &'static str {
        "disney"
    }

    fn matches_query(&self, query: &str) -> bool {
        parse_disney_query(query).is_some()
    }

    fn supports_async_query(&self, query: &str) -> bool {
        let Some((park, _all_us, rest)) = parse_disney_query(query) else {
            return false;
        };
        // Live ride/show search when filtering, or live park preview when a specific park is typed
        park.is_some() || !rest.is_empty()
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let Some((park_opt, all_us, rest)) = parse_disney_query(query) else {
            return Vec::new();
        };

        if let Some(park) = park_opt {
            return vec![LauncherItem {
                id: format!("disney:park:{}", park.code),
                category: LauncherCategory::Disney,
                title: format!("{} — Live Wait Times & Hours", park.name),
                subtitle: Some(format!(
                    "{} · ↵ Open live dashboard (Powered by ThemeParks.wiki)",
                    park.resort
                )),
                icon: None,
                score: 990,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: format!("disney:park:{}", park.code),
                },
            }];
        }

        if !rest.is_empty() {
            let scope = if all_us { "Disney US Parks" } else { "Walt Disney World" };
            return vec![LauncherItem {
                id: "disney:searching".to_string(),
                category: LauncherCategory::Disney,
                title: format!("Searching {scope} for \"{rest}\"…"),
                subtitle: Some("Fetching live ThemeParks.wiki wait times".to_string()),
                icon: None,
                score: 960,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: "disney:noop".to_string(),
                },
            }];
        }

        // Bare `wdw` / `disney`: list all 6 US Disney parks
        DISNEY_PARKS
            .iter()
            .enumerate()
            .map(|(idx, p)| LauncherItem {
                id: format!("disney:park:{}", p.code),
                category: LauncherCategory::Disney,
                title: p.name.to_string(),
                subtitle: Some(format!(
                    "{} · Shortcut `{}` · ↵ Live hours, showtimes & waits",
                    p.resort, p.code
                )),
                icon: None,
                score: 970 - idx as i32,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: format!("disney:park:{}", p.code),
                },
            })
            .collect()
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        Box::pin(async move {
            let Some((park_opt, all_us, rest)) = parse_disney_query(query) else {
                return Ok(Vec::new());
            };
            let needle = rest.to_ascii_lowercase();

            if let Some(park) = park_opt {
                let mut items = vec![LauncherItem {
                    id: format!("disney:park:{}", park.code),
                    category: LauncherCategory::Disney,
                    title: format!("{} — Open Full Park Dashboard", park.name),
                    subtitle: Some(format!(
                        "{} · Hours, showtimes, LL pricing & all wait times · ↵ Open",
                        park.resort
                    )),
                    icon: None,
                    score: 995,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Plugin,
                        payload: format!("disney:park:{}", park.code),
                    },
                }];

                let (attractions, shows) = get_park_live(&self.cache, park).await?;
                let matched_rides: Vec<&DisneyAttraction> = attractions
                    .iter()
                    .filter(|a| needle.is_empty() || a.name.to_ascii_lowercase().contains(&needle))
                    .take(if needle.is_empty() { 8 } else { 12 })
                    .collect();

                for (idx, ride) in matched_rides.into_iter().enumerate() {
                    items.push(attraction_to_item(ride, park.code, 960 - idx as i32));
                }

                if !needle.is_empty() {
                    for (idx, show) in shows
                        .iter()
                        .filter(|s| s.name.to_ascii_lowercase().contains(&needle))
                        .take(4)
                        .enumerate()
                    {
                        items.push(LauncherItem {
                            id: format!("disney:show:{}:{}", park.code, show.name),
                            category: LauncherCategory::Disney,
                            title: format!("{} (Show)", show.name),
                            subtitle: Some(format!(
                                "{} · {} · ↵ Park dashboard",
                                park.short_name,
                                show.times.join(", ")
                            )),
                            icon: None,
                            score: 910 - idx as i32,
                            requires_confirm: None,
                            action: LauncherAction {
                                action_type: LauncherActionType::Plugin,
                                payload: format!("disney:park:{}", park.code),
                            },
                        });
                    }
                }

                return Ok(items);
            }

            // Cross-park search (`wdw guardians`, `disney rise`)
            let search_parks = if all_us { DISNEY_PARKS } else { &DISNEY_PARKS[0..4] };
            let results = futures_util::future::join_all(
                search_parks.iter().map(|p| async move { (p, get_park_live(&self.cache, p).await) }),
            )
            .await;

            let mut matched: Vec<LauncherItem> = Vec::new();
            for (park, res) in results {
                let Ok((attractions, _shows)) = res else {
                    continue;
                };
                for ride in attractions
                    .iter()
                    .filter(|a| a.name.to_ascii_lowercase().contains(&needle))
                {
                    let boost = if ride.status == "Operating" { 20 } else { 0 };
                    matched.push(attraction_to_item(ride, park.code, 940 + boost));
                }
            }

            matched.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
            matched.truncate(14);

            if matched.is_empty() {
                let scope = if all_us { "Disney US parks" } else { "WDW" };
                return Ok(vec![LauncherItem {
                    id: "disney:nomatch".to_string(),
                    category: LauncherCategory::Disney,
                    title: format!("No {scope} attractions matching \"{rest}\""),
                    subtitle: Some("Try `epcot`, `mk`, `hs`, `ak`, `dl`, or `dca`".to_string()),
                    icon: None,
                    score: 900,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Plugin,
                        payload: "disney:noop".to_string(),
                    },
                }]);
            }

            Ok(matched)
        })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if payload == "disney:noop" {
                return Ok(PluginExecutionResult::keep_open_and_refresh(
                    "Type a park or attraction name",
                ));
            }
            if let Some(code) = payload.strip_prefix("disney:park:") {
                let detail = fetch_park_detail(&self.cache, code).await?;
                return Ok(PluginExecutionResult::done(format!(
                    "{}: {} ({} operating, {} down)",
                    detail.park_name, detail.regular_hours, detail.operating_count, detail.down_count
                )));
            }
            Err(format!("Unknown Disney action: {payload}"))
        })
    }

    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            let code = if find_park(command).is_some() {
                command.trim()
            } else {
                "epcot"
            };
            let detail = fetch_park_detail(&self.cache, code).await?;
            Ok(PluginExecutionResult::done(format!(
                "{}: {} ({} operating)",
                detail.park_name, detail.regular_hours, detail.operating_count
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_themeparks_live_and_schedule_payloads() {
        let epcot = find_park("epcot").expect("epcot");
        let live = json!({
            "liveData": [
                {
                    "entityType": "ATTRACTION",
                    "name": "Guardians of the Galaxy: Cosmic Rewind",
                    "status": "OPERATING",
                    "queue": {
                        "STANDBY": { "waitTime": 75 },
                        "PAID_RETURN_TIME": { "state": "AVAILABLE", "returnStart": "2026-12-20T14:30:00-05:00" }
                    }
                },
                {
                    "entityType": "ATTRACTION",
                    "name": "Test Track",
                    "status": "DOWN",
                    "queue": {}
                },
                {
                    "entityType": "SHOW",
                    "name": "Luminous The Symphony of Us",
                    "status": "OPERATING",
                    "showtimes": [{ "startTime": "2026-12-20T21:00:00-05:00" }]
                }
            ]
        });

        let (rides, shows) = parse_live_payload(epcot, &live);
        assert_eq!(rides.len(), 2);
        assert_eq!(rides[0].wait_minutes, Some(75));
        assert_eq!(rides[0].lightning_lane.as_deref(), Some("LL$ 2:30 PM"));
        assert_eq!(rides[1].status, "Down");
        assert_eq!(shows.len(), 1);
        assert_eq!(shows[0].times, vec!["9:00 PM"]);

        let sched = json!({
            "schedule": [
                {
                    "date": "2026-12-20",
                    "type": "TICKETED_EVENT",
                    "description": "Early Entry",
                    "openingTime": "2026-12-20T08:30:00-05:00",
                    "closingTime": "2026-12-20T09:00:00-05:00"
                },
                {
                    "date": "2026-12-20",
                    "type": "OPERATING",
                    "openingTime": "2026-12-20T09:00:00-05:00",
                    "closingTime": "2026-12-20T21:00:00-05:00",
                    "purchases": [{
                        "name": "Lightning Lane Multi Pass",
                        "price": { "formatted": "$28.00" }
                    }]
                }
            ]
        });
        let (reg, extra, prices) = parse_schedule_payload(epcot, "2026-12-20", &sched);
        assert_eq!(reg, "9:00 AM – 9:00 PM");
        assert_eq!(extra, vec!["Early Entry: 8:30 AM – 9:00 AM"]);
        assert_eq!(prices, vec!["Lightning Lane Multi Pass · $28.00"]);
    }
}
