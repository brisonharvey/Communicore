use chrono::Local;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, RwLock};

const MAX_LOG_ENTRIES: usize = 50;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticEvent {
    pub timestamp: String,
    pub source: String,
    pub level: String,
    pub message: String,
}

#[derive(Clone, Default)]
pub struct DiagnosticsLog {
    entries: Arc<RwLock<VecDeque<DiagnosticEvent>>>,
}

impl DiagnosticsLog {
    pub fn record(&self, source: &str, level: &str, message: impl AsRef<str>) {
        let entry = DiagnosticEvent {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            source: source.to_string(),
            level: level.to_string(),
            message: redact_sensitive(message.as_ref()),
        };
        if let Ok(mut guard) = self.entries.write() {
            guard.push_front(entry);
            while guard.len() > MAX_LOG_ENTRIES {
                guard.pop_back();
            }
        }
    }

    pub fn snapshot(&self) -> Vec<DiagnosticEvent> {
        self.entries
            .read()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.entries.write() {
            guard.clear();
        }
    }
}

/// Redacts accidental API key / Bearer token patterns before storing a diagnostic line.
pub fn redact_sensitive(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for token in input.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        let lower = token.to_ascii_lowercase();
        let looks_secret = token.starts_with("AIza")
            || token.starts_with("sk-")
            || lower.contains("api_key=")
            || lower.contains("apikey=")
            || lower.contains("token=")
            || lower.contains("bearer");
        if looks_secret && token.len() > 8 {
            out.push_str("[REDACTED]");
        } else {
            out.push_str(token);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_ring_buffer_and_redacts_secrets() {
        let log = DiagnosticsLog::default();
        for i in 0..65 {
            log.record("ipc", "info", format!("toggle #{i}"));
        }
        let snap = log.snapshot();
        assert_eq!(snap.len(), MAX_LOG_ENTRIES);
        assert!(snap[0].message.contains("toggle #64"));

        let fake_key = format!("{}{}", "AIza", "TestDummyKey1234567890");
        log.record("plugin", "error", format!("Failed with {fake_key}"));
        let latest = &log.snapshot()[0];
        assert!(!latest.message.contains("TestDummyKey"));
        assert!(latest.message.contains("[REDACTED]"));
    }
}
