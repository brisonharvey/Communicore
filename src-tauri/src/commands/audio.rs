use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use std::process::Stdio;
use tokio::process::Command as TokioCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioKind {
    Sink,
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNode {
    pub id: u32,
    pub name: String,
    pub volume: Option<String>,
    pub is_default: bool,
    pub kind: AudioKind,
}

/// Parses `wpctl status` output into PipeWire audio sinks and sources (ignoring Video/Streams).
pub fn parse_wpctl_status(stdout: &str) -> Vec<AudioNode> {
    let mut in_audio = false;
    let mut current_kind: Option<AudioKind> = None;
    let mut nodes = Vec::new();

    for raw_line in stdout.lines() {
        let trimmed = raw_line.trim();
        if trimmed == "Audio" {
            in_audio = true;
            current_kind = None;
            continue;
        }
        if matches!(trimmed, "Video" | "Settings" | "PipeWire")
            || (!raw_line.starts_with(' ') && !raw_line.starts_with('│') && !raw_line.starts_with('├') && !raw_line.starts_with('└') && !trimmed.is_empty())
        {
            if trimmed != "Audio" {
                in_audio = false;
                current_kind = None;
            }
            continue;
        }

        if !in_audio {
            continue;
        }

        let cleaned = trimmed
            .trim_start_matches(['│', '├', '└', '─', ' '])
            .trim();

        if cleaned.starts_with("Sinks:") {
            current_kind = Some(AudioKind::Sink);
            continue;
        }
        if cleaned.starts_with("Sources:") {
            current_kind = Some(AudioKind::Source);
            continue;
        }
        if cleaned.starts_with("Devices:")
            || cleaned.starts_with("Sink endpoints:")
            || cleaned.starts_with("Source endpoints:")
            || cleaned.starts_with("Streams:")
            || cleaned.starts_with("Filters:")
        {
            current_kind = None;
            continue;
        }

        let Some(kind) = current_kind else {
            continue;
        };
        if cleaned.is_empty() {
            continue;
        }

        let (is_default, after_star) = if let Some(rest) = cleaned.strip_prefix('*') {
            (true, rest.trim())
        } else {
            (false, cleaned)
        };

        let Some((id_part, rest)) = after_star.split_once('.') else {
            continue;
        };
        let Ok(id) = id_part.trim().parse::<u32>() else {
            continue;
        };

        let rest = rest.trim();
        let (name, volume) = if let Some(bracket_idx) = rest.rfind("[vol:") {
            let name = rest[..bracket_idx].trim().to_string();
            let vol_raw = rest[bracket_idx + 5..]
                .trim_end_matches(']')
                .trim()
                .to_string();
            let vol_display = parse_vol_display(&vol_raw);
            (name, Some(vol_display))
        } else {
            (rest.to_string(), None)
        };

        if !name.is_empty() {
            nodes.push(AudioNode {
                id,
                name,
                volume,
                is_default,
                kind,
            });
        }
    }

    nodes
}

fn parse_vol_display(raw: &str) -> String {
    let muted = raw.to_ascii_uppercase().contains("MUTED");
    let first = raw.split_whitespace().next().unwrap_or(raw);
    if let Ok(v) = first.parse::<f64>() {
        let pct = (v * 100.0).round() as i32;
        if muted {
            format!("{pct}% (Muted)")
        } else {
            format!("{pct}%")
        }
    } else {
        raw.to_string()
    }
}

async fn fetch_wpctl_nodes(kind: AudioKind) -> Result<Vec<AudioNode>, String> {
    let out = TokioCommand::new("wpctl")
        .arg("status")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .map_err(|err| format!("Failed to run wpctl: {err}"))?;

    if !out.status.success() {
        return Err("wpctl status returned an error.".to_string());
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut nodes: Vec<AudioNode> = parse_wpctl_status(&stdout)
        .into_iter()
        .filter(|n| n.kind == kind)
        .collect();
    nodes.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.cmp(&b.name)));
    Ok(nodes)
}

async fn set_default_node(id: u32) -> Result<String, String> {
    let id_str = id.to_string();
    let status = TokioCommand::new("wpctl")
        .arg("set-default")
        .arg(&id_str)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map_err(|err| format!("Failed to run wpctl set-default: {err}"))?;

    if !status.success() {
        return Err(format!("wpctl set-default {id} failed."));
    }
    Ok(format!("Switched default audio device (node {id})"))
}

pub struct AudioPlugin;

impl AudioPlugin {
    pub fn new() -> Self {
        Self
    }
}

fn parse_audio_query(query: &str) -> Option<(AudioKind, &str)> {
    let start = query.trim_start();
    let lower = start.to_ascii_lowercase();
    if lower == "audio" {
        return Some((AudioKind::Sink, ""));
    }
    if lower.starts_with("audio ") {
        return Some((AudioKind::Sink, start[6..].trim()));
    }
    if lower == "mic" {
        return Some((AudioKind::Source, ""));
    }
    if lower.starts_with("mic ") {
        return Some((AudioKind::Source, start[4..].trim()));
    }
    None
}

impl Plugin for AudioPlugin {
    fn name(&self) -> &'static str {
        "audio"
    }

    fn matches_query(&self, query: &str) -> bool {
        parse_audio_query(query).is_some()
    }

    fn supports_async_query(&self, _query: &str) -> bool {
        true
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let Some((kind, _)) = parse_audio_query(query) else {
            return Vec::new();
        };
        let label = match kind {
            AudioKind::Sink => "Loading PipeWire audio outputs…",
            AudioKind::Source => "Loading PipeWire microphones…",
        };
        vec![LauncherItem {
            id: "audio:loading".to_string(),
            category: LauncherCategory::Audio,
            title: label.to_string(),
            subtitle: Some("Querying wpctl status".to_string()),
            icon: None,
            score: 900,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: "audio:noop".to_string(),
            },
        }]
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        Box::pin(async move {
            let Some((kind, filter)) = parse_audio_query(query) else {
                return Ok(Vec::new());
            };
            let nodes = fetch_wpctl_nodes(kind).await?;
            let needle = filter.to_ascii_lowercase();
            let kind_label = match kind {
                AudioKind::Sink => "Output",
                AudioKind::Source => "Mic",
            };

            let items: Vec<LauncherItem> = nodes
                .into_iter()
                .filter(|n| needle.is_empty() || n.name.to_ascii_lowercase().contains(&needle))
                .enumerate()
                .map(|(idx, node)| {
                    let active_tag = if node.is_default { "★ Active · " } else { "" };
                    let vol_tag = node
                        .volume
                        .as_deref()
                        .map(|v| format!("Vol {v} · "))
                        .unwrap_or_default();
                    let action_hint = if node.is_default {
                        "Currently active"
                    } else {
                        "↵ Set as default"
                    };
                    LauncherItem {
                        id: format!("audio:node:{}", node.id),
                        category: LauncherCategory::Audio,
                        title: if node.is_default {
                            format!("★ {}", node.name)
                        } else {
                            node.name.clone()
                        },
                        subtitle: Some(format!(
                            "{active_tag}{kind_label} #{id} · {vol_tag}{action_hint}",
                            id = node.id
                        )),
                        icon: None,
                        score: 960 - idx as i32,
                        requires_confirm: None,
                        action: LauncherAction {
                            action_type: LauncherActionType::Plugin,
                            payload: format!("audio:set:{}|{}", node.id, node.name),
                        },
                    }
                })
                .collect();

            if items.is_empty() {
                return Ok(vec![LauncherItem {
                    id: "audio:empty".to_string(),
                    category: LauncherCategory::Audio,
                    title: format!("No matching PipeWire {kind_label}s found"),
                    subtitle: Some("Check connected audio devices".to_string()),
                    icon: None,
                    score: 900,
                    requires_confirm: None,
                    action: LauncherAction {
                        action_type: LauncherActionType::Plugin,
                        payload: "audio:noop".to_string(),
                    },
                }]);
            }

            Ok(items)
        })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if payload == "audio:noop" {
                return Ok(PluginExecutionResult::keep_open_and_refresh("Audio devices refreshed"));
            }
            if let Some(rest) = payload.strip_prefix("audio:set:") {
                let (id_str, name) = rest.split_once('|').unwrap_or((rest, ""));
                let id: u32 = id_str
                    .trim()
                    .parse()
                    .map_err(|_| format!("Invalid PipeWire node ID: {id_str}"))?;
                let _ = set_default_node(id).await?;
                let msg = if name.is_empty() {
                    format!("Switched default audio device (#{id})")
                } else {
                    format!("Audio switched to {name}")
                };
                return Ok(PluginExecutionResult::done(msg));
            }
            Err(format!("Unknown audio action: {payload}"))
        })
    }

    fn execute_intent<'a>(
        &'a self,
        _command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            Err("Use `audio` or `mic` in Communicore to pick a PipeWire device.".to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pipewire_wpctl_status_output() {
        let sample = r#"
Audio
 ├─ Devices:
 │      46. Renoir Radeon High Definition Audio Controller [alsa]
 │
 ├─ Sinks:
 │  *   56. Family 17h/19h HD Audio Controller Analog Stereo [vol: 0.40]
 │      62. Sony WH-1000XM5 [vol: 0.85 MUTED]
 │
 ├─ Sink endpoints:
 │
 ├─ Sources:
 │  *   57. Built-in Microphone [vol: 1.00]
 │
 └─ Streams:

Video
 ├─ Sinks:
 │      99. Ignore Video Sink
"#;
        let nodes = parse_wpctl_status(sample);
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].id, 56);
        assert!(nodes[0].is_default);
        assert_eq!(nodes[0].kind, AudioKind::Sink);
        assert_eq!(nodes[0].volume.as_deref(), Some("40%"));

        assert_eq!(nodes[1].id, 62);
        assert!(!nodes[1].is_default);
        assert_eq!(nodes[1].volume.as_deref(), Some("85% (Muted)"));

        assert_eq!(nodes[2].id, 57);
        assert_eq!(nodes[2].kind, AudioKind::Source);
    }
}
