#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod commands;
mod config;
mod diagnostics;
mod plugins;
mod router;
mod security;
mod types;

use ai::gemini::{self, GeminiState};
use commands::apps::AppCache;
use commands::bookmarks::BookmarkCache;
use commands::calendar::{CalendarCache, HomeCalendarSummary};
use commands::clipboard::{self, ClipboardStore};
use commands::color;
use commands::contacts::ContactsCache;
use commands::currency::CurrencyCache;
use commands::emoji::EmojiStore;
use commands::files::{self, FilePreviewData};
use commands::frecency::FrecencyStore;
use commands::notes;
use commands::system;
use commands::timers::{HomeTimerSummary, TimerManager};
use config::{AppConfig, ConfigState};
use diagnostics::{DiagnosticEvent, DiagnosticsLog};
use plugins::dictionary::{self, DictionaryDetail};
use plugins::disney::{self, DisneyCache, DisneyParkDetail};
use plugins::flights::{self, FlightDetail, FlightStore};
use plugins::spotify::{self, HomeSpotifySummary};
use plugins::weather::{self, HomeWeatherSummary, WeatherCache, WeatherDetail};
use plugins::PluginRegistry;
use router::RouterServices;
use security::secrets::{self, SecretKey};
use serde::Serialize;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener as StdUnixListener, UnixStream as StdUnixStream};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader as TokioBufReader};
use tokio::net::UnixListener;
use types::{
    ExecuteOutcome, LauncherActionType, LauncherCategory, LauncherItem, SearchResponse,
    SecretStatuses,
};

const SOCKET_FILE_NAME: &str = "communicore.sock";
const MAIN_WINDOW_LABEL: &str = "main";
const SHOWN_EVENT: &str = "communicore://shown";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CliAction {
    /// Default launch: toggle existing daemon if running, otherwise start visible.
    LaunchOrToggle,
    /// Start daemon silently in background (e.g., systemd autostart).
    StartHidden,
    /// Toggle existing daemon, or cold-start visible if none is running.
    Toggle,
    /// Show existing daemon, or cold-start visible if none is running.
    Show,
    /// Hide existing daemon (no-op if none running).
    Hide,
    /// Quit existing daemon (no-op if none running).
    Quit,
}

#[derive(Debug, Clone, Copy)]
enum IpcCommand {
    Toggle,
    Show,
    Hide,
    Ping,
    Quit,
}

impl IpcCommand {
    fn as_wire(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Show => "show",
            Self::Hide => "hide",
            Self::Ping => "ping",
            Self::Quit => "quit",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "toggle" => Some(Self::Toggle),
            "show" => Some(Self::Show),
            "hide" => Some(Self::Hide),
            "ping" => Some(Self::Ping),
            "quit" => Some(Self::Quit),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlatformInfo {
    session_type: String,
    desktop: String,
    socket_path: String,
}

struct SocketGuard {
    path: PathBuf,
}

impl Drop for SocketGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn parse_cli_action() -> Result<CliAction, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        return Ok(CliAction::LaunchOrToggle);
    }

    match args[0].as_str() {
        "--toggle" => Ok(CliAction::Toggle),
        "--show" => Ok(CliAction::Show),
        "--hide" => Ok(CliAction::Hide),
        "--hidden" | "--daemon" => Ok(CliAction::StartHidden),
        "--quit" => Ok(CliAction::Quit),
        "--help" | "-h" => {
            println!("Usage: communicore [--toggle | --show | --hide | --hidden | --quit]");
            process::exit(0);
        }
        other => Err(format!(
            "Unknown argument: {other}\nUsage: communicore [--toggle | --show | --hide | --hidden | --quit]"
        )),
    }
}

fn resolve_socket_path() -> Result<PathBuf, String> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR")
        .filter(|val| !val.is_empty())
        .ok_or_else(|| {
            "XDG_RUNTIME_DIR is not set; refusing to place IPC socket in an unsafe directory."
                .to_string()
        })?;

    Ok(PathBuf::from(runtime_dir).join(SOCKET_FILE_NAME))
}

/// Sends a single command to an already-running daemon over the Unix socket.
/// Returns `Ok(true)` if the daemon accepted and acknowledged the command,
/// `Ok(false)` if no live daemon is listening (missing or stale socket).
fn send_ipc_command(socket_path: &Path, command: IpcCommand) -> Result<bool, String> {
    let mut stream = match StdUnixStream::connect(socket_path) {
        Ok(stream) => stream,
        Err(err)
            if matches!(
                err.kind(),
                ErrorKind::NotFound | ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset
            ) =>
        {
            return Ok(false);
        }
        Err(err) => {
            return Err(format!(
                "Failed to connect to {}: {err}",
                socket_path.display()
            ));
        }
    };

    let timeout = Duration::from_millis(500);
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let payload = format!("{}\n", command.as_wire());
    if stream.write_all(payload.as_bytes()).is_err() || stream.flush().is_err() {
        return Ok(false);
    }

    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    match reader.read_line(&mut reply) {
        Ok(bytes) if bytes > 0 => Ok(reply.trim() == "ok"),
        _ => Ok(false),
    }
}

enum BindOutcome {
    Bound(StdUnixListener),
    AlreadyRunning,
}

fn bind_ipc_listener(socket_path: &Path) -> Result<BindOutcome, String> {
    match StdUnixListener::bind(socket_path) {
        Ok(listener) => finish_listener_setup(socket_path, listener).map(BindOutcome::Bound),
        Err(err) if err.kind() == ErrorKind::AddrInUse => {
            // Confirm whether a live daemon owns the socket or it is genuinely stale.
            if matches!(send_ipc_command(socket_path, IpcCommand::Ping), Ok(true)) {
                return Ok(BindOutcome::AlreadyRunning);
            }

            let _ = fs::remove_file(socket_path);
            match StdUnixListener::bind(socket_path) {
                Ok(listener) => {
                    finish_listener_setup(socket_path, listener).map(BindOutcome::Bound)
                }
                Err(retry_err) if retry_err.kind() == ErrorKind::AddrInUse => {
                    Ok(BindOutcome::AlreadyRunning)
                }
                Err(retry_err) => Err(format!(
                    "Failed to bind Unix socket {}: {retry_err}",
                    socket_path.display()
                )),
            }
        }
        Err(err) => Err(format!(
            "Failed to bind Unix socket {}: {err}",
            socket_path.display()
        )),
    }
}

fn finish_listener_setup(
    socket_path: &Path,
    listener: StdUnixListener,
) -> Result<StdUnixListener, String> {
    fs::set_permissions(socket_path, fs::Permissions::from_mode(0o600)).map_err(|err| {
        let _ = fs::remove_file(socket_path);
        format!(
            "Failed to set 0600 permissions on {}: {err}",
            socket_path.display()
        )
    })?;

    listener
        .set_nonblocking(true)
        .map_err(|err| format!("Failed to set socket listener non-blocking: {err}"))?;

    Ok(listener)
}

fn show_main_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(MAIN_WINDOW_LABEL) {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            let _ = window.emit(SHOWN_EVENT, ());
        }
    });
}

fn hide_main_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(MAIN_WINDOW_LABEL) {
            let _ = window.hide();
        }
    });
}

fn toggle_main_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(MAIN_WINDOW_LABEL) {
            let is_visible = window.is_visible().unwrap_or(false);
            if is_visible {
                let _ = window.hide();
            } else {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
                let _ = window.emit(SHOWN_EVENT, ());
            }
        }
    });
}

fn spawn_ipc_server(app: AppHandle, std_listener: StdUnixListener) {
    tauri::async_runtime::spawn(async move {
        let listener = match UnixListener::from_std(std_listener) {
            Ok(listener) => listener,
            Err(err) => {
                eprintln!("communicore: failed to adopt Unix socket listener: {err}");
                return;
            }
        };

        loop {
            match listener.accept().await {
                Ok((stream, _addr)) => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let (reader, mut writer) = stream.into_split();
                        let mut lines = TokioBufReader::new(reader);
                        let mut raw_cmd = String::new();

                        if let Ok(n) = lines.read_line(&mut raw_cmd).await {
                            if n == 0 {
                                return;
                            }
                            match IpcCommand::parse(&raw_cmd) {
                                Some(IpcCommand::Toggle) => {
                                    let _ = writer.write_all(b"ok\n").await;
                                    let _ = writer.flush().await;
                                    app_handle
                                        .state::<DiagnosticsLog>()
                                        .record("ipc", "info", "Socket toggle received");
                                    toggle_main_window(&app_handle);
                                }
                                Some(IpcCommand::Show) => {
                                    let _ = writer.write_all(b"ok\n").await;
                                    let _ = writer.flush().await;
                                    show_main_window(&app_handle);
                                }
                                Some(IpcCommand::Hide) => {
                                    let _ = writer.write_all(b"ok\n").await;
                                    let _ = writer.flush().await;
                                    hide_main_window(&app_handle);
                                }
                                Some(IpcCommand::Ping) => {
                                    let _ = writer.write_all(b"ok\n").await;
                                    let _ = writer.flush().await;
                                }
                                Some(IpcCommand::Quit) => {
                                    let _ = writer.write_all(b"ok\n").await;
                                    let _ = writer.flush().await;
                                    app_handle.exit(0);
                                }
                                None => {
                                    let _ = writer.write_all(b"err:unknown\n").await;
                                    let _ = writer.flush().await;
                                }
                            }
                        }
                    });
                }
                Err(err) => {
                    eprintln!("communicore: IPC accept error: {err}");
                }
            }
        }
    });
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    hide_main_window(&app);
}

#[tauri::command]
fn get_platform_info() -> PlatformInfo {
    let socket_path = resolve_socket_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "unavailable".to_string());

    PlatformInfo {
        session_type: env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_string()),
        desktop: env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "unknown".to_string()),
        socket_path,
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn search_local(
    query: String,
    app_cache: State<'_, AppCache>,
    plugins: State<'_, PluginRegistry>,
    currency: State<'_, CurrencyCache>,
    emoji: State<'_, EmojiStore>,
    clipboard_store: State<'_, ClipboardStore>,
    bookmarks: State<'_, BookmarkCache>,
    contacts: State<'_, ContactsCache>,
    timer_manager: State<'_, TimerManager>,
    frecency: State<'_, FrecencyStore>,
    config_state: State<'_, ConfigState>,
) -> SearchResponse {
    app_cache.maybe_refresh_async();
    let config = config_state.snapshot();
    let svc = RouterServices {
        app_cache: &app_cache,
        plugins: &plugins,
        currency: &currency,
        emoji: &emoji,
        clipboard: &clipboard_store,
        bookmarks: &bookmarks,
        contacts: &contacts,
        timers: &timer_manager,
        frecency: &frecency,
        config: &config,
    };
    router::route_local_query(&query, &svc)
}

#[tauri::command]
async fn search_files(
    query: String,
    config_state: State<'_, ConfigState>,
    diagnostics_log: State<'_, DiagnosticsLog>,
) -> Result<Vec<LauncherItem>, String> {
    let config = config_state.snapshot();
    let expanded = router::expand_query_with_config(&query, &config);
    let prefix = config.prefixes.content_search.trim();
    if !prefix.is_empty() {
        let start = expanded.trim_start();
        let lower = start.to_ascii_lowercase();
        let prefix_sp = format!("{} ", prefix.to_ascii_lowercase());
        if lower.starts_with(&prefix_sp) {
            let rest = &start[prefix.len() + 1..];
            let res = files::search_file_contents(rest).await;
            diagnostics_log.record(
                "files",
                if res.is_ok() { "info" } else { "error" },
                format!(
                    "Content search ({}) -> {}",
                    if files::detect_rg_binary().is_some() { "rg" } else { "grep" },
                    res.as_ref().map(|v| format!("{} hits", v.len())).unwrap_or_else(|e| e.clone())
                ),
            );
            return res;
        }
    }
    let res = files::search_files(&expanded).await;
    if let Err(ref err) = res {
        diagnostics_log.record("files", "error", format!("fd search failed: {err}"));
    }
    res
}

#[tauri::command]
async fn search_plugin(
    query: String,
    plugins: State<'_, PluginRegistry>,
    config_state: State<'_, ConfigState>,
) -> Result<Vec<LauncherItem>, String> {
    let config = config_state.snapshot();
    let expanded = router::expand_query_with_config(&query, &config);
    let Some(normalized) = router::route_plugin_query_with_enabled(
        &expanded,
        &config.prefixes,
        &config.enabled_plugins,
    ) else {
        return Ok(Vec::new());
    };
    plugins.query_async(&normalized).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn execute_item(
    item: LauncherItem,
    confirmed: Option<bool>,
    query: Option<String>,
    app_cache: State<'_, AppCache>,
    plugins: State<'_, PluginRegistry>,
    clipboard_store: State<'_, ClipboardStore>,
    timer_manager: State<'_, TimerManager>,
    frecency: State<'_, FrecencyStore>,
    config_state: State<'_, ConfigState>,
    diagnostics_log: State<'_, DiagnosticsLog>,
) -> Result<ExecuteOutcome, String> {
    let is_confirmed = confirmed.unwrap_or(false);
    let query_str = query.unwrap_or_default();

    if item.action.action_type == LauncherActionType::Plugin {
        let res = match plugins.execute(&item.action.payload).await {
            Ok(r) => r,
            Err(err) => {
                diagnostics_log.record("plugin", "error", format!("{}: {err}", item.action.payload));
                return Err(err);
            }
        };
        return Ok(ExecuteOutcome {
            message: Some(res.message),
            keep_open: res.keep_open,
            refresh_query: res.refresh_query,
            missing_secret: res.missing_secret,
        });
    }

    if item.action.action_type == LauncherActionType::CopySensitive {
        clipboard::copy_sensitive_with_autoclear(&clipboard_store, &item.action.payload).await?;
        return Ok(ExecuteOutcome {
            message: Some("Copied securely (auto-clears in 30s)".to_string()),
            keep_open: false,
            refresh_query: false,
            missing_secret: None,
        });
    }

    if item.action.action_type == LauncherActionType::Execute && item.category == LauncherCategory::Timer {
        if let Some(raw) = item.action.payload.strip_prefix("timer:start:") {
            let (secs_str, label) = raw.split_once('|').unwrap_or((raw, ""));
            let secs: u64 = secs_str
                .parse()
                .map_err(|_| "Invalid timer duration.".to_string())?;
            let msg = timer_manager.start(secs, label.to_string())?;
            return Ok(ExecuteOutcome {
                message: Some(msg),
                keep_open: false,
                refresh_query: true,
                missing_secret: None,
            });
        }
        if let Some(id_str) = item.action.payload.strip_prefix("timer:cancel:") {
            let id: u64 = id_str
                .parse()
                .map_err(|_| "Invalid timer ID.".to_string())?;
            let msg = timer_manager.cancel(id)?;
            return Ok(ExecuteOutcome {
                message: Some(msg),
                keep_open: true,
                refresh_query: true,
                missing_secret: None,
            });
        }
    }

    let cache = app_cache.inner().clone();
    let clip = clipboard_store.inner().clone();
    let frec = frecency.inner().clone();
    let config_snapshot = config_state.snapshot();
    let clip_prefs = config_snapshot.clipboard.clone();
    tokio::task::spawn_blocking(move || match item.action.action_type {
        LauncherActionType::Execute => {
            if matches!(
                item.action.payload.as_str(),
                "bookmarks:noop" | "files:noop" | "spell:noop" | "contacts:noop" | "system:noop"
            ) {
                return Ok(ExecuteOutcome {
                    message: None,
                    keep_open: true,
                    refresh_query: item.action.payload == "bookmarks:noop"
                        || item.action.payload == "contacts:noop",
                    missing_secret: None,
                });
            }
            if item.category == LauncherCategory::Devtool && item.action.payload == "devtool:noop" {
                return Ok(ExecuteOutcome {
                    message: Some("Nothing copied — input was invalid".to_string()),
                    keep_open: true,
                    refresh_query: false,
                    missing_secret: None,
                });
            }
            if item.category == LauncherCategory::Terminal {
                if let Some(cmd_text) = item.action.payload.strip_prefix("terminal:run:") {
                    let msg = files::run_in_terminal_command(cmd_text, config_snapshot.preferred_terminal)?;
                    return Ok(ExecuteOutcome {
                        message: Some(msg),
                        keep_open: false,
                        refresh_query: false,
                        missing_secret: None,
                    });
                }
            }
            if item.category == LauncherCategory::File {
                if let Some(path_str) = item.action.payload.strip_prefix("file:trash:") {
                    let msg = files::trash_path(path_str, is_confirmed)?;
                    return Ok(ExecuteOutcome {
                        message: Some(msg),
                        keep_open: true,
                        refresh_query: true,
                        missing_secret: None,
                    });
                }
            }
            if item.category == LauncherCategory::Note {
                if let Some(note_text) = item.action.payload.strip_prefix("notes:add:") {
                    let msg = notes::append_note(&config_snapshot, note_text)?;
                    return Ok(ExecuteOutcome {
                        message: Some(msg),
                        keep_open: false,
                        refresh_query: true,
                        missing_secret: None,
                    });
                }
            }
            if item.category == LauncherCategory::Clipboard && item.action.payload == "clipboard:clear" {
                if !is_confirmed {
                    return Err("Confirmation required before clearing clipboard history.".to_string());
                }
                clip.clear_all()?;
                return Ok(ExecuteOutcome {
                    message: Some("Clipboard history cleared".to_string()),
                    keep_open: false,
                    refresh_query: true,
                    missing_secret: None,
                });
            }
            if item.category == LauncherCategory::System && item.action.payload == "system:apps:reload" {
                cache.load_now();
                let count = cache.app_count();
                return Ok(ExecuteOutcome {
                    message: Some(format!("Reloaded {count} applications")),
                    keep_open: true,
                    refresh_query: true,
                    missing_secret: None,
                });
            }
            if item.category == LauncherCategory::System {
                let message = system::execute_system_payload(&item.action.payload, is_confirmed)?;
                frec.record_for_query(&query_str, &item);
                Ok(ExecuteOutcome {
                    message: Some(message),
                    keep_open: false,
                    refresh_query: false,
                    missing_secret: None,
                })
            } else {
                cache.launch_by_id(&item.action.payload)?;
                frec.record_for_query(&query_str, &item);
                Ok(ExecuteOutcome {
                    message: None,
                    keep_open: false,
                    refresh_query: false,
                    missing_secret: None,
                })
            }
        }
        LauncherActionType::OpenPath => {
            files::open_path(&item.action.payload)?;
            frec.record(&item);
            Ok(ExecuteOutcome {
                message: None,
                keep_open: false,
                refresh_query: false,
                missing_secret: None,
            })
        }
        LauncherActionType::RevealPath => {
            files::reveal_path(&item.action.payload)?;
            Ok(ExecuteOutcome {
                message: None,
                keep_open: false,
                refresh_query: false,
                missing_secret: None,
            })
        }
        LauncherActionType::OpenInTerminal => {
            let msg = files::open_in_terminal(&item.action.payload, config_snapshot.preferred_terminal)?;
            Ok(ExecuteOutcome {
                message: Some(msg),
                keep_open: false,
                refresh_query: false,
                missing_secret: None,
            })
        }
        LauncherActionType::OpenUrl => {
            files::open_url(&item.action.payload)?;
            frec.record(&item);
            Ok(ExecuteOutcome {
                message: Some("Opened in browser".to_string()),
                keep_open: false,
                refresh_query: false,
                missing_secret: None,
            })
        }
        LauncherActionType::PickColor | LauncherActionType::TakeScreenshot => Ok(ExecuteOutcome {
            message: Some("Launching GNOME portal…".to_string()),
            keep_open: false,
            refresh_query: false,
            missing_secret: None,
        }),
        LauncherActionType::Copy => {
            copy_to_clipboard_blocking(&item.action.payload)?;
            if clip_prefs.enabled {
                clip.record(&item.action.payload, clip_prefs.max_items);
            }
            Ok(ExecuteOutcome {
                message: Some("Copied to clipboard".to_string()),
                keep_open: false,
                refresh_query: false,
                missing_secret: None,
            })
        }
        LauncherActionType::CopySensitive => unreachable!("Handled asynchronously above"),
        LauncherActionType::OpenSettings => Ok(ExecuteOutcome {
            message: None,
            keep_open: true,
            refresh_query: false,
            missing_secret: None,
        }),
        LauncherActionType::AiAsk => Err("Use ask_gemini for AI requests.".to_string()),
        LauncherActionType::Plugin => unreachable!("Handled asynchronously above"),
    })
    .await
    .map_err(|err| format!("Failed to join execution task: {err}"))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RestoreClipboardOutcome {
    pasted: bool,
    formatted: bool,
}

#[tauri::command]
async fn restore_clipboard_entry(
    app: AppHandle,
    id: String,
    plain_text: bool,
    clipboard_store: State<'_, ClipboardStore>,
) -> Result<RestoreClipboardOutcome, String> {
    let entry = clipboard_store
        .get_entry(&id)
        .ok_or_else(|| "Clipboard entry not found".to_string())?;

    let mut formatted = false;
    if let Some(ref img_uri) = entry.image_data_uri {
        copy_image_to_clipboard(img_uri.clone()).await?;
    } else {
        let text = entry.text.clone();
        let html = if plain_text { None } else { entry.html.clone() };
        formatted = html.is_some();
        let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
        app.run_on_main_thread(move || {
            let res = clipboard::write_native_gtk_clipboard(&text, html.as_deref());
            let _ = tx.send(res);
        })
        .map_err(|err| format!("Failed to schedule GTK clipboard write: {err}"))?;
        rx.await
            .map_err(|err| format!("GTK clipboard write cancelled: {err}"))??;
    }

    hide_main_window(&app);
    tokio::time::sleep(Duration::from_millis(95)).await;
    let pasted = tokio::task::spawn_blocking(clipboard::try_ydotool_paste)
        .await
        .unwrap_or(false);

    Ok(RestoreClipboardOutcome { pasted, formatted })
}

#[tauri::command]
async fn sync_native_clipboard(
    app: AppHandle,
    clipboard_store: State<'_, ClipboardStore>,
    config_state: State<'_, ConfigState>,
) -> Result<bool, String> {
    let prefs = config_state.snapshot().clipboard;
    if !prefs.enabled {
        return Ok(false);
    }
    let store = clipboard_store.inner().clone();
    let (tx, rx) = tokio::sync::oneshot::channel::<bool>();
    app.run_on_main_thread(move || {
        let recorded = clipboard::capture_native_gtk_clipboard(&store, &prefs);
        let _ = tx.send(recorded);
    })
    .map_err(|err| format!("Failed to schedule GTK clipboard read: {err}"))?;

    rx.await
        .map_err(|err| format!("GTK clipboard read cancelled: {err}"))
}

#[tauri::command]
async fn capture_clipboard_text(
    text: String,
    clipboard_store: State<'_, ClipboardStore>,
    config_state: State<'_, ConfigState>,
) -> Result<bool, String> {
    let prefs = config_state.snapshot().clipboard;
    if !prefs.enabled {
        return Ok(false);
    }
    let store = clipboard_store.inner().clone();
    tokio::task::spawn_blocking(move || {
        store.prune_expired(prefs.retention_days);
        store.record(&text, prefs.max_items)
    })
    .await
    .map_err(|err| format!("Failed to join clipboard capture task: {err}"))
}

#[tauri::command]
async fn capture_clipboard_image(
    data_uri: String,
    clipboard_store: State<'_, ClipboardStore>,
    config_state: State<'_, ConfigState>,
) -> Result<bool, String> {
    let prefs = config_state.snapshot().clipboard;
    if !prefs.enabled {
        return Ok(false);
    }
    let store = clipboard_store.inner().clone();
    tokio::task::spawn_blocking(move || {
        store.record_image(&data_uri, prefs.max_items, prefs.retention_days)
    })
    .await
    .map_err(|err| format!("Failed to join clipboard image task: {err}"))
}

#[tauri::command]
async fn merge_clipboard_item(
    id: String,
    clipboard_store: State<'_, ClipboardStore>,
    config_state: State<'_, ConfigState>,
) -> Result<String, String> {
    let prefs = config_state.snapshot().clipboard;
    let store = clipboard_store.inner().clone();
    tokio::task::spawn_blocking(move || {
        let merged = store.merge_with_latest(&id, prefs.max_items)?;
        let _ = copy_to_clipboard_blocking(&merged);
        Ok(merged)
    })
    .await
    .map_err(|err| format!("Failed to join clipboard merge task: {err}"))?
}

#[tauri::command]
async fn copy_image_to_clipboard(data_uri: String) -> Result<(), String> {
    use base64::Engine;
    let b64 = data_uri
        .trim()
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| "Unsupported image data URI.".to_string())?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|err| format!("Invalid PNG data: {err}"))?;
    tokio::task::spawn_blocking(move || {
        let mut child = Command::new("wl-copy")
            .arg("--type")
            .arg("image/png")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("Failed launching wl-copy for image: {err}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(err) = stdin.write_all(&bytes) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Failed writing image to clipboard: {err}"));
            }
        }
        let status = child
            .wait()
            .map_err(|err| format!("wl-copy image wait failed: {err}"))?;
        if !status.success() {
            return Err("wl-copy exited with non-zero status for image.".to_string());
        }
        Ok(())
    })
    .await
    .map_err(|err| format!("Failed joining image copy task: {err}"))?
}

#[tauri::command]
async fn trash_file_path(path: String, confirmed: Option<bool>) -> Result<String, String> {
    let is_confirmed = confirmed.unwrap_or(false);
    tokio::task::spawn_blocking(move || files::trash_path(&path, is_confirmed))
        .await
        .map_err(|err| format!("Failed joining trash task: {err}"))?
}

#[tauri::command]
async fn rename_file_path(path: String, new_name: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || files::rename_path(&path, &new_name))
        .await
        .map_err(|err| format!("Failed joining rename task: {err}"))?
}

#[tauri::command]
async fn move_file_path(path: String, dest_dir: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || files::move_path(&path, &dest_dir))
        .await
        .map_err(|err| format!("Failed joining move task: {err}"))?
}

#[tauri::command]
async fn copy_file_path(path: String, dest_dir: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || files::copy_path(&path, &dest_dir))
        .await
        .map_err(|err| format!("Failed joining copy task: {err}"))?
}

#[tauri::command]
async fn preview_file_path(path: String) -> Result<FilePreviewData, String> {
    tokio::task::spawn_blocking(move || files::preview_file(&path))
        .await
        .map_err(|err| format!("Failed joining preview task: {err}"))?
}

#[tauri::command]
async fn record_emoji_use(
    glyph: String,
    emoji_store: State<'_, EmojiStore>,
) -> Result<(), String> {
    let store = emoji_store.inner().clone();
    tokio::task::spawn_blocking(move || store.record_use(&glyph))
        .await
        .map_err(|err| format!("Failed to join emoji task: {err}"))
}

#[tauri::command]
async fn toggle_clipboard_pin(
    id: String,
    clipboard_store: State<'_, ClipboardStore>,
) -> Result<bool, String> {
    let store = clipboard_store.inner().clone();
    tokio::task::spawn_blocking(move || store.toggle_pin(&id))
        .await
        .map_err(|err| format!("Failed to join clipboard pin task: {err}"))?
}

#[tauri::command]
async fn delete_clipboard_item(
    id: String,
    clipboard_store: State<'_, ClipboardStore>,
) -> Result<(), String> {
    let store = clipboard_store.inner().clone();
    tokio::task::spawn_blocking(move || store.delete_entry(&id))
        .await
        .map_err(|err| format!("Failed to join clipboard delete task: {err}"))?
}

#[tauri::command]
async fn copy_sensitive_to_clipboard(
    text: String,
    clipboard_store: State<'_, ClipboardStore>,
) -> Result<(), String> {
    clipboard::copy_sensitive_with_autoclear(&clipboard_store, &text).await
}

#[tauri::command]
async fn track_flight_detail(
    flight_code: String,
    flight_store: State<'_, FlightStore>,
    config_state: State<'_, ConfigState>,
) -> Result<FlightDetail, String> {
    flights::fetch_flight_detail(&flight_store, &config_state, &flight_code).await
}

#[tauri::command]
async fn fetch_weather_detail(
    city: Option<String>,
    weather_cache: State<'_, WeatherCache>,
    config_state: State<'_, ConfigState>,
) -> Result<WeatherDetail, String> {
    weather::fetch_weather_detail(&weather_cache, &config_state, city.as_deref()).await
}

#[tauri::command]
async fn lookup_dictionary_word(word: String) -> Result<DictionaryDetail, String> {
    dictionary::lookup_word(&word).await
}

#[tauri::command]
async fn fetch_disney_park_detail(
    park_code: String,
    disney_cache: State<'_, DisneyCache>,
) -> Result<DisneyParkDetail, String> {
    disney::fetch_park_detail(&disney_cache, &park_code).await
}

#[tauri::command]
fn get_config(config_state: State<'_, ConfigState>) -> AppConfig {
    config_state.snapshot()
}

#[tauri::command]
async fn save_config(
    config: AppConfig,
    config_state: State<'_, ConfigState>,
    calendar_cache: State<'_, CalendarCache>,
    weather_cache: State<'_, WeatherCache>,
    contacts_cache: State<'_, ContactsCache>,
) -> Result<AppConfig, String> {
    let state = config_state.inner().clone();
    let cal = calendar_cache.inner().clone();
    let wx = weather_cache.inner().clone();
    let ct = contacts_cache.inner().clone();
    let saved = tokio::task::spawn_blocking(move || state.update(config))
        .await
        .map_err(|err| format!("Failed to join config save task: {err}"))??;
    cal.invalidate();
    wx.invalidate_summary();
    ct.invalidate();
    Ok(saved)
}

#[tauri::command]
async fn reset_config(
    config_state: State<'_, ConfigState>,
    calendar_cache: State<'_, CalendarCache>,
    weather_cache: State<'_, WeatherCache>,
    contacts_cache: State<'_, ContactsCache>,
) -> Result<AppConfig, String> {
    let state = config_state.inner().clone();
    let cal = calendar_cache.inner().clone();
    let wx = weather_cache.inner().clone();
    let ct = contacts_cache.inner().clone();
    let reset = tokio::task::spawn_blocking(move || state.reset())
        .await
        .map_err(|err| format!("Failed to join config reset task: {err}"))??;
    cal.invalidate();
    wx.invalidate_summary();
    ct.invalidate();
    Ok(reset)
}

#[tauri::command]
async fn get_secret_statuses() -> Result<SecretStatuses, String> {
    tokio::task::spawn_blocking(secrets::get_all_secret_statuses)
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))
}

#[tauri::command]
async fn set_integration_secret(
    service: String,
    value: String,
    calendar_cache: State<'_, CalendarCache>,
) -> Result<(), String> {
    let key = SecretKey::from_service_id(&service)?;
    let cal = calendar_cache.inner().clone();
    tokio::task::spawn_blocking(move || secrets::store_secret(key, &value))
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))??;
    if key == SecretKey::CalendarIcsUrl {
        cal.invalidate();
    }
    Ok(())
}

#[tauri::command]
async fn delete_integration_secret(
    service: String,
    calendar_cache: State<'_, CalendarCache>,
) -> Result<(), String> {
    let key = SecretKey::from_service_id(&service)?;
    let cal = calendar_cache.inner().clone();
    tokio::task::spawn_blocking(move || secrets::delete_secret(key))
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))??;
    if key == SecretKey::CalendarIcsUrl {
        cal.invalidate();
    }
    Ok(())
}

#[tauri::command]
async fn has_todoist_token() -> Result<bool, String> {
    tokio::task::spawn_blocking(secrets::has_todoist_api_token)
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?
}

#[tauri::command]
async fn set_todoist_token(token: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || secrets::store_todoist_api_token(&token))
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?
}

#[tauri::command]
async fn delete_todoist_token() -> Result<(), String> {
    tokio::task::spawn_blocking(secrets::delete_todoist_api_token)
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HomeStripData {
    top_items: Vec<LauncherItem>,
    active_timer: Option<HomeTimerSummary>,
    weather: Option<HomeWeatherSummary>,
    spotify: Option<HomeSpotifySummary>,
    next_event: Option<HomeCalendarSummary>,
}

#[tauri::command]
async fn get_home_strip(
    frecency: State<'_, FrecencyStore>,
    app_cache: State<'_, AppCache>,
    timer_manager: State<'_, TimerManager>,
    weather_cache: State<'_, WeatherCache>,
    calendar_cache: State<'_, CalendarCache>,
    config_state: State<'_, ConfigState>,
) -> Result<HomeStripData, String> {
    let mut top_items = frecency.top_home_items(4);
    for item in &mut top_items {
        if item.category == LauncherCategory::App && item.icon.is_none() {
            item.icon = app_cache.icon_data_uri_for_app(&item.id);
        }
    }
    if top_items.is_empty() {
        for candidate in ["ghostty", "chrome", "files", "settings"] {
            if let Some(item) = app_cache.search(candidate, 1).into_iter().next() {
                if !top_items.iter().any(|existing| existing.id == item.id) {
                    top_items.push(item);
                }
            }
            if top_items.len() >= 4 {
                break;
            }
        }
    }
    let spotify_summary = if config_state.snapshot().enabled_plugins.spotify {
        spotify::fetch_home_spotify().await
    } else {
        None
    };
    Ok(HomeStripData {
        top_items,
        active_timer: timer_manager.next_active_summary(),
        weather: weather_cache.cached_summary(),
        spotify: spotify_summary,
        next_event: calendar_cache.next_upcoming_cached(),
    })
}

#[tauri::command]
fn get_diagnostics_log(diagnostics_log: State<'_, DiagnosticsLog>) -> Vec<DiagnosticEvent> {
    diagnostics_log.snapshot()
}

#[tauri::command]
fn clear_diagnostics_log(diagnostics_log: State<'_, DiagnosticsLog>) {
    diagnostics_log.clear();
}

#[tauri::command]
fn export_config_json(config_state: State<'_, ConfigState>) -> Result<String, String> {
    let snapshot = config_state.snapshot();
    serde_json::to_string_pretty(&snapshot)
        .map_err(|err| format!("Failed serializing config JSON: {err}"))
}

#[tauri::command]
async fn import_config_json(
    raw_json: String,
    config_state: State<'_, ConfigState>,
    calendar_cache: State<'_, CalendarCache>,
    weather_cache: State<'_, WeatherCache>,
    contacts_cache: State<'_, ContactsCache>,
) -> Result<AppConfig, String> {
    let parsed: AppConfig = serde_json::from_str(&raw_json)
        .map_err(|err| format!("Invalid Communicore config JSON: {err}"))?;
    let state = config_state.inner().clone();
    let cal = calendar_cache.inner().clone();
    let wx = weather_cache.inner().clone();
    let ct = contacts_cache.inner().clone();
    let imported = tokio::task::spawn_blocking(move || state.update(parsed))
        .await
        .map_err(|err| format!("Failed to join config import task: {err}"))??;
    cal.invalidate();
    wx.invalidate_summary();
    ct.invalidate();
    Ok(imported)
}

#[tauri::command]
async fn take_screenshot(app: AppHandle) -> Result<String, String> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    tokio::time::sleep(Duration::from_millis(140)).await;
    color::take_screenshot_portal().await
}

#[tauri::command]
async fn pick_screen_color(
    app: AppHandle,
    clipboard_store: State<'_, ClipboardStore>,
    config_state: State<'_, ConfigState>,
) -> Result<String, String> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    // Give Mutter a moment to unmap the launcher before the eyedropper grabs focus
    tokio::time::sleep(Duration::from_millis(120)).await;

    let result = color::pick_screen_color_portal().await;
    match result {
        Ok(hex) => {
            let hex_copy = hex.clone();
            let store = clipboard_store.inner().clone();
            let prefs = config_state.snapshot().clipboard;
            let _ = tokio::task::spawn_blocking(move || {
                let _ = copy_to_clipboard_blocking(&hex_copy);
                if prefs.enabled {
                    store.record(&hex_copy, prefs.max_items);
                }
            })
            .await;

            show_main_window(&app);
            let _ = app.emit("communicore://color-picked", &hex);
            Ok(hex)
        }
        Err(err) => {
            show_main_window(&app);
            Err(err)
        }
    }
}

#[tauri::command]
async fn get_system_health() -> Result<commands::setup::SystemHealthReport, String> {
    tokio::task::spawn_blocking(commands::setup::check_system_health)
        .await
        .map_err(|err| format!("Failed to check system health: {err}"))
}

#[tauri::command]
async fn bind_gnome_hotkey(shortcut: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || commands::setup::bind_gnome_hotkey(&shortcut))
        .await
        .map_err(|err| format!("Failed to bind GNOME hotkey: {err}"))?
}

#[tauri::command]
async fn open_in_ghostty(
    path: String,
    config_state: State<'_, ConfigState>,
) -> Result<String, String> {
    let preferred = config_state.snapshot().preferred_terminal;
    tokio::task::spawn_blocking(move || files::open_in_terminal(&path, preferred))
        .await
        .map_err(|err| format!("Failed to join terminal task: {err}"))?
}

#[tauri::command]
async fn open_url(url: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || files::open_url(&url))
        .await
        .map_err(|err| format!("Failed to join open_url task: {err}"))?
}

#[tauri::command]
async fn has_gemini_api_key() -> Result<bool, String> {
    tokio::task::spawn_blocking(secrets::has_gemini_api_key)
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?
}

#[tauri::command]
async fn set_gemini_api_key(api_key: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || secrets::store_gemini_api_key(&api_key))
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?
}

#[tauri::command]
async fn delete_gemini_api_key() -> Result<(), String> {
    tokio::task::spawn_blocking(secrets::delete_gemini_api_key)
        .await
        .map_err(|err| format!("Failed to join keyring task: {err}"))?
}

#[tauri::command]
async fn ask_gemini(
    prompt: String,
    app: AppHandle,
    gemini_state: State<'_, GeminiState>,
    config_state: State<'_, ConfigState>,
) -> Result<u64, String> {
    let model = config_state.snapshot().gemini_model;
    gemini::start_gemini_stream(app, prompt, Some(model), &gemini_state).await
}

#[tauri::command]
fn cancel_gemini(gemini_state: State<'_, GeminiState>) {
    gemini_state.cancel_active();
}

fn copy_to_clipboard_blocking(text: &str) -> Result<(), String> {
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];

    for (bin, args) in candidates {
        let spawn = Command::new(bin)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();

        if let Ok(mut child) = spawn {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().map(|s| s.success()).unwrap_or(false) {
                return Ok(());
            }
        }
    }

    Err("No native clipboard helper available; use browser clipboard fallback.".to_string())
}

#[tauri::command]
async fn copy_to_clipboard(
    text: String,
    clipboard_store: State<'_, ClipboardStore>,
    config_state: State<'_, ConfigState>,
) -> Result<(), String> {
    let prefs = config_state.snapshot().clipboard;
    let store = clipboard_store.inner().clone();
    tokio::task::spawn_blocking(move || {
        copy_to_clipboard_blocking(&text)?;
        if prefs.enabled {
            store.record(&text, prefs.max_items);
        }
        Ok(())
    })
    .await
    .map_err(|err| format!("Failed to join clipboard task: {err}"))?
}

fn main() {
    let action = match parse_cli_action() {
        Ok(action) => action,
        Err(err) => {
            eprintln!("communicore: {err}");
            process::exit(2);
        }
    };

    let socket_path = match resolve_socket_path() {
        Ok(path) => path,
        Err(err) => {
            eprintln!("communicore: {err}");
            process::exit(1);
        }
    };

    // Fast path: handle single-instance client IPC before initializing GTK/WebKit.
    let start_visible = match action {
        CliAction::Hide => {
            let _ = send_ipc_command(&socket_path, IpcCommand::Hide);
            return;
        }
        CliAction::Quit => {
            let _ = send_ipc_command(&socket_path, IpcCommand::Quit);
            return;
        }
        CliAction::StartHidden => {
            if matches!(send_ipc_command(&socket_path, IpcCommand::Ping), Ok(true)) {
                return;
            }
            false
        }
        CliAction::Show => {
            if matches!(send_ipc_command(&socket_path, IpcCommand::Show), Ok(true)) {
                return;
            }
            true
        }
        CliAction::Toggle | CliAction::LaunchOrToggle => {
            if matches!(send_ipc_command(&socket_path, IpcCommand::Toggle), Ok(true)) {
                return;
            }
            // Cold-start daemon with window shown when no instance is listening.
            true
        }
    };

    let std_listener = match bind_ipc_listener(&socket_path) {
        Ok(BindOutcome::Bound(listener)) => listener,
        Ok(BindOutcome::AlreadyRunning) => {
            // Another instance won the simultaneous startup race; forward our CLI command.
            let forward_cmd = match action {
                CliAction::Show => Some(IpcCommand::Show),
                CliAction::Toggle | CliAction::LaunchOrToggle => Some(IpcCommand::Toggle),
                CliAction::StartHidden | CliAction::Hide | CliAction::Quit => None,
            };
            if let Some(cmd) = forward_cmd {
                let _ = send_ipc_command(&socket_path, cmd);
            }
            return;
        }
        Err(err) => {
            eprintln!("communicore: {err}");
            process::exit(1);
        }
    };

    let socket_guard = SocketGuard {
        path: socket_path.clone(),
    };

    let mut listener_opt = Some(std_listener);

    let app_cache = AppCache::default();
    let warm_cache = app_cache.clone();
    let gemini_state = GeminiState::default();
    let config_state = ConfigState::load_or_default();
    let currency_cache = CurrencyCache::load_or_fallback();
    let emoji_store = EmojiStore::load();
    let clipboard_store = ClipboardStore::load();
    let bookmarks = BookmarkCache::default();
    let contacts = ContactsCache::default();
    let calendar_cache = CalendarCache::default();
    let timer_manager = TimerManager::default();
    let frecency_store = FrecencyStore::load();
    let flight_store = FlightStore::load();
    let weather_cache = WeatherCache::default();
    let disney_cache = DisneyCache::default();
    let diagnostics_log = DiagnosticsLog::default();
    diagnostics_log.record("ipc", "info", "Communicore daemon started on Unix socket");
    let plugin_registry = PluginRegistry::with_services(
        clipboard_store.clone(),
        flight_store.clone(),
        weather_cache.clone(),
        disney_cache.clone(),
        calendar_cache.clone(),
        config_state.clone(),
    );

    let fx_for_bg = currency_cache.clone();
    let wx_for_bg = weather_cache.clone();
    let cfg_for_wx = config_state.clone();

    let app = match tauri::Builder::default()
        .manage(app_cache)
        .manage(gemini_state)
        .manage(plugin_registry)
        .manage(config_state)
        .manage(currency_cache)
        .manage(emoji_store)
        .manage(clipboard_store)
        .manage(bookmarks)
        .manage(contacts)
        .manage(calendar_cache)
        .manage(timer_manager)
        .manage(frecency_store)
        .manage(flight_store)
        .manage(weather_cache)
        .manage(disney_cache)
        .manage(diagnostics_log)
        .invoke_handler(tauri::generate_handler![
            hide_window,
            get_platform_info,
            get_system_health,
            bind_gnome_hotkey,
            get_diagnostics_log,
            clear_diagnostics_log,
            get_home_strip,
            search_local,
            search_files,
            search_plugin,
            execute_item,
            track_flight_detail,
            fetch_weather_detail,
            lookup_dictionary_word,
            fetch_disney_park_detail,
            take_screenshot,
            pick_screen_color,
            open_in_ghostty,
            open_url,
            trash_file_path,
            rename_file_path,
            move_file_path,
            copy_file_path,
            preview_file_path,
            copy_to_clipboard,
            copy_image_to_clipboard,
            copy_sensitive_to_clipboard,
            restore_clipboard_entry,
            sync_native_clipboard,
            capture_clipboard_text,
            capture_clipboard_image,
            merge_clipboard_item,
            record_emoji_use,
            toggle_clipboard_pin,
            delete_clipboard_item,
            get_config,
            save_config,
            reset_config,
            export_config_json,
            import_config_json,
            get_secret_statuses,
            set_integration_secret,
            delete_integration_secret,
            has_gemini_api_key,
            set_gemini_api_key,
            delete_gemini_api_key,
            has_todoist_token,
            set_todoist_token,
            delete_todoist_token,
            ask_gemini,
            cancel_gemini
        ])
        .on_window_event(|window, event| {
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                WindowEvent::Focused(true) => {
                    let app = window.app_handle();
                    let prefs = app.state::<ConfigState>().snapshot().clipboard;
                    if prefs.enabled {
                        let store = app.state::<ClipboardStore>().inner().clone();
                        let _ = clipboard::capture_native_gtk_clipboard(&store, &prefs);
                    }
                }
                _ => {}
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                warm_cache.load_now();
            });
            fx_for_bg.spawn_background_refresh();
            tauri::async_runtime::spawn(async move {
                loop {
                    if cfg_for_wx.snapshot().show_zero_query_home {
                        let _ = weather::fetch_weather_detail(&wx_for_bg, &cfg_for_wx, None).await;
                    }
                    tokio::time::sleep(Duration::from_secs(25 * 60)).await;
                }
            });
            if let Some(listener) = listener_opt.take() {
                spawn_ipc_server(handle.clone(), listener);
            }
            if start_visible {
                show_main_window(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
    {
        Ok(app) => app,
        Err(err) => {
            eprintln!("communicore: failed to build Tauri application: {err}");
            drop(socket_guard);
            process::exit(1);
        }
    };

    app.run(move |_app_handle, event| {
        if matches!(event, RunEvent::Exit) {
            let _ = fs::remove_file(&socket_guard.path);
        }
    });
}
