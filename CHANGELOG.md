# Changelog

All notable changes to **Communicore** are documented here.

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
