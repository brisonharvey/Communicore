use crate::commands::notes::resolve_notes_path;
use crate::config::{AppConfig, ContactsSource};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

const CACHE_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, Clone)]
pub struct ContactEntry {
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub source: String,
}

type CachedContactList = Option<(Instant, Vec<ContactEntry>)>;

#[derive(Clone, Default)]
pub struct ContactsCache {
    cached: Arc<RwLock<CachedContactList>>,
    refreshing: Arc<AtomicBool>,
}

impl ContactsCache {
    pub fn invalidate(&self) {
        if let Ok(mut guard) = self.cached.write() {
            *guard = None;
        }
    }

    pub fn search(&self, config: &AppConfig, query: &str) -> Vec<LauncherItem> {
        let (entries, is_cold_miss) = self.load_non_blocking(config);
        let needle = query.trim().to_ascii_lowercase();

        if is_cold_miss && entries.is_empty() {
            return vec![LauncherItem {
                id: "contacts:loading".to_string(),
                category: LauncherCategory::Contact,
                title: "Scanning local contacts…".to_string(),
                subtitle: Some(
                    "Checking configured source (Evolution, Thunderbird, or .vcf)".to_string(),
                ),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "contacts:noop".to_string(),
                },
            }];
        }

        if entries.is_empty() {
            return vec![LauncherItem {
                id: "contacts:empty".to_string(),
                category: LauncherCategory::Contact,
                title: "No local contacts found".to_string(),
                subtitle: Some(
                    "Configure Evolution, Thunderbird, or a .vcf file/folder in Settings → Utilities"
                        .to_string(),
                ),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::OpenSettings,
                    payload: "integrations".to_string(),
                },
            }];
        }

        let mut scored: Vec<(i32, &ContactEntry)> = entries
            .iter()
            .filter_map(|c| {
                if needle.is_empty() {
                    return Some((850, c));
                }
                let name_l = c.name.to_ascii_lowercase();
                let email_l = c.email.as_deref().unwrap_or("").to_ascii_lowercase();
                let phone_l = c.phone.as_deref().unwrap_or("").to_ascii_lowercase();
                if name_l == needle {
                    Some((980, c))
                } else if name_l.starts_with(&needle) {
                    Some((930, c))
                } else if name_l.contains(&needle) {
                    Some((880, c))
                } else if email_l.contains(&needle) {
                    Some((840, c))
                } else if phone_l.contains(&needle) {
                    Some((820, c))
                } else {
                    None
                }
            })
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        scored.truncate(16);

        if scored.is_empty() {
            return vec![LauncherItem {
                id: "contacts:nomatch".to_string(),
                category: LauncherCategory::Contact,
                title: format!("No contacts matching \"{}\"", query.trim()),
                subtitle: Some("Search by name, email, or phone number".to_string()),
                icon: None,
                score: 880,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Execute,
                    payload: "contacts:noop".to_string(),
                },
            }];
        }

        scored
            .into_iter()
            .enumerate()
            .map(|(idx, (score, c))| {
                let primary_copy = c
                    .email
                    .clone()
                    .or_else(|| c.phone.clone())
                    .unwrap_or_else(|| c.name.clone());
                let mut parts = Vec::new();
                if let Some(ref e) = c.email {
                    parts.push(e.clone());
                }
                if let Some(ref p) = c.phone {
                    parts.push(p.clone());
                }
                parts.push(c.source.clone());
                let hint = if c.email.is_some() {
                    "↵ Copy email"
                } else if c.phone.is_some() {
                    "↵ Copy phone"
                } else {
                    "↵ Copy name"
                };
                parts.push(hint.to_string());

                LauncherItem {
                    id: format!("contact:{}:{primary_copy}", c.name),
                    category: LauncherCategory::Contact,
                    title: c.name.clone(),
                    subtitle: Some(parts.join(" · ")),
                    icon: None,
                    score: score - idx as i32,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Copy,
                        payload: primary_copy,
                    },
                }
            })
            .collect()
    }

    fn load_non_blocking(&self, config: &AppConfig) -> (Vec<ContactEntry>, bool) {
        let (snapshot, stale) = match self.cached.read() {
            Ok(guard) => match guard.as_ref() {
                Some((at, list)) => (Some(list.clone()), at.elapsed() >= CACHE_TTL),
                None => (None, true),
            },
            Err(_) => (None, true),
        };

        if stale
            && self
                .refreshing
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            let cache = self.cached.clone();
            let flag = self.refreshing.clone();
            let source = config.contacts_source;
            let custom_path = config.contacts_custom_path.clone();
            std::thread::spawn(move || {
                let fresh = scan_contacts(source, &custom_path);
                if let Ok(mut guard) = cache.write() {
                    *guard = Some((Instant::now(), fresh));
                }
                flag.store(false, Ordering::SeqCst);
            });
        }

        match snapshot {
            Some(list) => (list, false),
            None => (Vec::new(), true),
        }
    }
}

fn scan_contacts(source: ContactsSource, custom_path: &str) -> Vec<ContactEntry> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    let mut push_unique = |list: Vec<ContactEntry>| {
        for c in list {
            let key = format!(
                "{}|{}|{}",
                c.name.to_ascii_lowercase(),
                c.email.as_deref().unwrap_or("").to_ascii_lowercase(),
                c.phone.as_deref().unwrap_or("")
            );
            if seen.insert(key) {
                out.push(c);
            }
        }
    };

    if matches!(source, ContactsSource::Auto | ContactsSource::Evolution) {
        push_unique(read_evolution_contacts());
    }
    if matches!(source, ContactsSource::Auto | ContactsSource::Thunderbird) {
        push_unique(read_thunderbird_contacts());
    }
    if matches!(source, ContactsSource::Auto | ContactsSource::Custom)
        && !custom_path.trim().is_empty()
    {
        if let Ok(path) = resolve_notes_path(custom_path) {
            push_unique(read_vcf_path(&path, "vCard"));
        }
    }

    out
}

fn sqlite_snapshot_query(db_path: &Path, sql: &str) -> Option<String> {
    if !db_path.is_file() {
        return None;
    }
    let base_dir = env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let snap_dir = base_dir.join(format!(
        "communicore-ct-{}",
        uuid::Uuid::new_v4().simple()
    ));
    fs::create_dir(&snap_dir).ok()?;
    let _ = fs::set_permissions(&snap_dir, fs::Permissions::from_mode(0o700));

    let tmp_db = snap_dir.join("contacts.sqlite");
    if fs::copy(db_path, &tmp_db).is_err() {
        let _ = fs::remove_dir_all(&snap_dir);
        return None;
    }
    let _ = fs::set_permissions(&tmp_db, fs::Permissions::from_mode(0o600));
    if let Some(name) = db_path.file_name().and_then(|n| n.to_str()) {
        for suffix in ["-wal", "-shm"] {
            let sidecar = db_path.with_file_name(format!("{name}{suffix}"));
            if sidecar.is_file() {
                let dst = snap_dir.join(format!("contacts.sqlite{suffix}"));
                if fs::copy(&sidecar, &dst).is_ok() {
                    let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o600));
                }
            }
        }
    }

    let output = Command::new("sqlite3")
        .arg("-readonly")
        .arg("-separator")
        .arg("\t")
        .arg(&tmp_db)
        .arg(sql)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();

    let _ = fs::remove_dir_all(&snap_dir);
    let out = output.ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn read_evolution_contacts() -> Vec<ContactEntry> {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let db = home.join(".local/share/evolution/addressbook/system/contacts.db");
    let Some(raw) = sqlite_snapshot_query(&db, "SELECT vcard FROM folder_id LIMIT 500;") else {
        return Vec::new();
    };
    parse_vcards(&raw, "Evolution")
}

fn read_thunderbird_contacts() -> Vec<ContactEntry> {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let roots = [
        home.join(".thunderbird"),
        home.join("snap/thunderbird/common/.thunderbird"),
        home.join(".var/app/org.mozilla.Thunderbird/.thunderbird"),
    ];

    let mut out = Vec::new();
    for root in roots {
        let Ok(profiles) = fs::read_dir(&root) else {
            continue;
        };
        for entry in profiles.flatten() {
            let profile_dir = entry.path();
            if !profile_dir.is_dir() {
                continue;
            }
            let Ok(files) = fs::read_dir(&profile_dir) else {
                continue;
            };
            for file in files.flatten() {
                let p = file.path();
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !fname.starts_with("abook") || !fname.ends_with(".sqlite") {
                    continue;
                }
                let sql = "SELECT card, name, value FROM properties WHERE name IN ('DisplayName','FirstName','LastName','PrimaryEmail','SecondEmail','CellularNumber','WorkPhone','HomePhone') LIMIT 2500;";
                let Some(raw) = sqlite_snapshot_query(&p, sql) else {
                    continue;
                };
                let mut cards: HashMap<String, HashMap<String, String>> = HashMap::new();
                for line in raw.lines() {
                    let mut parts = line.splitn(3, '\t');
                    let (Some(card), Some(k), Some(v)) = (parts.next(), parts.next(), parts.next()) else {
                        continue;
                    };
                    let val = v.trim();
                    if !val.is_empty() {
                        cards
                            .entry(card.to_string())
                            .or_default()
                            .insert(k.to_string(), val.to_string());
                    }
                }
                for props in cards.into_values() {
                    let display = props.get("DisplayName").cloned().unwrap_or_else(|| {
                        let first = props.get("FirstName").map(String::as_str).unwrap_or("");
                        let last = props.get("LastName").map(String::as_str).unwrap_or("");
                        format!("{first} {last}").trim().to_string()
                    });
                    let email = props
                        .get("PrimaryEmail")
                        .or_else(|| props.get("SecondEmail"))
                        .cloned();
                    let phone = props
                        .get("CellularNumber")
                        .or_else(|| props.get("WorkPhone"))
                        .or_else(|| props.get("HomePhone"))
                        .cloned();
                    let name = if display.is_empty() {
                        email.clone().or_else(|| phone.clone()).unwrap_or_default()
                    } else {
                        display
                    };
                    if !name.is_empty() && (email.is_some() || phone.is_some()) {
                        out.push(ContactEntry {
                            name,
                            email,
                            phone,
                            source: "Thunderbird".to_string(),
                        });
                    }
                }
            }
        }
    }
    out
}

fn read_vcf_path(path: &Path, source: &str) -> Vec<ContactEntry> {
    if path.is_file() {
        return fs::read_to_string(path)
            .map(|raw| parse_vcards(&raw, source))
            .unwrap_or_default();
    }
    if path.is_dir() {
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(path) {
            for entry in rd.flatten().take(250) {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()).map(|s| s.eq_ignore_ascii_case("vcf")) == Some(true) {
                    if let Ok(raw) = fs::read_to_string(&p) {
                        out.extend(parse_vcards(&raw, source));
                    }
                }
            }
        }
        return out;
    }
    Vec::new()
}

pub fn parse_vcards(raw: &str, source: &str) -> Vec<ContactEntry> {
    let mut unfolded: Vec<String> = Vec::new();
    for line in raw.replace("\r\n", "\n").lines() {
        if let Some(cont) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = unfolded.last_mut() {
                last.push_str(cont);
                continue;
            }
        }
        unfolded.push(line.to_string());
    }

    let mut out = Vec::new();
    let mut in_card = false;
    let mut name: Option<String> = None;
    let mut email: Option<String> = None;
    let mut phone: Option<String> = None;

    for line in unfolded {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VCARD") {
            in_card = true;
            name = None;
            email = None;
            phone = None;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VCARD") {
            if in_card {
                let final_name = name
                    .take()
                    .or_else(|| email.clone())
                    .or_else(|| phone.clone());
                if let Some(n) = final_name {
                    if !n.is_empty() && (email.is_some() || phone.is_some()) {
                        out.push(ContactEntry {
                            name: n,
                            email: email.take(),
                            phone: phone.take(),
                            source: source.to_string(),
                        });
                    }
                }
            }
            in_card = false;
            continue;
        }
        if !in_card {
            continue;
        }
        let Some((lhs, rhs)) = trimmed.split_once(':') else {
            continue;
        };
        let prop = lhs.split(';').next().unwrap_or("").to_ascii_uppercase();
        let val = rhs.trim();
        if val.is_empty() {
            continue;
        }
        match prop.as_str() {
            "FN" if name.is_none() => name = Some(val.to_string()),
            "EMAIL" if email.is_none() => email = Some(val.to_string()),
            "TEL" if phone.is_none() => phone = Some(val.to_string()),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_vcards_with_email_and_phone() {
        let sample = "\
BEGIN:VCARD\r
VERSION:3.0\r
FN:Alex Rivera\r
EMAIL;TYPE=INTERNET:alex@example.com\r
TEL;TYPE=CELL:+1-555-0101\r
END:VCARD\r
BEGIN:VCARD\r
VERSION:3.0\r
FN:Jordan Lee\r
TEL:+1-555-0199\r
END:VCARD\r
";
        let list = parse_vcards(sample, "vCard");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Alex Rivera");
        assert_eq!(list[0].email.as_deref(), Some("alex@example.com"));
        assert_eq!(list[0].phone.as_deref(), Some("+1-555-0101"));
        assert_eq!(list[1].name, "Jordan Lee");
        assert!(list[1].email.is_none());
        assert_eq!(list[1].phone.as_deref(), Some("+1-555-0199"));
    }
}
