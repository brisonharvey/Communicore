use serde::Serialize;
use std::env;
use std::path::Path;
use std::process::{Command, Stdio};

const GNOME_MEDIA_KEYS_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const GNOME_CUSTOM_BINDING_SCHEMA: &str =
    "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const COMMUNICORE_BINDING_PATH: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/communicore/";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCheck {
    pub id: String,
    pub name: String,
    pub purpose: String,
    pub installed: bool,
    pub resolved_path: Option<String>,
    pub apt_package: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemHealthReport {
    pub desktop: String,
    pub session_type: String,
    pub is_gnome: bool,
    pub hotkey_bound: bool,
    pub hotkey_binding: Option<String>,
    pub detected_terminal: Option<String>,
    pub tools: Vec<ToolCheck>,
    pub install_hint: Option<String>,
}

fn find_in_path(candidates: &[&str]) -> Option<String> {
    let path_var = env::var_os("PATH").unwrap_or_default();
    for bin in candidates {
        if bin.starts_with('/') {
            if Path::new(bin).is_file() {
                return Some((*bin).to_string());
            }
            continue;
        }
        for dir in env::split_paths(&path_var) {
            let full = dir.join(bin);
            if full.is_file() {
                return Some(full.to_string_lossy().to_string());
            }
        }
    }
    None
}

fn is_gnome_desktop(desktop: &str) -> bool {
    let lower = desktop.to_ascii_lowercase();
    lower.contains("gnome") || lower.contains("zorin") || lower.contains("ubuntu")
}

/// Parses a GVariant string array like `['a', 'b']` or `@as []` into a `Vec<String>`.
pub fn parse_gvariant_string_list(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "@as []" || trimmed == "[]" {
        return Vec::new();
    }
    let inner = trimmed
        .strip_prefix("@as")
        .unwrap_or(trimmed)
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']');

    inner
        .split(',')
        .filter_map(|part| {
            let cleaned = part.trim().trim_matches('\'').trim_matches('"').trim();
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned.to_string())
            }
        })
        .collect()
}

/// Formats a slice of paths back into a GVariant string array accepted by `gsettings set`.
pub fn format_gvariant_string_list(items: &[String]) -> String {
    if items.is_empty() {
        return "@as []".to_string();
    }
    let joined = items
        .iter()
        .map(|s| format!("'{}'", s.replace('\'', "")))
        .collect::<Vec<_>>()
        .join(", ");
    format!("[{joined}]")
}

fn read_gnome_communicore_binding() -> Option<String> {
    let output = Command::new("gsettings")
        .arg("get")
        .arg(GNOME_MEDIA_KEYS_SCHEMA)
        .arg("custom-keybindings")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let list = parse_gvariant_string_list(&String::from_utf8_lossy(&output.stdout));
    for path in list {
        let schema_with_path = format!("{GNOME_CUSTOM_BINDING_SCHEMA}:{path}");
        let cmd_out = Command::new("gsettings")
            .arg("get")
            .arg(&schema_with_path)
            .arg("command")
            .stdin(Stdio::null())
            .output()
            .ok();
        let cmd_str = cmd_out
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        if cmd_str.contains("communicore") && cmd_str.contains("--toggle") {
            let bind_out = Command::new("gsettings")
                .arg("get")
                .arg(&schema_with_path)
                .arg("binding")
                .stdin(Stdio::null())
                .output()
                .ok()?;
            let binding = String::from_utf8_lossy(&bind_out.stdout)
                .trim()
                .trim_matches('\'')
                .to_string();
            if !binding.is_empty() {
                return Some(binding);
            }
        }
    }
    None
}

pub fn check_system_health() -> SystemHealthReport {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "unknown".to_string());
    let session_type = env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_string());
    let is_gnome = is_gnome_desktop(&desktop);

    let hotkey_binding = if is_gnome {
        read_gnome_communicore_binding()
    } else {
        None
    };

    let detected_terminal = find_in_path(&[
        "ghostty",
        "/snap/bin/ghostty",
        "kgx",
        "gnome-terminal",
        "kitty",
        "alacritty",
        "wezterm",
        "x-terminal-emulator",
    ])
    .and_then(|p| {
        Path::new(&p)
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
    });

    let specs: &[(&str, &str, &str, &[&str], &str)] = &[
        (
            "fd",
            "fd / fdfind",
            "Fast local file search",
            &["fd", "fdfind"],
            "fd-find",
        ),
        (
            "rg",
            "ripgrep (rg)",
            "Fast full-text content search (`in`)",
            &["rg"],
            "ripgrep",
        ),
        (
            "aspell",
            "GNU Aspell",
            "Offline spell check (`spell`)",
            &["aspell"],
            "aspell",
        ),
        (
            "wl-copy",
            "wl-clipboard",
            "Wayland image & secret clipboard copy",
            &["wl-copy"],
            "wl-clipboard",
        ),
        (
            "playerctl",
            "playerctl",
            "Spotify / MPRIS playback controls (`sp`)",
            &["playerctl"],
            "playerctl",
        ),
        (
            "wpctl",
            "WirePlumber (wpctl)",
            "Volume & audio device switcher (`audio` / `mic`)",
            &["wpctl"],
            "wireplumber",
        ),
        (
            "nmcli",
            "NetworkManager (nmcli)",
            "Wi-Fi toggle controls",
            &["nmcli"],
            "network-manager",
        ),
        (
            "bitwarden",
            "Bitwarden CLI (rbw / bw)",
            "Optional Bitwarden vault plugin (`bw`)",
            &["rbw", "bw"],
            "rbw",
        ),
        (
            "ydotool",
            "ydotool (Auto-Paste)",
            "Optional immediate Ctrl+V paste on Wayland (needs ydotoold)",
            &["ydotool"],
            "ydotool",
        ),
    ];

    let mut tools = Vec::with_capacity(specs.len());
    let mut missing_apt = Vec::new();
    for (id, name, purpose, bins, pkg) in specs {
        let resolved_path = find_in_path(bins);
        let installed = resolved_path.is_some();
        if !installed && *id != "bitwarden" && *id != "ydotool" {
            missing_apt.push(*pkg);
        }
        tools.push(ToolCheck {
            id: (*id).to_string(),
            name: (*name).to_string(),
            purpose: (*purpose).to_string(),
            installed,
            resolved_path,
            apt_package: (*pkg).to_string(),
        });
    }

    let install_hint = if missing_apt.is_empty() {
        None
    } else {
        Some(format!("sudo apt install -y {}", missing_apt.join(" ")))
    };

    SystemHealthReport {
        desktop,
        session_type,
        is_gnome,
        hotkey_bound: hotkey_binding.is_some(),
        hotkey_binding,
        detected_terminal,
        tools,
        install_hint,
    }
}

/// Safely binds a whitelisted GNOME Wayland custom shortcut (`<Super>space` or `<Alt>space`)
/// to `/usr/bin/communicore --toggle` using separate `gsettings` `.arg()` calls (no `sh -c`).
pub fn bind_gnome_hotkey(shortcut: &str) -> Result<String, String> {
    let canonical = match shortcut.trim() {
        "<Super>space" | "Super+Space" => "<Super>space",
        "<Alt>space" | "Alt+Space" => "<Alt>space",
        other => {
            return Err(format!(
                "Unsupported shortcut `{other}`. Choose Super+Space or Alt+Space."
            ));
        }
    };

    let current_out = Command::new("gsettings")
        .arg("get")
        .arg(GNOME_MEDIA_KEYS_SCHEMA)
        .arg("custom-keybindings")
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("Failed to query GNOME gsettings: {err}"))?;

    if !current_out.status.success() {
        return Err("GNOME gsettings schema not available on this desktop.".to_string());
    }

    let mut list = parse_gvariant_string_list(&String::from_utf8_lossy(&current_out.stdout));
    if !list.iter().any(|p| p == COMMUNICORE_BINDING_PATH) {
        list.push(COMMUNICORE_BINDING_PATH.to_string());
    }
    let formatted_list = format_gvariant_string_list(&list);

    let schema_with_path = format!("{GNOME_CUSTOM_BINDING_SCHEMA}:{COMMUNICORE_BINDING_PATH}");
    let toggle_cmd = if Path::new("/usr/bin/communicore").is_file() {
        "/usr/bin/communicore --toggle".to_string()
    } else if let Ok(exe) = env::current_exe() {
        format!("{} --toggle", exe.display())
    } else {
        "communicore --toggle".to_string()
    };

    for (key, val) in [
        ("name", "Toggle Communicore"),
        ("command", toggle_cmd.as_str()),
        ("binding", canonical),
    ] {
        let status = Command::new("gsettings")
            .arg("set")
            .arg(&schema_with_path)
            .arg(key)
            .arg(val)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|err| format!("Failed to set GNOME keybinding {key}: {err}"))?;
        if !status.success() {
            return Err(format!("gsettings rejected keybinding field `{key}`."));
        }
    }

    let list_status = Command::new("gsettings")
        .arg("set")
        .arg(GNOME_MEDIA_KEYS_SCHEMA)
        .arg("custom-keybindings")
        .arg(&formatted_list)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|err| format!("Failed to register GNOME custom-keybindings list: {err}"))?;

    if !list_status.success() {
        return Err("Failed to update GNOME custom-keybindings list.".to_string());
    }

    let pretty = if canonical == "<Super>space" {
        "Super+Space"
    } else {
        "Alt+Space"
    };
    Ok(format!("Bound {pretty} to `{toggle_cmd}` in GNOME"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_gvariant_string_lists() {
        assert!(parse_gvariant_string_list("@as []").is_empty());
        assert!(parse_gvariant_string_list("[]").is_empty());

        let parsed = parse_gvariant_string_list(
            "['/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/']",
        );
        assert_eq!(parsed.len(), 1);
        assert!(parsed[0].ends_with("custom0/"));

        let mut next = parsed.clone();
        next.push(COMMUNICORE_BINDING_PATH.to_string());
        let formatted = format_gvariant_string_list(&next);
        assert_eq!(parse_gvariant_string_list(&formatted), next);
    }

    #[test]
    fn rejects_non_whitelisted_shortcuts() {
        assert!(bind_gnome_hotkey("rm -rf /").is_err());
        assert!(bind_gnome_hotkey("<Ctrl><Alt>Delete").is_err());
    }
}
