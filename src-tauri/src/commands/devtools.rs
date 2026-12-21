use crate::commands::clipboard::sha256_hex;
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::{DateTime, Local, Utc};
use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use rand::Rng;
use serde_json::Value;
use uuid::Uuid;

const PASS_CHARSET: &[u8] =
    b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_+=";

const WORDLIST: &[&str] = &[
    "beacon", "spaceship", "horizon", "cosmos", "nebula", "orbit", "prism", "quasar",
    "velvet", "aurora", "cipher", "kinetic", "photon", "quartz", "summit", "vector",
    "zenith", "cobalt", "ember", "glacier", "harbor", "indigo", "jasper", "lagoon",
    "meteor", "nova", "opal", "pulse", "radiant", "solstice", "tempo", "vertex",
    "atlas", "breeze", "canyon", "delta", "echo", "falcon", "granite", "helix",
    "ion", "juniper", "kestrel", "lantern", "mirage", "nimbus", "obsidian", "pioneer",
];

const LOREM_WORDS: &[&str] = &[
    "lorem", "ipsum", "dolor", "sit", "amet", "consectetur", "adipiscing", "elit",
    "sed", "do", "eiusmod", "tempor", "incididunt", "ut", "labore", "et", "dolore",
    "magna", "aliqua", "enim", "ad", "minim", "veniam", "quis", "nostrud",
    "exercitation", "ullamco", "laboris", "nisi", "aliquip", "ex", "ea", "commodo",
    "consequat", "duis", "aute", "irure", "in", "reprehenderit", "voluptate",
    "velit", "esse", "cillum", "fugiat", "nulla", "pariatur",
];

fn generate_password(len: usize) -> String {
    let clamped = len.clamp(8, 128);
    let mut rng = OsRng;
    (0..clamped)
        .map(|_| {
            let idx = rng.gen_range(0..PASS_CHARSET.len());
            PASS_CHARSET[idx] as char
        })
        .collect()
}

fn generate_passphrase(words: usize) -> String {
    let count = words.clamp(3, 10);
    let mut rng = OsRng;
    let mut parts: Vec<String> = (0..count)
        .map(|_| {
            (*WORDLIST.choose(&mut rng).unwrap_or(&"beacon")).to_string()
        })
        .collect();
    let num: u16 = rng.gen_range(10..100);
    parts.push(num.to_string());
    parts.join("-")
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            other => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{other:02X}");
            }
        }
    }
    out
}

fn percent_decode(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                    .map_err(|_| "Invalid percent escape".to_string())?;
                let val = u8::from_str_radix(hex, 16)
                    .map_err(|_| format!("Invalid hex escape: %{hex}"))?;
                out.push(val);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| "Decoded bytes are not valid UTF-8.".to_string())
}

fn decode_jwt_part(segment: &str) -> Option<Value> {
    let bytes = URL_SAFE_NO_PAD
        .decode(segment)
        .or_else(|_| URL_SAFE.decode(segment))
        .ok()?;
    serde_json::from_slice::<Value>(&bytes).ok()
}

fn format_jwt_timestamp(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .map(|dt| dt.with_timezone(&Local).format("%Y-%m-%d %H:%M %Z").to_string())
        .unwrap_or_else(|| ts.to_string())
}

fn generate_lorem(words: usize) -> String {
    let count = words.clamp(5, 250);
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let w = LOREM_WORDS[i % LOREM_WORDS.len()];
        if i == 0 {
            let mut chars = w.chars();
            if let Some(first) = chars.next() {
                out.push(format!("{}{}", first.to_ascii_uppercase(), chars.as_str()));
            }
        } else {
            out.push(w.to_string());
        }
    }
    let mut text = out.join(" ");
    text.push('.');
    text
}

/// Evaluates offline developer micro-tools (`uuid`, `pass`, `b64`, `url`, `sha256`, `jwt`, `lorem`).
pub fn try_devtool(query: &str) -> Option<Vec<LauncherItem>> {
    let trimmed = query.trim();
    let lower = trimmed.to_ascii_lowercase();

    // 1. UUID generator
    if lower == "uuid" || lower == "uuid4" || lower == "guid" {
        let id = Uuid::new_v4();
        let standard = id.hyphenated().to_string();
        let upper = standard.to_uppercase();
        let simple = id.simple().to_string();
        return Some(vec![
            LauncherItem {
                id: "devtool:uuid:std".into(),
                category: LauncherCategory::Devtool,
                title: standard.clone(),
                subtitle: Some("UUID v4 (lowercase) · ↵ Copy".into()),
                icon: None,
                score: 980,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: standard,
                },
            },
            LauncherItem {
                id: "devtool:uuid:upper".into(),
                category: LauncherCategory::Devtool,
                title: upper.clone(),
                subtitle: Some("UUID v4 (UPPERCASE) · ↵ Copy".into()),
                icon: None,
                score: 970,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: upper,
                },
            },
            LauncherItem {
                id: "devtool:uuid:simple".into(),
                category: LauncherCategory::Devtool,
                title: simple.clone(),
                subtitle: Some("UUID v4 (no hyphens) · ↵ Copy".into()),
                icon: None,
                score: 960,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: simple,
                },
            },
        ]);
    }

    // 2. Cryptographic password / passphrase generator (CopySensitive — skipped from history + 30s auto-clear)
    if lower == "pass" || lower.starts_with("pass ") || lower == "passphrase" {
        let len: usize = if let Some(raw_arg) = lower.strip_prefix("pass ") {
            let trimmed_arg = raw_arg.trim();
            if trimmed_arg.is_empty() {
                20
            } else if trimmed_arg.chars().all(|c| c.is_ascii_digit()) {
                trimmed_arg.parse::<usize>().ok()?.clamp(8, 128)
            } else {
                // Don't hijack normal queries such as "pass reset" or "pass manager"
                return None;
            }
        } else {
            20
        };
        let pw = generate_password(len);
        let phrase = generate_passphrase(4);
        return Some(vec![
            LauncherItem {
                id: "devtool:pass:random".into(),
                category: LauncherCategory::Devtool,
                title: format!("Generate {len}-char Password"),
                subtitle: Some("CSPRNG · Copies securely (hidden from clipboard history, clears in 30s)".into()),
                icon: None,
                score: 980,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::CopySensitive,
                    payload: pw,
                },
            },
            LauncherItem {
                id: "devtool:pass:phrase".into(),
                category: LauncherCategory::Devtool,
                title: "Generate 4-Word Passphrase".into(),
                subtitle: Some("Memorable hyphenated words + digits · Copies securely (clears in 30s)".into()),
                icon: None,
                score: 970,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::CopySensitive,
                    payload: phrase,
                },
            },
        ]);
    }

    // 3. Base64 encode / decode
    if let Some(rest) = trimmed
        .strip_prefix("b64 ")
        .or_else(|| trimmed.strip_prefix("B64 "))
    {
        if !rest.is_empty() {
            let encoded = STANDARD.encode(rest.as_bytes());
            let mut items = vec![LauncherItem {
                id: "devtool:b64:enc".into(),
                category: LauncherCategory::Devtool,
                title: encoded.clone(),
                subtitle: Some("Base64 Encoded · ↵ Copy".into()),
                icon: None,
                score: 975,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: encoded,
                },
            }];
            if let Ok(decoded_bytes) = STANDARD
                .decode(rest.trim())
                .or_else(|_| URL_SAFE_NO_PAD.decode(rest.trim()))
            {
                if let Ok(decoded) = String::from_utf8(decoded_bytes) {
                    if !decoded.trim().is_empty() {
                        items.push(LauncherItem {
                            id: "devtool:b64:dec".into(),
                            category: LauncherCategory::Devtool,
                            title: decoded.clone(),
                            subtitle: Some("Base64 Decoded · ↵ Copy".into()),
                            icon: None,
                            score: 970,
                            requires_confirm: None,
                            action: LauncherAction {
                                action_type: LauncherActionType::Copy,
                                payload: decoded,
                            },
                        });
                    }
                }
            }
            return Some(items);
        }
    }

    if let Some(rest) = trimmed
        .strip_prefix("b64d ")
        .or_else(|| trimmed.strip_prefix("B64D "))
    {
        let decoded = STANDARD
            .decode(rest.trim())
            .or_else(|_| URL_SAFE_NO_PAD.decode(rest.trim()))
            .ok()
            .and_then(|b| String::from_utf8(b).ok());
        return Some(vec![match decoded {
            Some(text) => LauncherItem {
                id: "devtool:b64d:ok".into(),
                category: LauncherCategory::Devtool,
                title: text.clone(),
                subtitle: Some("Base64 Decoded · ↵ Copy".into()),
                icon: None,
                score: 980,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: text,
                },
            },
            None => LauncherItem {
                id: "devtool:b64d:err".into(),
                category: LauncherCategory::Devtool,
                title: "Invalid Base64 Input".into(),
                subtitle: Some("Could not decode UTF-8 text from Base64".into()),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "devtool:noop".to_string(),
                },
            },
        }]);
    }

    // 4. URL encode / decode
    if let Some(rest) = trimmed
        .strip_prefix("url ")
        .or_else(|| trimmed.strip_prefix("URL "))
    {
        if !rest.is_empty() {
            let encoded = percent_encode(rest);
            return Some(vec![LauncherItem {
                id: "devtool:url:enc".into(),
                category: LauncherCategory::Devtool,
                title: encoded.clone(),
                subtitle: Some("URL Percent-Encoded · ↵ Copy".into()),
                icon: None,
                score: 975,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: encoded,
                },
            }]);
        }
    }

    if let Some(rest) = trimmed
        .strip_prefix("urld ")
        .or_else(|| trimmed.strip_prefix("URLD "))
    {
        let decoded = percent_decode(rest.trim()).unwrap_or_else(|e| format!("Decode error: {e}"));
        return Some(vec![LauncherItem {
            id: "devtool:url:dec".into(),
            category: LauncherCategory::Devtool,
            title: decoded.clone(),
            subtitle: Some("URL Decoded · ↵ Copy".into()),
            icon: None,
            score: 975,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: decoded,
            },
        }]);
    }

    // 5. SHA-256 hash
    if let Some(rest) = trimmed
        .strip_prefix("sha256 ")
        .or_else(|| trimmed.strip_prefix("SHA256 "))
    {
        if !rest.is_empty() {
            let hash = sha256_hex(rest);
            return Some(vec![LauncherItem {
                id: "devtool:sha256".into(),
                category: LauncherCategory::Devtool,
                title: hash.clone(),
                subtitle: Some(format!("SHA-256 of {} bytes · ↵ Copy", rest.len())),
                icon: None,
                score: 975,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: hash,
                },
            }]);
        }
    }

    // 6. Offline JWT Decoder (`jwt <token>` or bare `eyJ...` 3-part token)
    let jwt_candidate = trimmed
        .strip_prefix("jwt ")
        .or_else(|| trimmed.strip_prefix("JWT "))
        .map(str::trim)
        .or_else(|| {
            if trimmed.starts_with("eyJ") && trimmed.matches('.').count() == 2 && !trimmed.contains(' ') {
                Some(trimmed)
            } else {
                None
            }
        });

    if let Some(token) = jwt_candidate {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() == 3 {
            if let (Some(header), Some(payload)) =
                (decode_jwt_part(parts[0]), decode_jwt_part(parts[1]))
            {
                let alg = header
                    .get("alg")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let sub = payload
                    .get("sub")
                    .and_then(Value::as_str)
                    .unwrap_or("—");
                let exp_note = payload
                    .get("exp")
                    .and_then(Value::as_i64)
                    .map(|exp| {
                        let expired = exp < Utc::now().timestamp();
                        format!(
                            "{} ({})",
                            if expired { "EXPIRED" } else { "exp" },
                            format_jwt_timestamp(exp)
                        )
                    })
                    .unwrap_or_else(|| "no exp".to_string());

                let pretty_payload =
                    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
                let pretty_header =
                    serde_json::to_string_pretty(&header).unwrap_or_else(|_| header.to_string());

                return Some(vec![
                    LauncherItem {
                        id: "devtool:jwt:payload".into(),
                        category: LauncherCategory::Devtool,
                        title: format!("JWT Payload · alg={alg} · sub={sub}"),
                        subtitle: Some(format!("{exp_note} · 100% offline · ↵ Copy JSON")),
                        icon: None,
                        score: 985,
                        requires_confirm: None,
                        action: LauncherAction {
                            action_type: LauncherActionType::Copy,
                            payload: pretty_payload,
                        },
                    },
                    LauncherItem {
                        id: "devtool:jwt:header".into(),
                        category: LauncherCategory::Devtool,
                        title: format!("JWT Header · {alg}"),
                        subtitle: Some("↵ Copy decoded header JSON".into()),
                        icon: None,
                        score: 975,
                        requires_confirm: None,
                        action: LauncherAction {
                            action_type: LauncherActionType::Copy,
                            payload: pretty_header,
                        },
                    },
                ]);
            }
        }
    }

    // 7. Lorem ipsum generator
    if lower == "lorem" || lower.starts_with("lorem ") {
        let count: usize = lower
            .strip_prefix("lorem ")
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(30)
            .clamp(5, 250);
        let text = generate_lorem(count);
        let preview: String = text.chars().take(72).collect();
        return Some(vec![LauncherItem {
            id: format!("devtool:lorem:{count}"),
            category: LauncherCategory::Devtool,
            title: format!("Lorem Ipsum ({count} words)"),
            subtitle: Some(format!("{preview}… · ↵ Copy")),
            icon: None,
            score: 965,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: text,
            },
        }]);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_uuid_password_and_hashes() {
        let uuids = try_devtool("uuid").expect("uuid");
        assert_eq!(uuids.len(), 3);
        assert_eq!(uuids[0].action.payload.len(), 36);

        let pass = try_devtool("pass 24").expect("pass");
        assert_eq!(pass[0].action.action_type, LauncherActionType::CopySensitive);
        assert_eq!(pass[0].action.payload.len(), 24);

        let sha = try_devtool("sha256 hello").expect("sha256");
        assert_eq!(
            sha[0].action.payload,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn encodes_decodes_b64_url_and_jwt() {
        let b64 = try_devtool("b64 hello world").expect("b64");
        assert_eq!(b64[0].action.payload, "aGVsbG8gd29ybGQ=");

        let b64d = try_devtool("b64d aGVsbG8gd29ybGQ=").expect("b64d");
        assert_eq!(b64d[0].action.payload, "hello world");

        let url = try_devtool("url hello world&a=1").expect("url");
        assert_eq!(url[0].action.payload, "hello%20world%26a%3D1");

        let urld = try_devtool("urld hello%20world%26a%3D1").expect("urld");
        assert_eq!(urld[0].action.payload, "hello world&a=1");

        // Header: {"alg":"HS256","typ":"JWT"}, Payload: {"sub":"brison","exp":1893456000}
        let sample_jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJicmlzb24iLCJleHAiOjE4OTM0NTYwMDB9.sig";
        let jwt = try_devtool(sample_jwt).expect("jwt");
        assert!(jwt[0].title.contains("HS256"));
        assert!(jwt[0].title.contains("brison"));
    }
}
