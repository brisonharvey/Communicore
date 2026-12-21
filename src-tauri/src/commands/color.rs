use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use futures_util::StreamExt;
use std::collections::HashMap;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, MatchRule, MessageStream};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_rgb_string(self) -> String {
        format!("rgb({}, {}, {})", self.r, self.g, self.b)
    }

    pub fn to_hsl(self) -> (u16, u8, u8) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let l = (max + min) / 2.0;

        let s = if delta.abs() < 1e-9 {
            0.0
        } else {
            delta / (1.0 - (2.0 * l - 1.0).abs())
        };

        let mut h = if delta.abs() < 1e-9 {
            0.0
        } else if (max - r).abs() < 1e-9 {
            60.0 * (((g - b) / delta) % 6.0)
        } else if (max - g).abs() < 1e-9 {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        if h < 0.0 {
            h += 360.0;
        }
        (h.round() as u16 % 360, (s * 100.0).round() as u8, (l * 100.0).round() as u8)
    }

    pub fn to_hsl_string(self) -> String {
        let (h, s, l) = self.to_hsl();
        format!("hsl({h}, {s}%, {l}%)")
    }
}

fn hsl_to_rgb(h: f64, s_pct: f64, l_pct: f64) -> Rgb {
    let h = h.rem_euclid(360.0);
    let s = (s_pct / 100.0).clamp(0.0, 1.0);
    let l = (l_pct / 100.0).clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;

    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    Rgb {
        r: ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        g: ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        b: ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    }
}

pub fn parse_color(query: &str) -> Option<Rgb> {
    let trimmed = query.trim();

    // 1. #RGB or #RRGGBB
    if let Some(hex) = trimmed.strip_prefix('#') {
        if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let mut chars = hex.chars();
            let r = u8::from_str_radix(&format!("{0}{0}", chars.next()?), 16).ok()?;
            let g = u8::from_str_radix(&format!("{0}{0}", chars.next()?), 16).ok()?;
            let b = u8::from_str_radix(&format!("{0}{0}", chars.next()?), 16).ok()?;
            return Some(Rgb { r, g, b });
        }
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(Rgb { r, g, b });
        }
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();

    // 2. rgb(r, g, b)
    if let Some(inner) = lower
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
        .or_else(|| lower.strip_prefix("rgb "))
    {
        let nums: Vec<u8> = inner
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<u8>().ok())
            .collect::<Option<Vec<_>>>()?;
        if nums.len() == 3 {
            return Some(Rgb {
                r: nums[0],
                g: nums[1],
                b: nums[2],
            });
        }
    }

    // 3. hsl(h, s%, l%)
    if let Some(inner) = lower
        .strip_prefix("hsl(")
        .and_then(|s| s.strip_suffix(')'))
        .or_else(|| lower.strip_prefix("hsl "))
    {
        let nums: Vec<f64> = inner
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_end_matches('%').trim_end_matches("deg").parse::<f64>().ok())
            .collect::<Option<Vec<_>>>()?;
        if nums.len() == 3 {
            return Some(hsl_to_rgb(nums[0], nums[1], nums[2]));
        }
    }

    None
}

const TAILWIND_SWATCHES: &[(&str, u8, u8, u8)] = &[
    ("slate-900", 15, 23, 42),
    ("slate-500", 100, 116, 139),
    ("slate-200", 226, 232, 240),
    ("white", 255, 255, 255),
    ("black", 0, 0, 0),
    ("red-500", 239, 68, 68),
    ("rose-400", 251, 113, 133),
    ("orange-500", 249, 115, 22),
    ("amber-400", 251, 191, 36),
    ("yellow-400", 250, 204, 21),
    ("lime-400", 163, 230, 53),
    ("emerald-400", 52, 211, 153),
    ("emerald-500", 16, 185, 129),
    ("teal-400", 45, 212, 191),
    ("cyan-400", 34, 211, 238),
    ("sky-400", 56, 189, 248),
    ("blue-500", 59, 130, 246),
    ("indigo-500", 99, 102, 241),
    ("violet-500", 139, 92, 246),
    ("purple-500", 168, 85, 247),
    ("fuchsia-400", 232, 121, 249),
    ("pink-400", 244, 114, 182),
];

fn nearest_tailwind(rgb: Rgb) -> &'static str {
    TAILWIND_SWATCHES
        .iter()
        .min_by_key(|(_, r, g, b)| {
            let dr = i32::from(rgb.r) - i32::from(*r);
            let dg = i32::from(rgb.g) - i32::from(*g);
            let db = i32::from(rgb.b) - i32::from(*b);
            dr * dr + dg * dg + db * db
        })
        .map(|(name, _, _, _)| *name)
        .unwrap_or("slate-500")
}

/// Evaluates inline color codes (`#38bdf8`, `rgb(56,189,248)`, `hsl(...)`) and eyedropper commands.
pub fn try_color(query: &str) -> Option<Vec<LauncherItem>> {
    let trimmed = query.trim();
    let lower = trimmed.to_ascii_lowercase();

    if matches!(
        lower.as_str(),
        "pick color" | "color picker" | "eyedropper" | "color" | "colour" | "pick colour"
    ) {
        return Some(vec![LauncherItem {
            id: "color:pick".to_string(),
            category: LauncherCategory::Color,
            title: "Pick Screen Color (Wayland Eyedropper)".to_string(),
            subtitle: Some(
                "Uses GNOME Desktop Portal · Copies #RRGGBB & opens color conversions · ↵ Pick"
                    .to_string(),
            ),
            icon: Some("#38BDF8".to_string()),
            score: 985,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::PickColor,
                payload: "portal:pick_color".to_string(),
            },
        }]);
    }

    let rgb = parse_color(trimmed)?;
    let hex = rgb.to_hex();
    let rgb_str = rgb.to_rgb_string();
    let hsl_str = rgb.to_hsl_string();
    let tw = nearest_tailwind(rgb);

    Some(vec![
        LauncherItem {
            id: format!("color:hex:{hex}"),
            category: LauncherCategory::Color,
            title: hex.clone(),
            subtitle: Some(format!("HEX · {rgb_str} · {hsl_str} · ↵ Copy")),
            icon: Some(hex.clone()),
            score: 985,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: hex.clone(),
            },
        },
        LauncherItem {
            id: format!("color:rgb:{hex}"),
            category: LauncherCategory::Color,
            title: rgb_str.clone(),
            subtitle: Some("CSS RGB · ↵ Copy".to_string()),
            icon: Some(hex.clone()),
            score: 975,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: rgb_str,
            },
        },
        LauncherItem {
            id: format!("color:hsl:{hex}"),
            category: LauncherCategory::Color,
            title: hsl_str.clone(),
            subtitle: Some("CSS HSL · ↵ Copy".to_string()),
            icon: Some(hex.clone()),
            score: 965,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: hsl_str,
            },
        },
        LauncherItem {
            id: format!("color:tw:{hex}"),
            category: LauncherCategory::Color,
            title: format!("Nearest Tailwind: {tw}"),
            subtitle: Some("Closest standard Tailwind token · ↵ Copy".to_string()),
            icon: Some(hex),
            score: 955,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: tw.to_string(),
            },
        },
    ])
}

/// Invokes GNOME's native Wayland `org.freedesktop.portal.Screenshot.PickColor` over D-Bus.
pub async fn pick_screen_color_portal() -> Result<String, String> {
    let conn = Connection::session()
        .await
        .map_err(|err| format!("Failed connecting to session D-Bus: {err}"))?;

    let unique_name = conn
        .unique_name()
        .ok_or_else(|| "D-Bus connection missing unique name.".to_string())?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");

    let token = format!("communicore_pick_{}", uuid::Uuid::new_v4().simple());
    let expected_path = format!("/org/freedesktop/portal/desktop/request/{unique_name}/{token}");

    let rule = MatchRule::builder()
        .msg_type(zbus::MessageType::Signal)
        .interface("org.freedesktop.portal.Request")
        .map_err(|e| format!("Invalid D-Bus match rule: {e}"))?
        .member("Response")
        .map_err(|e| format!("Invalid D-Bus match rule: {e}"))?
        .path(expected_path.as_str())
        .map_err(|e| format!("Invalid D-Bus request path: {e}"))?
        .build();

    let mut stream = MessageStream::for_match_rule(rule, &conn, Some(4))
        .await
        .map_err(|err| format!("Failed subscribing to portal Response signal: {err}"))?;

    let mut options: HashMap<&str, Value<'_>> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));

    let reply = conn
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Screenshot"),
            "PickColor",
            &("", options),
        )
        .await
        .map_err(|err| format!("Desktop portal PickColor failed: {err}"))?;

    let _request_handle: OwnedObjectPath = reply
        .body()
        .deserialize()
        .map_err(|err| format!("Invalid portal handle reply: {err}"))?;

    let msg = tokio::time::timeout(std::time::Duration::from_secs(60), stream.next())
        .await
        .map_err(|_| "Color picker timed out.".to_string())?
        .ok_or_else(|| "D-Bus signal stream closed unexpectedly.".to_string())?
        .map_err(|err| format!("Error reading portal response: {err}"))?;

    let (response_code, results): (u32, HashMap<String, OwnedValue>) = msg
        .body()
        .deserialize()
        .map_err(|err| format!("Failed decoding portal color response: {err}"))?;

    if response_code != 0 {
        return Err("Color pick cancelled.".to_string());
    }

    let color_val = results
        .get("color")
        .ok_or_else(|| "Portal response did not include a color tuple.".to_string())?;

    let (rf, gf, bf): (f64, f64, f64) = color_val
        .try_clone()
        .map_err(|err| format!("Could not read color value: {err}"))?
        .try_into()
        .map_err(|err| format!("Unexpected color tuple type: {err}"))?;

    let rgb = Rgb {
        r: (rf.clamp(0.0, 1.0) * 255.0).round() as u8,
        g: (gf.clamp(0.0, 1.0) * 255.0).round() as u8,
        b: (bf.clamp(0.0, 1.0) * 255.0).round() as u8,
    };
    Ok(rgb.to_hex())
}

/// Invokes GNOME's native Wayland `org.freedesktop.portal.Screenshot.Screenshot` over D-Bus.
/// Returns the saved file path (or URI) on success.
pub async fn take_screenshot_portal() -> Result<String, String> {
    let conn = Connection::session()
        .await
        .map_err(|err| format!("Failed connecting to session D-Bus: {err}"))?;

    let unique_name = conn
        .unique_name()
        .ok_or_else(|| "D-Bus connection missing unique name.".to_string())?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");

    let token = format!("communicore_shot_{}", uuid::Uuid::new_v4().simple());
    let expected_path = format!("/org/freedesktop/portal/desktop/request/{unique_name}/{token}");

    let rule = MatchRule::builder()
        .msg_type(zbus::MessageType::Signal)
        .interface("org.freedesktop.portal.Request")
        .map_err(|e| format!("Invalid D-Bus match rule: {e}"))?
        .member("Response")
        .map_err(|e| format!("Invalid D-Bus match rule: {e}"))?
        .path(expected_path.as_str())
        .map_err(|e| format!("Invalid D-Bus request path: {e}"))?
        .build();

    let mut stream = MessageStream::for_match_rule(rule, &conn, Some(4))
        .await
        .map_err(|err| format!("Failed subscribing to portal Response signal: {err}"))?;

    let mut options: HashMap<&str, Value<'_>> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("interactive", Value::from(true));

    let reply = conn
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Screenshot"),
            "Screenshot",
            &("", options),
        )
        .await
        .map_err(|err| format!("Desktop portal Screenshot failed: {err}"))?;

    let _request_handle: OwnedObjectPath = reply
        .body()
        .deserialize()
        .map_err(|err| format!("Invalid portal handle reply: {err}"))?;

    let msg = tokio::time::timeout(std::time::Duration::from_secs(90), stream.next())
        .await
        .map_err(|_| "Screenshot timed out.".to_string())?
        .ok_or_else(|| "D-Bus signal stream closed unexpectedly.".to_string())?
        .map_err(|err| format!("Error reading portal response: {err}"))?;

    let (response_code, results): (u32, HashMap<String, OwnedValue>) = msg
        .body()
        .deserialize()
        .map_err(|err| format!("Failed decoding portal screenshot response: {err}"))?;

    if response_code != 0 {
        return Err("Screenshot cancelled.".to_string());
    }

    let uri: String = results
        .get("uri")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| String::try_from(v).ok())
        .unwrap_or_else(|| "Screenshot saved".to_string());

    let raw_path = uri.strip_prefix("file://").unwrap_or(&uri);
    Ok(percent_decode_path(raw_path))
}

fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_rgb_and_hsl_colors() {
        let c1 = parse_color("#38bdf8").expect("hex6");
        assert_eq!(c1, Rgb { r: 56, g: 189, b: 248 });
        assert_eq!(c1.to_hex(), "#38BDF8");
        assert_eq!(nearest_tailwind(c1), "sky-400");

        let c2 = parse_color("#0f8").expect("hex3");
        assert_eq!(c2, Rgb { r: 0, g: 255, b: 136 });

        let c3 = parse_color("rgb(56, 189, 248)").expect("rgb");
        assert_eq!(c3, c1);

        let c4 = parse_color("hsl(198, 93%, 60%)").expect("hsl");
        assert!((i32::from(c4.r) - 56).abs() <= 4);
        assert!((i32::from(c4.g) - 189).abs() <= 4);
        assert!((i32::from(c4.b) - 248).abs() <= 4);

        let items = try_color("pick color").expect("pick");
        assert_eq!(items[0].action.action_type, LauncherActionType::PickColor);
    }
}
