use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde::Serialize;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::process::Command as TokioCommand;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeTimerSummary {
    pub id: u64,
    pub label: String,
    pub remaining_secs: u64,
    pub formatted: String,
}

struct ActiveTimer {
    id: u64,
    label: String,
    duration_secs: u64,
    ends_at: Instant,
    handle: tauri::async_runtime::JoinHandle<()>,
}

#[derive(Clone, Default)]
pub struct TimerManager {
    next_id: Arc<AtomicU64>,
    timers: Arc<RwLock<Vec<ActiveTimer>>>,
}

impl TimerManager {
    pub fn start(&self, secs: u64, label: String) -> Result<String, String> {
        if secs == 0 || secs > 24 * 3600 {
            return Err("Timer duration must be between 1 second and 24 hours.".to_string());
        }

        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let clean_label = if label.trim().is_empty() {
            format!("{} Timer", format_duration(secs))
        } else {
            label.trim().to_string()
        };
        let ends_at = Instant::now() + Duration::from_secs(secs);

        let store = self.timers.clone();
        let notify_label = clean_label.clone();
        let duration_label = format_duration(secs);

        let handle = tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(secs)).await;
            if let Ok(mut guard) = store.write() {
                guard.retain(|t| t.id != id);
            }
            let _ = TokioCommand::new("notify-send")
                .arg("-a")
                .arg("Communicore")
                .arg("-u")
                .arg("normal")
                .arg("-i")
                .arg("alarm-symbolic")
                .arg(format!("Timer Done — {notify_label}"))
                .arg(format!("Your {duration_label} timer has finished."))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
        });

        if let Ok(mut guard) = self.timers.write() {
            guard.push(ActiveTimer {
                id,
                label: clean_label.clone(),
                duration_secs: secs,
                ends_at,
                handle,
            });
        }

        Ok(format!(
            "Started {} timer: {}",
            format_duration(secs),
            clean_label
        ))
    }

    pub fn next_active_summary(&self) -> Option<HomeTimerSummary> {
        let now = Instant::now();
        let guard = self.timers.read().ok()?;
        guard
            .iter()
            .filter(|t| t.ends_at > now)
            .min_by_key(|t| t.ends_at)
            .map(|t| {
                let remaining_secs = t.ends_at.saturating_duration_since(now).as_secs();
                HomeTimerSummary {
                    id: t.id,
                    label: t.label.clone(),
                    remaining_secs,
                    formatted: format_countdown(remaining_secs),
                }
            })
    }

    pub fn cancel(&self, id: u64) -> Result<String, String> {
        let removed = if let Ok(mut guard) = self.timers.write() {
            if let Some(pos) = guard.iter().position(|t| t.id == id) {
                let item = guard.remove(pos);
                item.handle.abort();
                Some(item.label)
            } else {
                None
            }
        } else {
            None
        };

        match removed {
            Some(label) => Ok(format!("Cancelled timer: {label}")),
            None => Err("Timer not found or already finished.".to_string()),
        }
    }

    pub fn query(&self, rest: &str) -> Vec<LauncherItem> {
        let trimmed = rest.trim();
        let mut items = Vec::new();

        if let Some((secs, label)) = parse_timer_query(trimmed) {
            let dur_str = format_duration(secs);
            let display_label = if label.is_empty() {
                format!("{dur_str} Timer")
            } else {
                label.clone()
            };
            items.push(LauncherItem {
                id: format!("timer:start:{secs}"),
                category: LauncherCategory::Timer,
                title: format!("Start {dur_str} timer — {display_label}"),
                subtitle: Some("Runs in background · Fires GNOME notification when done · ↵ Start".to_string()),
                icon: None,
                score: 990,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: format!("timer:start:{secs}|{display_label}"),
                },
            });
        }

        // List active running timers with live countdown
        let now = Instant::now();
        if let Ok(guard) = self.timers.read() {
            for (idx, timer) in guard.iter().enumerate() {
                if timer.ends_at > now {
                    let remaining = timer.ends_at.saturating_duration_since(now).as_secs();
                    items.push(LauncherItem {
                        id: format!("timer:active:{}", timer.id),
                        category: LauncherCategory::Timer,
                        title: format!("{} — {} remaining", timer.label, format_countdown(remaining)),
                        subtitle: Some(format!(
                            "Started {} timer · ↵ or Ctrl+Backspace to cancel",
                            format_duration(timer.duration_secs)
                        )),
                        icon: None,
                        score: 960 - idx as i32,
                        requires_confirm: None,
                        action: LauncherAction {
                            action_type: LauncherActionType::Execute,
                            payload: format!("timer:cancel:{}", timer.id),
                        },
                    });
                }
            }
        }

        if trimmed.is_empty() {
            let presets = [
                (25 * 60, "Pomodoro Focus"),
                (5 * 60, "Short Break"),
                (10 * 60, "10-Min Timer"),
                (15 * 60, "15-Min Break"),
            ];
            for (idx, (secs, label)) in presets.iter().enumerate() {
                items.push(LauncherItem {
                    id: format!("timer:preset:{secs}"),
                    category: LauncherCategory::Timer,
                    title: format!("Start {} — {label}", format_duration(*secs)),
                    subtitle: Some("Quick preset · Or type `tm 25m focus`, `tm 90s`, `tm 1h30m`".to_string()),
                    icon: None,
                    score: 900 - idx as i32,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Execute,
                        payload: format!("timer:start:{secs}|{label}"),
                    },
                });
            }
        }

        items
    }
}

/// Parses queries like `25m focus`, `1h30m bake`, `90s`, `pomo`, `break`, or `10 tea`.
pub fn parse_timer_query(input: &str) -> Option<(u64, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower == "pomo" || lower == "pomodoro" {
        return Some((25 * 60, "Pomodoro Focus".to_string()));
    }
    if let Some(rest) = lower
        .strip_prefix("pomo ")
        .or_else(|| lower.strip_prefix("pomodoro "))
    {
        let label = trimmed[trimmed.len() - rest.len()..].trim().to_string();
        return Some((25 * 60, if label.is_empty() { "Pomodoro Focus".into() } else { label }));
    }
    if lower == "break" {
        return Some((5 * 60, "Short Break".to_string()));
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let mut total_secs: u64 = 0;
    let mut consumed = 0usize;

    for token in &tokens {
        if let Some(secs) = parse_duration_token(token) {
            total_secs = total_secs.saturating_add(secs);
            consumed += 1;
        } else {
            break;
        }
    }

    if consumed == 0 || total_secs == 0 {
        return None;
    }

    let label = tokens[consumed..].join(" ");
    Some((total_secs, label))
}

fn parse_duration_token(token: &str) -> Option<u64> {
    let clean = token.trim().to_ascii_lowercase();
    if clean.is_empty() {
        return None;
    }

    // Bare integer defaults to minutes (e.g. `tm 15 tea` -> 15m)
    if clean.chars().all(|c| c.is_ascii_digit()) {
        let mins: u64 = clean.parse().ok()?;
        return mins.checked_mul(60);
    }

    // Compound durations like `1h30m`, `25m`, `90s`, `1h15m30s`
    let mut total: u64 = 0;
    let mut num_buf = String::new();
    let mut matched_any = false;
    let chars: Vec<char> = clean.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            num_buf.push(chars[i]);
            i += 1;
            continue;
        }
        if num_buf.is_empty() {
            return None;
        }
        let val: u64 = num_buf.parse().ok()?;
        num_buf.clear();

        let rest: String = chars[i..].iter().collect();
        let (mult, step) = if rest.starts_with("hours") {
            (3600, 5)
        } else if rest.starts_with("hour") || rest.starts_with("hrs") {
            (3600, if rest.starts_with("hour") { 4 } else { 3 })
        } else if rest.starts_with("hr") {
            (3600, 2)
        } else if rest.starts_with('h') {
            (3600, 1)
        } else if rest.starts_with("mins") {
            (60, 4)
        } else if rest.starts_with("min") {
            (60, 3)
        } else if rest.starts_with('m') {
            (60, 1)
        } else if rest.starts_with("secs") {
            (1, 4)
        } else if rest.starts_with("sec") {
            (1, 3)
        } else if rest.starts_with('s') {
            (1, 1)
        } else {
            return None;
        };

        total = total.saturating_add(val.saturating_mul(mult));
        matched_any = true;
        i += step;
    }

    if !num_buf.is_empty() || !matched_any {
        return None;
    }
    Some(total)
}

pub fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    match (h, m, s) {
        (0, 0, s) => format!("{s}s"),
        (0, m, 0) => format!("{m}m"),
        (0, m, s) => format!("{m}m {s}s"),
        (h, 0, 0) => format!("{h}h"),
        (h, m, 0) => format!("{h}h {m}m"),
        (h, m, s) => format!("{h}h {m}m {s}s"),
    }
}

pub fn format_countdown(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timer_durations_and_labels() {
        assert_eq!(parse_timer_query("25m focus"), Some((1500, "focus".into())));
        assert_eq!(parse_timer_query("1h30m roast"), Some((5400, "roast".into())));
        assert_eq!(parse_timer_query("90s"), Some((90, "".into())));
        assert_eq!(parse_timer_query("10 tea"), Some((600, "tea".into())));
        assert_eq!(parse_timer_query("pomo"), Some((1500, "Pomodoro Focus".into())));
        assert_eq!(parse_timer_query("hello"), None);
    }

    #[test]
    fn formats_countdown_cleanly() {
        assert_eq!(format_countdown(95), "01:35");
        assert_eq!(format_countdown(3661), "01:01:01");
    }
}
