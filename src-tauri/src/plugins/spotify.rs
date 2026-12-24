use crate::plugins::{Plugin, PluginExecutionResult, PluginFuture};
use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use std::process::Stdio;
use tokio::process::Command as TokioCommand;

pub struct SpotifyPlugin;

impl SpotifyPlugin {
    pub fn new() -> Self {
        Self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TrackInfo {
    player: String,
    status: String,
    title: String,
    artist: String,
    album: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpotifyCommand {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
    Stop,
    VolumeUp,
    VolumeDown,
}

impl SpotifyCommand {
    fn from_payload(payload: &str) -> Option<Self> {
        match payload {
            "spotify:play-pause" => Some(Self::PlayPause),
            "spotify:play" => Some(Self::Play),
            "spotify:pause" => Some(Self::Pause),
            "spotify:next" => Some(Self::Next),
            "spotify:previous" => Some(Self::Previous),
            "spotify:stop" => Some(Self::Stop),
            "spotify:vol-up" => Some(Self::VolumeUp),
            "spotify:vol-down" => Some(Self::VolumeDown),
            _ => None,
        }
    }

    fn from_intent(command: &str) -> Option<Self> {
        let lower = command.trim().to_ascii_lowercase();
        match lower.as_str() {
            "play" | "resume" => Some(Self::Play),
            "pause" => Some(Self::Pause),
            "toggle" | "play-pause" | "play/pause" | "playpause" => Some(Self::PlayPause),
            "next" | "skip" | "next track" => Some(Self::Next),
            "prev" | "previous" | "back" | "previous track" => Some(Self::Previous),
            "stop" => Some(Self::Stop),
            "volume up" | "louder" | "vol up" => Some(Self::VolumeUp),
            "volume down" | "quieter" | "vol down" => Some(Self::VolumeDown),
            _ => None,
        }
    }

    fn playerctl_args(self) -> &'static [&'static str] {
        match self {
            Self::PlayPause => &["play-pause"],
            Self::Play => &["play"],
            Self::Pause => &["pause"],
            Self::Next => &["next"],
            Self::Previous => &["previous"],
            Self::Stop => &["stop"],
            Self::VolumeUp => &["volume", "0.1+"],
            Self::VolumeDown => &["volume", "0.1-"],
        }
    }

    fn feedback(self) -> &'static str {
        match self {
            Self::PlayPause => "Spotify: Toggled playback",
            Self::Play => "Spotify: Playing",
            Self::Pause => "Spotify: Paused",
            Self::Next => "Spotify: Next track",
            Self::Previous => "Spotify: Previous track",
            Self::Stop => "Spotify: Stopped",
            Self::VolumeUp => "Spotify: Volume +10%",
            Self::VolumeDown => "Spotify: Volume -10%",
        }
    }
}

struct ControlSpec {
    payload: &'static str,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static [&'static str],
}

const SPOTIFY_CONTROLS: &[ControlSpec] = &[
    ControlSpec {
        payload: "spotify:play-pause",
        title: "Play / Pause",
        subtitle: "Toggle playback via MPRIS (playerctl)",
        keywords: &["play", "pause", "toggle", "resume", "music", "status"],
    },
    ControlSpec {
        payload: "spotify:next",
        title: "Next Track",
        subtitle: "Skip to the next track",
        keywords: &["next", "skip", "forward"],
    },
    ControlSpec {
        payload: "spotify:previous",
        title: "Previous Track",
        subtitle: "Return to the previous track",
        keywords: &["previous", "prev", "back", "rewind"],
    },
    ControlSpec {
        payload: "spotify:play",
        title: "Play",
        subtitle: "Start or resume playback",
        keywords: &["play", "resume", "start"],
    },
    ControlSpec {
        payload: "spotify:pause",
        title: "Pause",
        subtitle: "Pause playback",
        keywords: &["pause", "halt"],
    },
    ControlSpec {
        payload: "spotify:vol-up",
        title: "Player Volume Up (+10%)",
        subtitle: "Increase player volume via MPRIS",
        keywords: &["volume", "vol", "up", "louder"],
    },
    ControlSpec {
        payload: "spotify:vol-down",
        title: "Player Volume Down (-10%)",
        subtitle: "Decrease player volume via MPRIS",
        keywords: &["volume", "vol", "down", "quieter"],
    },
    ControlSpec {
        payload: "spotify:stop",
        title: "Stop",
        subtitle: "Stop media playback",
        keywords: &["stop"],
    },
];

/// Selects the active Spotify MPRIS player if present, falling back to the first active player.
async fn detect_target_player() -> Option<String> {
    let output = TokioCommand::new("playerctl")
        .arg("-l")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let players: Vec<String> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();

    pick_preferred_player(&players)
}

fn pick_preferred_player(players: &[String]) -> Option<String> {
    if let Some(sp) = players
        .iter()
        .find(|p| p.to_ascii_lowercase().starts_with("spotify"))
    {
        return Some(sp.clone());
    }
    players.first().cloned()
}

fn parse_metadata_output(player: &str, raw: &str) -> Option<TrackInfo> {
    let line = raw.lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    let mut parts = line.split('\t');
    let status = parts.next().unwrap_or("Unknown").trim().to_string();
    let title = parts.next().unwrap_or("").trim().to_string();
    let artist = parts.next().unwrap_or("").trim().to_string();
    let album = parts.next().unwrap_or("").trim().to_string();

    if title.is_empty() && artist.is_empty() {
        return None;
    }

    Some(TrackInfo {
        player: player.to_string(),
        status,
        title: if title.is_empty() {
            "Unknown Track".to_string()
        } else {
            title
        },
        artist,
        album,
    })
}

async fn fetch_track_info() -> Option<TrackInfo> {
    let player = detect_target_player().await?;
    let output = TokioCommand::new("playerctl")
        .arg("-p")
        .arg(&player)
        .arg("metadata")
        .arg("--format")
        .arg("{{status}}\t{{title}}\t{{artist}}\t{{album}}")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_metadata_output(&player, &stdout)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeSpotifySummary {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

pub async fn fetch_home_spotify() -> Option<HomeSpotifySummary> {
    let info = fetch_track_info().await?;
    Some(HomeSpotifySummary {
        title: info.title,
        artist: info.artist,
        playing: info.status.eq_ignore_ascii_case("playing"),
    })
}

fn launch_spotify_app() -> Result<String, String> {
    let attempts: &[(&str, &[&str])] = &[
        ("gtk-launch", &["spotify"]),
        ("spotify", &[]),
        ("flatpak", &["run", "com.spotify.Client"]),
    ];
    let mut last_err = String::new();
    for (bin, args) in attempts {
        match std::process::Command::new(bin)
            .args(*args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => return Ok("Launching Spotify…".to_string()),
            Err(err) => last_err = err.to_string(),
        }
    }
    Err(format!("Could not launch Spotify ({last_err})"))
}

async fn run_playerctl(cmd: SpotifyCommand) -> Result<PluginExecutionResult, String> {
    let Some(player) = detect_target_player().await else {
        return Err("No active Spotify or MPRIS media player found.".to_string());
    };

    let output = TokioCommand::new("playerctl")
        .arg("-p")
        .arg(&player)
        .args(cmd.playerctl_args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|err| format!("Failed to run playerctl: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        return Err(if detail.is_empty() {
            format!("playerctl exited with status {}", output.status)
        } else {
            format!("playerctl failed: {detail}")
        });
    }

    Ok(PluginExecutionResult::keep_open_and_refresh(cmd.feedback()))
}

fn control_items_for_filter(filter: &str) -> Vec<LauncherItem> {
    let needle = filter.trim().to_lowercase();
    let mut items = Vec::new();

    for (idx, spec) in SPOTIFY_CONTROLS.iter().enumerate() {
        let score = if needle.is_empty() {
            920 - idx as i32 * 5
        } else if spec.keywords.contains(&needle.as_str()) {
            960
        } else if spec.title.to_lowercase().starts_with(&needle) {
            940
        } else if spec.keywords.iter().any(|k| k.starts_with(&needle))
            || spec.title.to_lowercase().contains(&needle)
        {
            880
        } else {
            continue;
        };

        items.push(LauncherItem {
            id: spec.payload.to_string(),
            category: LauncherCategory::Spotify,
            title: spec.title.to_string(),
            subtitle: Some(spec.subtitle.to_string()),
            icon: None,
            score,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Plugin,
                payload: spec.payload.to_string(),
            },
        });
    }

    items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    items
}

impl Plugin for SpotifyPlugin {
    fn name(&self) -> &'static str {
        "spotify"
    }

    fn matches_query(&self, query: &str) -> bool {
        let start = query.trim_start();
        let trimmed = start.trim_end();
        trimmed == "sp" || start.starts_with("sp ")
    }

    fn supports_async_query(&self, _query: &str) -> bool {
        true
    }

    fn query_local(&self, query: &str) -> Vec<LauncherItem> {
        let filter = query.trim_start().strip_prefix("sp").unwrap_or("").trim();
        control_items_for_filter(filter)
    }

    fn query_async<'a>(&'a self, query: &'a str) -> PluginFuture<'a, Result<Vec<LauncherItem>, String>> {
        Box::pin(async move {
            let filter = query.trim_start().strip_prefix("sp").unwrap_or("").trim();
            let mut items = control_items_for_filter(filter);

            if filter.is_empty() || filter.eq_ignore_ascii_case("status") || filter.eq_ignore_ascii_case("now") {
                if let Some(track) = fetch_track_info().await {
                    let mut details = Vec::new();
                    if !track.artist.is_empty() {
                        details.push(track.artist.clone());
                    }
                    if !track.album.is_empty() {
                        details.push(track.album.clone());
                    }
                    let meta = if details.is_empty() {
                        track.player.clone()
                    } else {
                        details.join(" — ")
                    };
                    let status_prefix = if track.status.eq_ignore_ascii_case("playing") {
                        "Playing"
                    } else {
                        track.status.as_str()
                    };

                    items.insert(
                        0,
                        LauncherItem {
                            id: "spotify:now-playing".to_string(),
                            category: LauncherCategory::Spotify,
                            title: format!("{status_prefix}: {}", track.title),
                            subtitle: Some(format!("{meta} · Enter to play/pause")),
                            icon: None,
                            score: 990,
                            requires_confirm: None,
                            action: LauncherAction {
                                action_type: LauncherActionType::Plugin,
                                payload: "spotify:play-pause".to_string(),
                            },
                        },
                    );
                } else {
                    items.insert(
                        0,
                        LauncherItem {
                            id: "spotify:inactive".to_string(),
                            category: LauncherCategory::Spotify,
                            title: "Spotify / MPRIS is not running — Launch Spotify".to_string(),
                            subtitle: Some("Press Enter to launch Spotify or start playing media".to_string()),
                            icon: None,
                            score: 990,
                            requires_confirm: None,
                            action: LauncherAction {
                                action_type: LauncherActionType::Plugin,
                                payload: "spotify:launch".to_string(),
                            },
                        },
                    );
                }
            }

            Ok(items)
        })
    }

    fn execute<'a>(&'a self, payload: &'a str) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            if payload == "spotify:launch" {
                let msg = tokio::task::spawn_blocking(launch_spotify_app)
                    .await
                    .map_err(|err| format!("Failed to join Spotify launch task: {err}"))??;
                return Ok(PluginExecutionResult::done(msg));
            }
            if payload == "spotify:noop" {
                return Ok(PluginExecutionResult::keep_open_and_refresh(
                    "Start Spotify or play media to control playback",
                ));
            }
            let cmd = SpotifyCommand::from_payload(payload)
                .ok_or_else(|| format!("Unknown Spotify action: {payload}"))?;
            run_playerctl(cmd).await
        })
    }

    fn execute_intent<'a>(
        &'a self,
        command: &'a str,
    ) -> PluginFuture<'a, Result<PluginExecutionResult, String>> {
        Box::pin(async move {
            let trimmed = command.trim();
            if trimmed.eq_ignore_ascii_case("status") || trimmed.eq_ignore_ascii_case("now playing") {
                return match fetch_track_info().await {
                    Some(track) => Ok(PluginExecutionResult::done(format!(
                        "{}: {} — {}",
                        track.status, track.title, track.artist
                    ))),
                    None => Ok(PluginExecutionResult::done("No active Spotify / MPRIS player.")),
                };
            }

            let cmd = SpotifyCommand::from_intent(trimmed)
                .ok_or_else(|| format!("Unsupported Spotify command: {trimmed}"))?;
            let res = run_playerctl(cmd).await?;
            Ok(PluginExecutionResult::done(res.message))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_spotify_over_other_mpris_players() {
        let players = vec![
            "firefox.instance123".to_string(),
            "spotify".to_string(),
            "vlc".to_string(),
        ];
        assert_eq!(pick_preferred_player(&players), Some("spotify".to_string()));

        let fallback = vec!["firefox.instance123".to_string()];
        assert_eq!(
            pick_preferred_player(&fallback),
            Some("firefox.instance123".to_string())
        );
    }

    #[test]
    fn parses_playerctl_tab_metadata() {
        let info = parse_metadata_output("spotify", "Playing\tInstant Crush\tDaft Punk\tRandom Access Memories\n")
            .expect("should parse");
        assert_eq!(info.status, "Playing");
        assert_eq!(info.title, "Instant Crush");
        assert_eq!(info.artist, "Daft Punk");
        assert_eq!(info.album, "Random Access Memories");
    }

    #[test]
    fn parses_spotify_intents_and_rejects_unknown() {
        assert_eq!(SpotifyCommand::from_intent("pause"), Some(SpotifyCommand::Pause));
        assert_eq!(SpotifyCommand::from_intent("skip"), Some(SpotifyCommand::Next));
        assert_eq!(SpotifyCommand::from_intent("previous"), Some(SpotifyCommand::Previous));
        assert_eq!(SpotifyCommand::from_intent("rm -rf /"), None);
    }
}
