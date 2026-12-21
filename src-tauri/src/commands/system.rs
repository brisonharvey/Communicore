use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde::{Deserialize, Serialize};
use std::env;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerCmd {
    Lock,
    Suspend,
    Logout,
    Reboot,
    Shutdown,
}

impl PowerCmd {
    pub fn is_destructive(self) -> bool {
        matches!(self, Self::Logout | Self::Reboot | Self::Shutdown)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lock => "Lock Screen",
            Self::Suspend => "Suspend",
            Self::Logout => "Log Out",
            Self::Reboot => "Reboot",
            Self::Shutdown => "Shut Down",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum SystemAction {
    SetDarkMode(bool),
    ToggleDarkMode,
    SetNightLight(bool),
    ToggleNightLight,
    SetBrightness(u8),
    StepBrightness(bool),
    SetVolume(u8),
    AdjustVolume(i8),
    SetMute(bool),
    ToggleMute,
    SetWifi(bool),
    SetBluetooth(bool),
    Power(PowerCmd),
}

impl SystemAction {
    pub fn requires_confirm(self) -> bool {
        matches!(self, Self::Power(cmd) if cmd.is_destructive())
    }

    /// Parses a strictly whitelisted payload string into a typed `SystemAction`.
    /// No arbitrary shell strings or unvalidated values are ever accepted.
    pub fn from_payload(payload: &str) -> Result<Self, String> {
        match payload {
            "system:dark_mode:on" => Ok(Self::SetDarkMode(true)),
            "system:dark_mode:off" => Ok(Self::SetDarkMode(false)),
            "system:dark_mode:toggle" => Ok(Self::ToggleDarkMode),
            "system:night_light:on" => Ok(Self::SetNightLight(true)),
            "system:night_light:off" => Ok(Self::SetNightLight(false)),
            "system:night_light:toggle" => Ok(Self::ToggleNightLight),
            "system:brightness:up" => Ok(Self::StepBrightness(true)),
            "system:brightness:down" => Ok(Self::StepBrightness(false)),
            "system:mute:on" => Ok(Self::SetMute(true)),
            "system:mute:off" => Ok(Self::SetMute(false)),
            "system:mute:toggle" => Ok(Self::ToggleMute),
            "system:wifi:on" => Ok(Self::SetWifi(true)),
            "system:wifi:off" => Ok(Self::SetWifi(false)),
            "system:bluetooth:on" => Ok(Self::SetBluetooth(true)),
            "system:bluetooth:off" => Ok(Self::SetBluetooth(false)),
            "system:power:lock" => Ok(Self::Power(PowerCmd::Lock)),
            "system:power:suspend" => Ok(Self::Power(PowerCmd::Suspend)),
            "system:power:logout" => Ok(Self::Power(PowerCmd::Logout)),
            "system:power:reboot" => Ok(Self::Power(PowerCmd::Reboot)),
            "system:power:shutdown" => Ok(Self::Power(PowerCmd::Shutdown)),
            other => {
                if let Some(raw) = other.strip_prefix("system:brightness:set:") {
                    let level = raw
                        .parse::<u8>()
                        .map_err(|_| format!("Invalid brightness value: {raw}"))?;
                    if level > 100 {
                        return Err(format!("Brightness must be between 0 and 100, got {level}"));
                    }
                    return Ok(Self::SetBrightness(level));
                }
                if let Some(raw) = other.strip_prefix("system:volume:set:") {
                    let level = raw
                        .parse::<u8>()
                        .map_err(|_| format!("Invalid volume value: {raw}"))?;
                    if level > 100 {
                        return Err(format!("Volume must be between 0 and 100, got {level}"));
                    }
                    return Ok(Self::SetVolume(level));
                }
                if let Some(raw) = other.strip_prefix("system:volume:delta:") {
                    let delta = raw
                        .parse::<i8>()
                        .map_err(|_| format!("Invalid volume delta: {raw}"))?;
                    if !(-100..=100).contains(&delta) {
                        return Err(format!("Volume delta out of range: {delta}"));
                    }
                    return Ok(Self::AdjustVolume(delta));
                }
                Err(format!("Unknown or disallowed system action: {other}"))
            }
        }
    }
}

struct SystemCatalogEntry {
    payload: &'static str,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static [&'static str],
    requires_confirm: bool,
}

const SYSTEM_CATALOG: &[SystemCatalogEntry] = &[
    SystemCatalogEntry {
        payload: "system:dark_mode:toggle",
        title: "Toggle Dark / Light Mode",
        subtitle: "Switch GNOME color scheme between dark and light",
        keywords: &["dark", "light", "theme", "mode", "toggle", "appearance", "night", "day"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:dark_mode:on",
        title: "Enable Dark Mode",
        subtitle: "Set GNOME color scheme to prefer-dark",
        keywords: &["dark", "night", "theme", "mode", "appearance", "enable"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:dark_mode:off",
        title: "Enable Light Mode",
        subtitle: "Set GNOME color scheme to default light",
        keywords: &["light", "day", "bright", "theme", "mode", "appearance"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:night_light:toggle",
        title: "Toggle Night Light",
        subtitle: "Toggle GNOME warm display color filter",
        keywords: &["night", "light", "nightlight", "warm", "blue", "filter", "display"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:night_light:on",
        title: "Enable Night Light",
        subtitle: "Turn on GNOME Night Light warm filter",
        keywords: &["night", "light", "nightlight", "warm", "on", "enable"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:night_light:off",
        title: "Disable Night Light",
        subtitle: "Turn off GNOME Night Light warm filter",
        keywords: &["night", "light", "nightlight", "off", "disable"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:brightness:up",
        title: "Brightness Up",
        subtitle: "Increase screen brightness via GNOME Power",
        keywords: &["brightness", "brighter", "screen", "display", "backlight", "up"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:brightness:down",
        title: "Brightness Down",
        subtitle: "Decrease screen brightness via GNOME Power",
        keywords: &["brightness", "dim", "dimmer", "screen", "display", "backlight", "down"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:mute:toggle",
        title: "Toggle Mute",
        subtitle: "Mute or unmute default audio output",
        keywords: &["mute", "unmute", "audio", "sound", "volume", "silence"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:mute:on",
        title: "Mute Audio",
        subtitle: "Silence default audio output via wpctl",
        keywords: &["mute", "silence", "quiet", "audio", "sound"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:mute:off",
        title: "Unmute Audio",
        subtitle: "Restore default audio output via wpctl",
        keywords: &["unmute", "audio", "sound", "restore"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:volume:delta:10",
        title: "Volume Up (+10%)",
        subtitle: "Increase output volume by 10%",
        keywords: &["volume", "vol", "louder", "up", "audio", "sound", "increase"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:volume:delta:-10",
        title: "Volume Down (-10%)",
        subtitle: "Decrease output volume by 10%",
        keywords: &["volume", "vol", "quieter", "down", "audio", "sound", "decrease"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:volume:set:50",
        title: "Set Volume to 50%",
        subtitle: "Adjust default audio sink to half volume",
        keywords: &["volume", "vol", "50", "half", "audio", "sound"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:wifi:on",
        title: "Turn Wi-Fi On",
        subtitle: "Enable wireless radio via nmcli",
        keywords: &["wifi", "wi-fi", "wireless", "network", "internet", "on", "enable"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:wifi:off",
        title: "Turn Wi-Fi Off",
        subtitle: "Disable wireless radio via nmcli",
        keywords: &["wifi", "wi-fi", "wireless", "network", "internet", "off", "disable", "airplane"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:bluetooth:on",
        title: "Turn Bluetooth On",
        subtitle: "Power on Bluetooth adapter via bluetoothctl",
        keywords: &["bluetooth", "bt", "wireless", "on", "enable"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:bluetooth:off",
        title: "Turn Bluetooth Off",
        subtitle: "Power off Bluetooth adapter via bluetoothctl",
        keywords: &["bluetooth", "bt", "wireless", "off", "disable"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:power:lock",
        title: "Lock Screen",
        subtitle: "Lock current desktop session via loginctl",
        keywords: &["lock", "screen", "security", "away"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:power:suspend",
        title: "Suspend",
        subtitle: "Put system to sleep via systemctl suspend",
        keywords: &["suspend", "sleep", "standby", "power"],
        requires_confirm: false,
    },
    SystemCatalogEntry {
        payload: "system:power:logout",
        title: "Log Out",
        subtitle: "End the current session via loginctl (requires confirmation)",
        keywords: &["logout", "log out", "sign out", "session", "exit", "power"],
        requires_confirm: true,
    },
    SystemCatalogEntry {
        payload: "system:power:reboot",
        title: "Reboot",
        subtitle: "Restart the computer via systemctl reboot (requires confirmation)",
        keywords: &["reboot", "restart", "reset", "power"],
        requires_confirm: true,
    },
    SystemCatalogEntry {
        payload: "system:power:shutdown",
        title: "Shut Down",
        subtitle: "Power off the computer via systemctl poweroff (requires confirmation)",
        keywords: &["shutdown", "shut down", "poweroff", "power off", "turn off", "halt", "power"],
        requires_confirm: true,
    },
];

pub fn search_system_commands(query: &str) -> Vec<LauncherItem> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let needle = trimmed.to_lowercase();
    let mut results = Vec::new();

    // Dynamic "brightness <0-100>" / "bright <0-100>%" support
    if let Some(level) = parse_dynamic_brightness_query(&needle) {
        let payload = format!("system:brightness:set:{level}");
        results.push(LauncherItem {
            id: payload.clone(),
            category: LauncherCategory::System,
            title: format!("Set Brightness to {level}%"),
            subtitle: Some("Adjust display backlight via GNOME Power D-Bus".to_string()),
            icon: None,
            score: 965,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload,
            },
        });
    }

    // Native Wayland screenshot portal trigger (`shot`, `screenshot`)
    if needle == "shot"
        || "screenshot".starts_with(&needle) && needle.len() >= 4
        || needle == "capture screen"
    {
        results.push(LauncherItem {
            id: "system:screenshot:portal".to_string(),
            category: LauncherCategory::System,
            title: "Take Screenshot (Wayland Portal)".to_string(),
            subtitle: Some("Launch GNOME interactive screenshot tool · ↵ Capture".to_string()),
            icon: None,
            score: 960,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::TakeScreenshot,
                payload: "portal:screenshot".to_string(),
            },
        });
    }

    // Dynamic "volume <0-100>" / "vol <0-100>%" support
    if let Some(level) = parse_dynamic_volume_query(&needle) {
        let payload = format!("system:volume:set:{level}");
        results.push(LauncherItem {
            id: payload.clone(),
            category: LauncherCategory::System,
            title: format!("Set Volume to {level}%"),
            subtitle: Some("Adjust default audio sink via wpctl".to_string()),
            icon: None,
            score: 965,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload,
            },
        });
    }

    let needle_words: Vec<&str> = needle.split_whitespace().collect();

    for entry in SYSTEM_CATALOG {
        if let Some(score) = score_system_entry(entry, &needle, &needle_words) {
            results.push(LauncherItem {
                id: entry.payload.to_string(),
                category: LauncherCategory::System,
                title: entry.title.to_string(),
                subtitle: Some(entry.subtitle.to_string()),
                icon: None,
                score,
                requires_confirm: entry.requires_confirm.then_some(true),
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: entry.payload.to_string(),
                },
            });
        }
    }

    results.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    results.truncate(8);
    results
}

fn parse_dynamic_brightness_query(lower: &str) -> Option<u8> {
    let raw = lower
        .strip_prefix("brightness ")
        .or_else(|| lower.strip_prefix("bright "))?
        .trim();
    let rest = raw.strip_suffix('%').unwrap_or(raw).trim();
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let parsed: u16 = rest.parse().ok()?;
    Some(parsed.min(100) as u8)
}

fn parse_dynamic_volume_query(lower: &str) -> Option<u8> {
    let raw = lower
        .strip_prefix("volume ")
        .or_else(|| lower.strip_prefix("vol "))?
        .trim();
    let rest = raw.strip_suffix('%').unwrap_or(raw).trim();

    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let parsed: u16 = rest.parse().ok()?;
    Some(parsed.min(100) as u8)
}

fn score_system_entry(entry: &SystemCatalogEntry, needle: &str, needle_words: &[&str]) -> Option<i32> {
    let title = entry.title.to_lowercase();
    if title == needle {
        return Some(960);
    }
    if title.starts_with(needle) {
        return Some(900);
    }
    if title.contains(needle) {
        return Some(830);
    }

    if entry.keywords.contains(&needle) {
        return Some(880);
    }
    if entry.keywords.iter().any(|k| k.starts_with(needle)) {
        return Some(790);
    }

    // Multi-word query match (e.g., "wifi off", "dark mode", "bt on")
    if needle_words.len() >= 2 {
        let combined = format!("{title} {}", entry.keywords.join(" "));
        let all_match = needle_words.iter().all(|w| combined.contains(w));
        if all_match {
            return Some(870);
        }
    }

    if entry.keywords.iter().any(|k| k.contains(needle)) {
        return Some(680);
    }

    None
}

/// Executes a whitelisted system payload string, enforcing confirmation for destructive actions.
pub fn execute_system_payload(payload: &str, confirmed: bool) -> Result<String, String> {
    let action = SystemAction::from_payload(payload)?;
    execute_system_action(action, confirmed)
}

/// Strictly typed entry point for whitelisted system actions (also reused by Gemini tool routing).
pub fn execute_system_action(action: SystemAction, confirmed: bool) -> Result<String, String> {
    if action.requires_confirm() && !confirmed {
        return Err("Confirmation required before executing this destructive power action.".to_string());
    }

    match action {
        SystemAction::SetDarkMode(dark) => {
            set_dark_mode(dark)?;
            Ok(if dark {
                "Dark mode enabled".to_string()
            } else {
                "Light mode enabled".to_string()
            })
        }
        SystemAction::ToggleDarkMode => {
            let now_dark = toggle_dark_mode()?;
            Ok(if now_dark {
                "Dark mode enabled".to_string()
            } else {
                "Light mode enabled".to_string()
            })
        }
        SystemAction::SetNightLight(enabled) => {
            set_night_light(enabled)?;
            Ok(if enabled {
                "Night Light enabled".to_string()
            } else {
                "Night Light disabled".to_string()
            })
        }
        SystemAction::ToggleNightLight => {
            let now_on = toggle_night_light()?;
            Ok(if now_on {
                "Night Light enabled".to_string()
            } else {
                "Night Light disabled".to_string()
            })
        }
        SystemAction::SetBrightness(percent) => {
            set_brightness(percent)?;
            Ok(format!("Brightness set to {}%", percent.min(100)))
        }
        SystemAction::StepBrightness(up) => {
            let new_pct = step_brightness(up)?;
            Ok(format!("Brightness: {new_pct}%"))
        }
        SystemAction::SetVolume(percent) => {
            set_volume(percent)?;
            Ok(format!("Volume set to {}%", percent.min(100)))
        }
        SystemAction::AdjustVolume(delta) => {
            adjust_volume(delta)?;
            if delta >= 0 {
                Ok(format!("Volume increased by {delta}%"))
            } else {
                Ok(format!("Volume decreased by {}%", delta.unsigned_abs()))
            }
        }
        SystemAction::SetMute(muted) => {
            set_mute(muted)?;
            Ok(if muted {
                "Audio muted".to_string()
            } else {
                "Audio unmuted".to_string()
            })
        }
        SystemAction::ToggleMute => {
            toggle_mute()?;
            Ok("Audio mute toggled".to_string())
        }
        SystemAction::SetWifi(enabled) => {
            set_wifi(enabled)?;
            Ok(if enabled {
                "Wi-Fi enabled".to_string()
            } else {
                "Wi-Fi disabled".to_string()
            })
        }
        SystemAction::SetBluetooth(enabled) => {
            set_bluetooth(enabled)?;
            Ok(if enabled {
                "Bluetooth enabled".to_string()
            } else {
                "Bluetooth disabled".to_string()
            })
        }
        SystemAction::Power(cmd) => {
            power_action(cmd)?;
            Ok(format!("{} triggered", cmd.label()))
        }
    }
}

pub fn get_dark_mode() -> Result<bool, String> {
    let output = Command::new("gsettings")
        .arg("get")
        .arg("org.gnome.desktop.interface")
        .arg("color-scheme")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| format!("Failed to run gsettings: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("gsettings get failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.contains("prefer-dark"))
}

pub fn set_dark_mode(dark: bool) -> Result<(), String> {
    let scheme = if dark { "prefer-dark" } else { "default" };
    run_checked("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", scheme])
}

pub fn toggle_dark_mode() -> Result<bool, String> {
    let current = get_dark_mode()?;
    let target = !current;
    set_dark_mode(target)?;
    Ok(target)
}

pub fn get_night_light() -> Result<bool, String> {
    let output = Command::new("gsettings")
        .arg("get")
        .arg("org.gnome.settings-daemon.plugins.color")
        .arg("night-light-enabled")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| format!("Failed to run gsettings: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("gsettings get night-light failed: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim() == "true")
}

pub fn set_night_light(enabled: bool) -> Result<(), String> {
    let val = if enabled { "true" } else { "false" };
    run_checked(
        "gsettings",
        &[
            "set",
            "org.gnome.settings-daemon.plugins.color",
            "night-light-enabled",
            val,
        ],
    )
}

pub fn toggle_night_light() -> Result<bool, String> {
    let current = get_night_light()?;
    let target = !current;
    set_night_light(target)?;
    Ok(target)
}

pub fn set_brightness(percent: u8) -> Result<(), String> {
    let clamped = i32::from(percent.min(100));
    let conn = zbus::blocking::Connection::session()
        .map_err(|err| format!("Failed connecting to session D-Bus: {err}"))?;
    let val = zbus::zvariant::Value::from(clamped);
    conn.call_method(
        Some("org.gnome.SettingsDaemon.Power"),
        "/org/gnome/SettingsDaemon/Power",
        Some("org.freedesktop.DBus.Properties"),
        "Set",
        &("org.gnome.SettingsDaemon.Power.Screen", "Brightness", val),
    )
    .map_err(|err| format!("Failed setting brightness via GNOME Power: {err}"))?;
    Ok(())
}

pub fn step_brightness(up: bool) -> Result<i32, String> {
    let method = if up { "StepUp" } else { "StepDown" };
    let conn = zbus::blocking::Connection::session()
        .map_err(|err| format!("Failed connecting to session D-Bus: {err}"))?;
    let reply = conn
        .call_method(
            Some("org.gnome.SettingsDaemon.Power"),
            "/org/gnome/SettingsDaemon/Power",
            Some("org.gnome.SettingsDaemon.Power.Screen"),
            method,
            &(),
        )
        .map_err(|err| format!("Failed stepping brightness via GNOME Power: {err}"))?;
    let (new_pct, _connector): (i32, String) = reply
        .body()
        .deserialize()
        .map_err(|err| format!("Invalid brightness reply: {err}"))?;
    Ok(new_pct)
}

pub fn set_volume(percent: u8) -> Result<(), String> {
    let clamped = percent.min(100);
    let level = format!("{:.2}", f64::from(clamped) / 100.0);
    run_checked("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &level])
}

pub fn adjust_volume(delta_percent: i8) -> Result<(), String> {
    let clamped = delta_percent.clamp(-100, 100);
    let step = if clamped >= 0 {
        format!("{clamped}%+")
    } else {
        format!("{}%-", clamped.unsigned_abs())
    };
    if clamped >= 0 {
        run_checked("wpctl", &["set-volume", "--limit", "1.0", "@DEFAULT_AUDIO_SINK@", &step])
    } else {
        run_checked("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &step])
    }
}

pub fn set_mute(muted: bool) -> Result<(), String> {
    let flag = if muted { "1" } else { "0" };
    run_checked("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", flag])
}

pub fn toggle_mute() -> Result<(), String> {
    run_checked("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
}

pub fn set_wifi(enabled: bool) -> Result<(), String> {
    let state = if enabled { "on" } else { "off" };
    run_checked("nmcli", &["radio", "wifi", state])
}

pub fn set_bluetooth(enabled: bool) -> Result<(), String> {
    let state = if enabled { "on" } else { "off" };
    run_checked("bluetoothctl", &["power", state])
}

pub fn power_action(cmd: PowerCmd) -> Result<(), String> {
    match cmd {
        PowerCmd::Lock => run_checked("loginctl", &["lock-session"]),
        PowerCmd::Suspend => run_checked("systemctl", &["suspend"]),
        PowerCmd::Logout => {
            if let Ok(session_id) = env::var("XDG_SESSION_ID") {
                let clean = session_id.trim();
                if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return run_checked("loginctl", &["terminate-session", clean]);
                }
            }
            let user = env::var("USER")
                .map_err(|_| "Could not determine current session or user for logout.".to_string())?;
            let clean_user = user.trim();
            if clean_user.is_empty()
                || !clean_user
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err("Invalid USER value for logout.".to_string());
            }
            run_checked("loginctl", &["terminate-user", clean_user])
        }
        PowerCmd::Reboot => run_checked("systemctl", &["reboot"]),
        PowerCmd::Shutdown => run_checked("systemctl", &["poweroff"]),
    }
}

fn run_checked(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| format!("Failed to execute {program}: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        if detail.is_empty() {
            return Err(format!("{program} exited with status {}", output.status));
        }
        return Err(format!("{program} failed: {detail}"));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_whitelisted_payloads_and_rejects_injection() {
        assert_eq!(
            SystemAction::from_payload("system:dark_mode:on").unwrap(),
            SystemAction::SetDarkMode(true)
        );
        assert_eq!(
            SystemAction::from_payload("system:volume:set:45").unwrap(),
            SystemAction::SetVolume(45)
        );
        assert_eq!(
            SystemAction::from_payload("system:power:reboot").unwrap(),
            SystemAction::Power(PowerCmd::Reboot)
        );
        assert!(SystemAction::from_payload("system:volume:set:150").is_err());
        assert!(SystemAction::from_payload("system:power:reboot; rm -rf /").is_err());
        assert!(SystemAction::from_payload("sh -c id").is_err());
    }

    #[test]
    fn enforces_confirmation_for_destructive_power_actions() {
        assert!(execute_system_payload("system:power:reboot", false).is_err());
        assert!(execute_system_payload("system:power:shutdown", false).is_err());
        assert!(execute_system_payload("system:power:logout", false).is_err());
        assert!(SystemAction::Power(PowerCmd::Reboot).requires_confirm());
        assert!(SystemAction::Power(PowerCmd::Shutdown).requires_confirm());
        assert!(SystemAction::Power(PowerCmd::Logout).requires_confirm());
        assert!(!SystemAction::Power(PowerCmd::Suspend).requires_confirm());
        assert!(!SystemAction::Power(PowerCmd::Lock).requires_confirm());
    }

    #[test]
    fn parses_dynamic_volume_queries() {
        let items = search_system_commands("volume 42%");
        assert!(!items.is_empty());
        assert_eq!(items[0].title, "Set Volume to 42%");
        assert_eq!(items[0].action.payload, "system:volume:set:42");

        let clamped = search_system_commands("vol 250");
        assert_eq!(clamped[0].title, "Set Volume to 100%");
    }

    #[test]
    fn marks_destructive_items_with_requires_confirm() {
        let reboot = search_system_commands("reboot");
        assert!(reboot.iter().any(|i| i.title == "Reboot" && i.requires_confirm == Some(true)));

        let wifi = search_system_commands("wifi off");
        assert!(wifi.iter().any(|i| i.title == "Turn Wi-Fi Off" && i.requires_confirm.is_none()));
    }
}
