# Changelog

All notable changes to **Communicore** are documented here.

## [1.0.1] - 2026-12-23
### Added
- **Pavilion Accent Rings & Sub-Pane Breadcrumbs:** Active prefix modes (`sp`, `wx`, `t`/`td`, `fl`, `wdw`, `?`) tint the `SearchBar` ring; `FileActionsPane`, `TrackerDetailPane`, and `GeminiPreviewPane` render a single-line breadcrumb bar with `Esc` backstepping.
- **4-Tile `ZeroQueryHome` Hub:** Expanded idle hub into 4 calm glass tiles (Quick Launch + Timer, Weather, Spotify Now Playing, and Up Next ICS Calendar Event) with graceful offline degradation.
- **Opt-In Time-of-Day Atmosphere:** Optional Settings toggle shifting `EpcotBackdrop` subtly between daytime cool glass (06:30–18:30) and evening indigo/warm gold glow.
- **Per-Query Frecency Ranking:** Extended `FrecencyStore` with local per-query selection counts (`0600` JSON, zero telemetry, skipping sensitive categories) so choosing an item 2+ times for the same short query promotes it to position 1.
- **Onstage Recovery & `%s` URL Bangs:** Missing keyring secrets deep-link directly to the matching Settings slot; inactive Spotify offers one-click launch; `WebBang` templates now accept `%s` alongside `{query}`.
- **Runtime Diagnostics Log:** Added a bounded, secret-redacted in-memory event log inside **Settings → Plugins & Health** for socket IPC, `fd`/`rg` search, and plugin errors.

## [1.0.0] - 2026-12-23
### Added
- **Interactive 3-Step First-Run Onboarding Wizard:** One-click GNOME Wayland hotkey binder (`Super+Space` / `Alt+Space`), terminal/theme/plugin picker, and System Dependency Health Check.
- **Built-In Command Cheatsheet (`help` / `F1`):** Filterable reference of all active prefixes, shortcuts, and examples.
- **Opt-In Plugin Controls:** Toggleable plugins in Settings & Onboarding (`spotify`, `weather`, `dictionary` enabled by default; `gemini`, `todoist`, `bitwarden`, `flights`, `disney` opt-in by default, with seamless migration for existing configs).
- **Distro-Agnostic Terminal & File Manager Fallbacks:** Configurable `preferredTerminal` (`auto`, `ghostty`, `gnome-terminal`, `kgx`, `kitty`, `alacritty`, `wezterm`, `x-terminal-emulator`) and file-manager fallback (`nautilus`, `dolphin`, `nemo`, `thunar`, `xdg-open`).
- **Live `.desktop` App Index Auto-Refresh:** Automatically rescans when applications are installed or removed, plus a manual `Reload Applications` system command.
- **Automated Testing & CI/CD:** Vitest + React Testing Library smoke tests, 64 Rust unit tests, GitHub Actions CI (`ci.yml`), and tag-triggered `.deb` + `AppImage` GitHub Releases (`release.yml`).
- **Open-Source Release Docs:** MIT `LICENSE`, `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, and issue/PR templates.

### Changed
- Replaced `meval` with a zero-dependency recursive-descent math evaluator (eliminating the `nom v1.2.4` future-incompat Rust warning).
- Changed default Gemini model to `gemini-flash-latest` for out-of-the-box public API compatibility (other models remain selectable in Settings).

## [0.6.0] - 2026-12-22
- Added Alfred built-in feature parity: interactive file browser (`/` & `~/`), Universal File Actions (`Ctrl+K`), Multi-File Staging Buffer (`Alt+B`), full-text content search (`in <text>`), inline Quick Preview (`Alt+P`), fallback web searches, query history, Trash/Eject/Quit controls, offline Aspell spell check (`spell`), local contacts (`ct`), quick terminal commands (`>`), clipboard retention/merge (`Ctrl+M`), and best-effort PNG image clipboard capture.

## [0.5.0] - 2026-12-21
- Added EPCOT theme presets (`Beacon of Magic`, `EPCOT 82`, `Monorail`, `TRON Grid`, `Haunted Mansion`), native desktop app icons, Zero-Query Home, browser bookmarks, calendar `.ics`, frecency ranking, and Wayland `<select>` popup crash fix.

## [0.1.0] - 2026-12-18
- Initial Tauri v2 + React + Rust launcher with Wayland Unix socket toggle IPC, local math/apps/files/system commands, GNOME Keyring-backed Gemini streaming & intent routing, and Todoist/Spotify plugins.
