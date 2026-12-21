use crate::config::percent_encode_query;
use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

const FREE_DICT_URL: &str = "https://api.dictionaryapi.dev/api/v2/entries/en/";

fn dict_http_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    match CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(14))
            .build()
            .map_err(|err| format!("HTTP client error: {err}"))
    }) {
        Ok(client) => Ok(client),
        Err(err) => Err(err.clone()),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryDefinition {
    pub definition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryMeaning {
    pub part_of_speech: String,
    pub definitions: Vec<DictionaryDefinition>,
    pub synonyms: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryDetail {
    pub word: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phonetic: Option<String>,
    pub meanings: Vec<DictionaryMeaning>,
    pub synonyms: Vec<String>,
}

pub async fn lookup_word(raw_word: &str) -> Result<DictionaryDetail, String> {
    let word = raw_word.trim();
    if word.is_empty() || word.len() > 64 {
        return Err("Enter a single English word to define.".to_string());
    }

    let client = dict_http_client()?;

    let encoded = percent_encode_query(word);
    let resp = client
        .get(format!("{FREE_DICT_URL}{encoded}"))
        .send()
        .await
        .map_err(|err| format!("Failed contacting Free Dictionary API: {err}"))?;

    if resp.status().as_u16() == 404 {
        return Err(format!("No dictionary entry found for \"{word}\"."));
    }
    if !resp.status().is_success() {
        return Err(format!("Dictionary API HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|err| format!("Invalid Dictionary API JSON: {err}"))?;

    parse_dictionary_response(word, &body)
}

fn parse_dictionary_response(fallback_word: &str, body: &Value) -> Result<DictionaryDetail, String> {
    let first = body
        .as_array()
        .and_then(|arr| arr.first())
        .ok_or_else(|| format!("No definitions found for \"{fallback_word}\"."))?;

    let word = first
        .get("word")
        .and_then(Value::as_str)
        .unwrap_or(fallback_word)
        .to_string();

    let phonetic = first
        .get("phonetic")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .or_else(|| {
            first
                .get("phonetics")
                .and_then(Value::as_array)
                .and_then(|arr| {
                    arr.iter()
                        .filter_map(|p| p.get("text").and_then(Value::as_str))
                        .find(|s| !s.trim().is_empty())
                        .map(String::from)
                })
        });

    let mut all_synonyms = Vec::new();
    let mut seen_syn = HashSet::new();
    let mut meanings = Vec::new();

    if let Some(m_arr) = first.get("meanings").and_then(Value::as_array) {
        for m in m_arr.iter().take(4) {
            let pos = m
                .get("partOfSpeech")
                .and_then(Value::as_str)
                .unwrap_or("term")
                .to_string();

            let mut m_syns = Vec::new();
            if let Some(syns) = m.get("synonyms").and_then(Value::as_array) {
                for s in syns.iter().filter_map(Value::as_str) {
                    let clean = s.trim().to_string();
                    if !clean.is_empty() && seen_syn.insert(clean.to_ascii_lowercase()) {
                        all_synonyms.push(clean.clone());
                        m_syns.push(clean);
                    }
                }
            }

            let mut defs = Vec::new();
            if let Some(d_arr) = m.get("definitions").and_then(Value::as_array) {
                for d in d_arr.iter().take(3) {
                    if let Some(def_text) = d.get("definition").and_then(Value::as_str) {
                        let example = d
                            .get("example")
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                        defs.push(DictionaryDefinition {
                            definition: def_text.trim().to_string(),
                            example,
                        });
                    }
                    if let Some(syns) = d.get("synonyms").and_then(Value::as_array) {
                        for s in syns.iter().filter_map(Value::as_str) {
                            let clean = s.trim().to_string();
                            if !clean.is_empty() && seen_syn.insert(clean.to_ascii_lowercase()) {
                                all_synonyms.push(clean.clone());
                                m_syns.push(clean);
                            }
                        }
                    }
                }
            }

            if !defs.is_empty() {
                meanings.push(DictionaryMeaning {
                    part_of_speech: pos,
                    definitions: defs,
                    synonyms: m_syns,
                });
            }
        }
    }

    all_synonyms.truncate(12);

    Ok(DictionaryDetail {
        word,
        phonetic,
        meanings,
        synonyms: all_synonyms,
    })
}

pub struct DictionaryPlugin;

impl DictionaryPlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Plugin for DictionaryPlugin {
    fn name(&self) -> &'static str {
        "dictionary"
    }

    fn matches_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let lower = start.to_ascii_lowercase();
        lower == "def" || lower.starts_with("def ") || lower.starts_with("define ")
    }

    fn supports_async_query(&self, _query: &str) -> bool {
        false
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let start = query.trim_start();
        let lower = start.to_ascii_lowercase();
        let word = if lower.starts_with("define ") {
            start[7..].trim()
        } else if lower.starts_with("def ") {
            start[4..].trim()
        } else {
            ""
        };

        if word.is_empty() {
            return vec![LauncherItem {
                id: "dictionary:hint".to_string(),
                category: LauncherCategory::Dictionary,
                title: "Dictionary & Synonyms".to_string(),
                subtitle: Some("Type `def <word>` (e.g. `def ephemeral`) · Zero API key".to_string()),
                icon: None,
                score: 940,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Plugin,
                    payload: "dictionary:noop".to_string(),
                },
            }];
        }

        vec![LauncherItem {
            id: format!("dictionary:lookup:{word}"),
            category: LauncherCategory::Dictionary,
            title: format!("Define \"{word}\""),
            subtitle: Some("Definitions, phonetics & synonyms (Free Dictionary API) · ↵ Open".to_string()),
            icon: None,
            score: 975,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: format!("dictionary:lookup:{word}"),
            },
        }]
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        let items = self.query_local(query);
        Box::pin(async move { Ok(items) })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if payload == "dictionary:noop" {
                return Ok(PluginExecutionResult::keep_open_and_refresh(
                    "Type a word after `def `",
                ));
            }
            if let Some(word) = payload.strip_prefix("dictionary:lookup:") {
                let detail = lookup_word(word).await?;
                let first_def = detail
                    .meanings
                    .first()
                    .and_then(|m| m.definitions.first())
                    .map(|d| d.definition.as_str())
                    .unwrap_or("Definition loaded");
                return Ok(PluginExecutionResult::done(format!(
                    "{}: {first_def}",
                    detail.word
                )));
            }
            Err(format!("Unknown dictionary action: {payload}"))
        })
    }

    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            let detail = lookup_word(command).await?;
            let first_def = detail
                .meanings
                .first()
                .and_then(|m| m.definitions.first())
                .map(|d| d.definition.as_str())
                .unwrap_or("Definition loaded");
            Ok(PluginExecutionResult::done(format!(
                "{}: {first_def}",
                detail.word
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_free_dictionary_payload() {
        let sample = json!([{
            "word": "ephemeral",
            "phonetic": "/ɪˈfɛm.ə.ɹəl/",
            "meanings": [{
                "partOfSpeech": "adjective",
                "definitions": [{
                    "definition": "Lasting for a very short time.",
                    "example": "fashions are ephemeral"
                }],
                "synonyms": ["transitory", "fleeting", "brief"]
            }]
        }]);

        let detail = parse_dictionary_response("ephemeral", &sample).expect("parse dict");
        assert_eq!(detail.word, "ephemeral");
        assert_eq!(detail.phonetic.as_deref(), Some("/ɪˈfɛm.ə.ɹəl/"));
        assert_eq!(detail.meanings.len(), 1);
        assert_eq!(detail.synonyms, vec!["transitory", "fleeting", "brief"]);
    }
}
