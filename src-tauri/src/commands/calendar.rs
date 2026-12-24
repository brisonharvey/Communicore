use crate::commands::notes::resolve_notes_path;
use crate::config::ConfigState;
use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::security::secrets::{self, SecretKey};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use chrono::{DateTime, Datelike, Duration as ChronoDuration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;
use std::fs;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

const CALENDAR_CACHE_TTL: Duration = Duration::from_secs(300);

fn calendar_http_client() -> Result<&'static reqwest::Client, String> {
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
pub struct CalendarEvent {
    pub summary: String,
    pub start: DateTime<Local>,
    pub end: Option<DateTime<Local>>,
    pub all_day: bool,
    pub location: Option<String>,
    pub join_url: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeCalendarSummary {
    pub title: String,
    pub time_label: String,
    pub join_url: Option<String>,
}

type CachedCalendarList = Option<(Instant, Vec<CalendarEvent>)>;

#[derive(Clone, Default)]
pub struct CalendarCache {
    cached: Arc<RwLock<CachedCalendarList>>,
}

impl CalendarCache {
    pub fn invalidate(&self) {
        if let Ok(mut guard) = self.cached.write() {
            *guard = None;
        }
    }

    pub fn next_upcoming_cached(&self) -> Option<HomeCalendarSummary> {
        let now = Local::now();
        let guard = self.cached.read().ok()?;
        let (_, events) = guard.as_ref()?;
        let next = events
            .iter()
            .filter(|ev| ev.end.unwrap_or(ev.start) >= now)
            .min_by_key(|ev| ev.start)?;
        let time_label = if next.all_day {
            "All day".to_string()
        } else if next.start.date_naive() == now.date_naive() {
            next.start.format("%-I:%M %p").to_string()
        } else {
            next.start.format("%a %-I:%M %p").to_string()
        };
        Some(HomeCalendarSummary {
            title: next.summary.clone(),
            time_label,
            join_url: next.join_url.clone(),
        })
    }
}

fn unfold_ics_lines(raw: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.replace("\r\n", "\n").lines() {
        if let Some(cont) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(cont);
                continue;
            }
        }
        lines.push(line.to_string());
    }
    lines
}

fn unescape_ics_text(raw: &str) -> String {
    raw.replace("\\n", " ")
        .replace("\\N", " ")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
        .trim()
        .to_string()
}

fn parse_ics_datetime(params: &str, val: &str) -> Option<(DateTime<Local>, bool)> {
    let clean = val.trim();

    // All-day date (`YYYYMMDD`)
    if clean.len() == 8 && clean.chars().all(|c| c.is_ascii_digit()) {
        let date = NaiveDate::parse_from_str(clean, "%Y%m%d").ok()?;
        let ndt = date.and_hms_opt(0, 0, 0)?;
        let dt = Local.from_local_datetime(&ndt).earliest()?;
        return Some((dt, true));
    }

    // UTC timestamp (`YYYYMMDDTHHMMSSZ`)
    if let Some(without_z) = clean.strip_suffix('Z') {
        let ndt = NaiveDateTime::parse_from_str(without_z, "%Y%m%dT%H%M%S").ok()?;
        let utc_dt = DateTime::<Utc>::from_naive_utc_and_offset(ndt, Utc);
        return Some((utc_dt.with_timezone(&Local), false));
    }

    // Timestamp with optional TZID param (`DTSTART;TZID=America/New_York:20261221T140000`)
    let ndt = NaiveDateTime::parse_from_str(clean, "%Y%m%dT%H%M%S").ok()?;
    for part in params.split(';') {
        if let Some(tz_name) = part
            .strip_prefix("TZID=")
            .or_else(|| part.strip_prefix("tzid="))
        {
            if let Ok(tz) = tz_name.trim_matches('"').parse::<Tz>() {
                if let Some(tz_dt) = tz.from_local_datetime(&ndt).earliest() {
                    return Some((tz_dt.with_timezone(&Local), false));
                }
            }
        }
    }

    let local_dt = Local.from_local_datetime(&ndt).earliest()?;
    Some((local_dt, false))
}

fn extract_meeting_url(text: &str) -> Option<String> {
    const HOSTS: &[&str] = &[
        "meet.google.com/",
        "zoom.us/j/",
        "zoom.us/my/",
        "teams.microsoft.com/l/meetup-join/",
        "webex.com/",
    ];
    for token in text.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| {
            matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';')
        });
        if (cleaned.starts_with("https://") || cleaned.starts_with("http://"))
            && HOSTS.iter().any(|h| cleaned.contains(h))
        {
            return Some(cleaned.to_string());
        }
    }
    None
}

/// Parses RFC 5545 `.ics` data into upcoming events within `[now - 1h, now + 7d]`.
pub fn parse_ics_events(raw: &str, now: DateTime<Local>) -> Vec<CalendarEvent> {
    let window_start = now - ChronoDuration::hours(1);
    let window_end = now + ChronoDuration::days(7);
    let mut events = Vec::new();

    let mut in_event = false;
    let mut summary = String::new();
    let mut start: Option<(DateTime<Local>, bool)> = None;
    let mut end: Option<DateTime<Local>> = None;
    let mut location: Option<String> = None;
    let mut description = String::new();
    let mut explicit_url: Option<String> = None;
    let mut rrule: Option<String> = None;

    for line in unfold_ics_lines(raw) {
        let trimmed = line.trim();
        if trimmed == "BEGIN:VEVENT" {
            in_event = true;
            summary.clear();
            start = None;
            end = None;
            location = None;
            description.clear();
            explicit_url = None;
            rrule = None;
            continue;
        }
        if trimmed == "END:VEVENT" {
            in_event = false;
            if let Some((dt_start, all_day)) = start {
                let title = if summary.is_empty() {
                    "(Untitled event)".to_string()
                } else {
                    summary.clone()
                };
                let join_url = explicit_url
                    .clone()
                    .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                    .or_else(|| location.as_deref().and_then(extract_meeting_url))
                    .or_else(|| extract_meeting_url(&description));

                let duration = end.map(|e| e - dt_start);
                let instances = expand_instances(dt_start, rrule.as_deref(), window_start, window_end);
                for inst_start in instances {
                    let inst_end = duration.map(|d| inst_start + d);
                    let relevant_end = inst_end.unwrap_or(inst_start + ChronoDuration::hours(1));
                    if relevant_end >= window_start && inst_start <= window_end {
                        events.push(CalendarEvent {
                            summary: title.clone(),
                            start: inst_start,
                            end: inst_end,
                            all_day,
                            location: location.clone(),
                            join_url: join_url.clone(),
                        });
                    }
                }
            }
            continue;
        }
        if !in_event {
            continue;
        }

        let Some((lhs, val)) = trimmed.split_once(':') else {
            continue;
        };
        let (prop, params) = lhs.split_once(';').unwrap_or((lhs, ""));
        match prop.to_ascii_uppercase().as_str() {
            "SUMMARY" => summary = unescape_ics_text(val),
            "DTSTART" => start = parse_ics_datetime(params, val),
            "DTEND" => end = parse_ics_datetime(params, val).map(|(dt, _)| dt),
            "LOCATION" => {
                let loc = unescape_ics_text(val);
                if !loc.is_empty() {
                    location = Some(loc);
                }
            }
            "DESCRIPTION" => description = unescape_ics_text(val),
            "URL" => explicit_url = Some(val.trim().to_string()),
            "RRULE" => rrule = Some(val.trim().to_string()),
            _ => {}
        }
    }

    events.sort_by_key(|e| e.start);
    events
}

fn parse_rrule_weekday(token: &str) -> Option<Weekday> {
    // Strip optional ordinal prefix such as "1MO" or "-1FR" (we match weekday code)
    let code = token
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-' || c == '+');
    match code {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn add_months_clamped(dt: DateTime<Local>, months: i32) -> Option<DateTime<Local>> {
    let total_months = dt.year() * 12 + (dt.month() as i32 - 1) + months;
    let target_year = total_months.div_euclid(12);
    let target_month = (total_months.rem_euclid(12) + 1) as u32;
    let max_day = match target_month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (target_year % 4 == 0 && target_year % 100 != 0) || target_year % 400 == 0 => 29,
        _ => 28,
    };
    let day = dt.day().min(max_day);
    let naive = NaiveDate::from_ymd_opt(target_year, target_month, day)?.and_time(dt.time());
    Local.from_local_datetime(&naive).earliest()
}

fn expand_instances(
    dt_start: DateTime<Local>,
    rrule: Option<&str>,
    window_start: DateTime<Local>,
    window_end: DateTime<Local>,
) -> Vec<DateTime<Local>> {
    let Some(rule) = rrule else {
        return vec![dt_start];
    };
    let upper = rule.to_ascii_uppercase();
    let mut freq = None;
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until: Option<DateTime<Local>> = None;
    let mut by_days: Vec<Weekday> = Vec::new();

    for part in upper.split(';') {
        if let Some(v) = part.strip_prefix("FREQ=") {
            freq = Some(v);
        } else if let Some(v) = part.strip_prefix("INTERVAL=") {
            if let Ok(n) = v.parse::<i64>() {
                interval = n.max(1);
            }
        } else if let Some(v) = part.strip_prefix("COUNT=") {
            if let Ok(n) = v.parse::<usize>() {
                count = Some(n);
            }
        } else if let Some(v) = part.strip_prefix("UNTIL=") {
            // `parse_ics_datetime` treats trailing `Z` as UTC and floating values as local.
            until = parse_ics_datetime("", v).map(|(dt, _)| dt);
        } else if let Some(v) = part.strip_prefix("BYDAY=") {
            by_days = v.split(',').filter_map(parse_rrule_weekday).collect();
        }
    }

    let Some(freq_str) = freq else {
        return vec![dt_start];
    };

    let mut out = Vec::new();
    let mut produced: usize = 0;

    let try_push = |cand: DateTime<Local>,
                    produced: &mut usize,
                    out: &mut Vec<DateTime<Local>>|
     -> bool {
        if let Some(u) = until {
            if cand > u {
                return false;
            }
        }
        if cand > window_end {
            return false;
        }
        if let Some(max_count) = count {
            if *produced >= max_count {
                return false;
            }
        }
        *produced += 1;
        if cand >= window_start - ChronoDuration::hours(24) {
            out.push(cand);
        }
        true
    };

    match freq_str {
        "DAILY" => {
            let step = interval;
            let mut cur = dt_start;
            if count.is_none() && cur < window_start {
                let diff_days = (window_start - cur).num_days();
                let jumps = (diff_days / step).max(0);
                cur += ChronoDuration::days(jumps * step);
            }
            for _ in 0..400 {
                if !try_push(cur, &mut produced, &mut out) {
                    break;
                }
                cur += ChronoDuration::days(step);
            }
        }
        "WEEKLY" => {
            let start_week_offset = i64::from(dt_start.weekday().num_days_from_monday());
            let week_monday = dt_start - ChronoDuration::days(start_week_offset);
            let days = if by_days.is_empty() {
                vec![dt_start.weekday()]
            } else {
                let mut sorted = by_days;
                sorted.sort_by_key(|d| d.num_days_from_monday());
                sorted.dedup();
                sorted
            };

            let mut week_idx: i64 = 0;
            if count.is_none() && dt_start < window_start {
                let diff_weeks = (window_start - week_monday).num_days() / 7;
                week_idx = ((diff_weeks / interval) - 1).max(0) * interval;
            }

            'outer: for _ in 0..120 {
                let base_mon = week_monday + ChronoDuration::days(week_idx * 7);
                for wd in &days {
                    let cand = base_mon + ChronoDuration::days(i64::from(wd.num_days_from_monday()));
                    if cand < dt_start {
                        continue;
                    }
                    if !try_push(cand, &mut produced, &mut out) {
                        break 'outer;
                    }
                }
                week_idx += interval;
            }
        }
        "MONTHLY" => {
            for k in 0_i32..120 {
                let Some(cand) = add_months_clamped(dt_start, k * interval as i32) else {
                    break;
                };
                if !try_push(cand, &mut produced, &mut out) {
                    break;
                }
            }
        }
        "YEARLY" => {
            for k in 0_i32..40 {
                let Some(cand) = add_months_clamped(dt_start, k * 12 * interval as i32) else {
                    break;
                };
                if !try_push(cand, &mut produced, &mut out) {
                    break;
                }
            }
        }
        _ => return vec![dt_start],
    }

    if out.is_empty() && count.is_none() && until.is_none() {
        vec![dt_start]
    } else {
        out
    }
}

async fn load_calendar_events(
    cache: &CalendarCache,
    config_state: &ConfigState,
) -> Result<Option<Vec<CalendarEvent>>, String> {
    if let Ok(guard) = cache.cached.read() {
        if let Some((at, list)) = guard.as_ref() {
            if at.elapsed() < CALENDAR_CACHE_TTL {
                return Ok(Some(list.clone()));
            }
        }
    }

    let cfg = config_state.snapshot();
    let ics_url = tokio::task::spawn_blocking(|| {
        secrets::get_secret(SecretKey::CalendarIcsUrl).ok().flatten()
    })
    .await
    .map_err(|err| format!("Keyring task failed: {err}"))?;

    let raw_ics = if let Some(url) = ics_url {
        let trimmed = url.trim();
        if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
            return Err("Calendar ICS URL must start with https:// or http://.".to_string());
        }
        let client = calendar_http_client()?;
        let resp = client
            .get(trimmed)
            .send()
            .await
            .map_err(|err| format!("Failed fetching calendar .ics feed: {err}"))?;
        if !resp.status().is_success() {
            return Err(format!("Calendar .ics feed HTTP {}", resp.status()));
        }
        resp.text()
            .await
            .map_err(|err| format!("Failed reading calendar feed: {err}"))?
    } else if !cfg.calendar_ics_path.trim().is_empty() {
        let path = resolve_notes_path(&cfg.calendar_ics_path)?;
        tokio::task::spawn_blocking(move || fs::read_to_string(&path))
            .await
            .map_err(|err| format!("Failed joining calendar read task: {err}"))?
            .map_err(|err| format!("Failed reading local .ics file: {err}"))?
    } else {
        return Ok(None);
    };

    let events = parse_ics_events(&raw_ics, Local::now());
    if let Ok(mut guard) = cache.cached.write() {
        *guard = Some((Instant::now(), events.clone()));
    }
    Ok(Some(events))
}

fn relative_countdown(start: DateTime<Local>, now: DateTime<Local>) -> String {
    let mins = (start - now).num_minutes();
    if mins <= 0 {
        "Now".to_string()
    } else if mins < 60 {
        format!("in {mins}m")
    } else if mins < 24 * 60 {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("in {h}h")
        } else {
            format!("in {h}h {m}m")
        }
    } else {
        start.format("%a %b %-d").to_string()
    }
}

pub struct CalendarPlugin {
    cache: CalendarCache,
    config: ConfigState,
}

impl CalendarPlugin {
    pub fn new(cache: CalendarCache, config: ConfigState) -> Self {
        Self { cache, config }
    }
}

impl Plugin for CalendarPlugin {
    fn name(&self) -> &'static str {
        "calendar"
    }

    fn matches_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let lower = start.to_ascii_lowercase();
        lower == "cal" || lower.starts_with("cal ") || lower == "calendar" || lower.starts_with("calendar ")
    }

    fn supports_async_query(&self, _query: &str) -> bool {
        true
    }

    fn query_local(&self, _query: &str) -> Vec<LauncherItem> {
        vec![LauncherItem {
            id: "calendar:loading".to_string(),
            category: LauncherCategory::Calendar,
            title: "Loading upcoming calendar events…".to_string(),
            subtitle: Some("Reading configured .ics calendar feed".to_string()),
            icon: None,
            score: 940,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "calendar:noop".to_string(),
            },
        }]
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        Box::pin(async move {
            let start = query.trim_start();
            let lower = start.to_ascii_lowercase();
            let filter = if lower.starts_with("calendar ") {
                start[9..].trim().to_ascii_lowercase()
            } else if lower.starts_with("cal ") {
                start[4..].trim().to_ascii_lowercase()
            } else {
                String::new()
            };

            let maybe_events = load_calendar_events(&self.cache, &self.config).await?;
            let Some(events) = maybe_events else {
                return Ok(vec![LauncherItem {
                    id: "calendar:setup".to_string(),
                    category: LauncherCategory::Calendar,
                    title: "Configure Read-Only Calendar (.ics)".to_string(),
                    subtitle: Some(
                        "Add a private Google/iCloud .ics URL in Keyring or a local .ics file in Settings → Utilities"
                            .to_string(),
                    ),
                    icon: None,
                    score: 970,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::OpenSettings,
                        payload: "integrations".to_string(),
                    },
                }]);
            };

            let now = Local::now();
            let filtered: Vec<&CalendarEvent> = events
                .iter()
                .filter(|e| {
                    filter.is_empty()
                        || e.summary.to_ascii_lowercase().contains(&filter)
                        || e.location
                            .as_deref()
                            .map(|l| l.to_ascii_lowercase().contains(&filter))
                            .unwrap_or(false)
                })
                .take(14)
                .collect();

            if filtered.is_empty() {
                return Ok(vec![LauncherItem {
                    id: "calendar:empty".to_string(),
                    category: LauncherCategory::Calendar,
                    title: "No upcoming events in the next 7 days".to_string(),
                    subtitle: Some("Calendar feed is clear".to_string()),
                    icon: None,
                    score: 930,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Plugin,
                        payload: "calendar:noop".to_string(),
                    },
                }]);
            }

            Ok(filtered
                .into_iter()
                .enumerate()
                .map(|(idx, ev)| {
                    let when = if ev.all_day {
                        format!("All day ({})", ev.start.format("%a %b %-d"))
                    } else {
                        let start_s = ev.start.format("%-I:%M %p");
                        let end_s = ev
                            .end
                            .map(|e| format!(" – {}", e.format("%-I:%M %p")))
                            .unwrap_or_default();
                        format!("{} · {start_s}{end_s}", relative_countdown(ev.start, now))
                    };

                    let (action, hint) = if let Some(url) = &ev.join_url {
                        (
                            LauncherAction {
                                action_type: LauncherActionType::OpenUrl,
                                payload: url.clone(),
                            },
                            "↵ Join Meeting",
                        )
                    } else {
                        let copy_text = format!("{} ({when})", ev.summary);
                        (
                            LauncherAction {
                                action_type: LauncherActionType::Copy,
                                payload: copy_text,
                            },
                            "↵ Copy",
                        )
                    };

                    let loc_part = ev
                        .location
                        .as_deref()
                        .filter(|l| !l.starts_with("http"))
                        .map(|l| format!(" · {l}"))
                        .unwrap_or_default();

                    LauncherItem {
                        id: format!("cal:{}:{}", ev.start.timestamp(), idx),
                        category: LauncherCategory::Calendar,
                        title: ev.summary.clone(),
                        subtitle: Some(format!("{when}{loc_part} · {hint}")),
                        icon: None,
                        score: 970 - idx as i32,
                        requires_confirm: None,
                        action,
                    }
                })
                .collect())
        })
    }

    fn execute<'a>(&'a self, _payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move { Ok(PluginExecutionResult::keep_open_and_refresh("Calendar refreshed")) })
    }

    fn execute_intent<'a>(
        &'a self,
        _command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            Err("Type `cal` in Communicore to view upcoming calendar events.".to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ics_events_and_extracts_meeting_join_links() {
        let now = Local::now();
        let soon = (now + ChronoDuration::minutes(30)).with_timezone(&Utc);
        let soon_end = (now + ChronoDuration::minutes(60)).with_timezone(&Utc);
        let sample = format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Design Sync\r\nDTSTART:{}\r\nDTEND:{}\r\nDESCRIPTION:Join at https://meet.google.com/abc-defg-hij \r\n for review\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            soon.format("%Y%m%dT%H%M%SZ"),
            soon_end.format("%Y%m%dT%H%M%SZ"),
        );

        let events = parse_ics_events(&sample, now);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].summary, "Design Sync");
        assert_eq!(
            events[0].join_url.as_deref(),
            Some("https://meet.google.com/abc-defg-hij")
        );
    }
}
