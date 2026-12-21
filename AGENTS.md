# AGENTS.md — Communicore

## Project Overview
**Communicore** is a fast, keyboard-first, Wayland-friendly desktop launcher for Zorin OS (GNOME) built with **Tauri v2**, **React + TypeScript + Tailwind CSS**, and **Rust**. It unifies zero-latency local actions (apps, files, math, Linux system controls) with a **Gemini** backend for grounded search and natural-language intent routing, plus modular plugins (Todoist, Spotify).

## Tech Stack & Environment
- **Target OS:** Zorin OS (Ubuntu/GNOME, Wayland primary)
- **Binary / CLI Name:** `communicore` (toggle flag: `communicore --toggle`)
- **Runtime Socket:** `$XDG_RUNTIME_DIR/communicore.sock`
- **Frontend:** React 18+, TypeScript (strict), Vite, Tailwind CSS
- **Backend:** Rust (Tauri v2), Tokio async runtime
- **External CLI Dependencies (checked at runtime):** `fd` (or `fdfind`), `gsettings`, `nmcli`, `wpctl`, `playerctl`, `nautilus`, `ghostty`
- **Secret Storage:** GNOME Keyring via the Rust `keyring` crate (never store API keys in plaintext JSON, `.env`, or frontend `localStorage`)

## Core Architecture Rules

### 1. Local-First Routing (`src-tauri/src/router.rs`)
Every keystroke routes through fast, non-blocking local handlers before ever touching the network:
1. **Math/Unit expressions** (`= ...` or valid arithmetic) → `commands/math.rs` (instant, synchronous)
2. **Explicit plugin prefixes** (`t ` / `td` for Todoist, `sp ` for Spotify, `? ` for Gemini) → dedicated handler
3. **General fuzzy query** → parallel search across cached `.desktop` apps (`commands/apps.rs`), whitelisted system settings (`commands/system.rs`), and debounced `fd` file search (`commands/files.rs`)
4. **AI Fallback** → Only invoke Gemini when prefixed with `? `, when the user presses `Tab` to "Ask Gemini", or on explicit submit. Never fire LLM requests on every keystroke.

### 2. Wayland Window & Hotkey Discipline
- **Do NOT** rely on X11-only global hotkey crates (`global-shortcut` plugins often fail silently under GNOME Wayland).
- Implement single-instance toggle IPC via a local Unix domain socket at `$XDG_RUNTIME_DIR/communicore.sock`. Launching `communicore --toggle` signals the resident daemon to show/hide and focus the window.
- Configure `tauri.conf.json` for a frameless, transparent, centered, always-on-top, skip-taskbar window (`width: 680`, dynamic height capped at `520`).
- Hide the window immediately on `Escape` or `blur`.

### 3. Security & System Safety
- **No arbitrary shell execution from frontend or LLM output.** `commands/system.rs` must expose strictly typed, whitelisted Rust functions (e.g., `set_dark_mode(bool)`, `set_volume(u8)`, `power_action(PowerCmd)`).
- Pass arguments to `std::process::Command` as separate `.arg()` items—never interpolate user or AI strings into `sh -c`.
- Destructive power actions (`reboot`, `shutdown`, `logout`) must require an explicit confirmation step (`ConfirmDialog.tsx`) in the UI before execution.

### 4. Standardized Result Contract
Both Rust (`serde::Serialize`) and TypeScript (`src/types/commands.ts`) must share this item shape:
```ts
export interface LauncherItem {
  id: string;
  category: 'app' | 'file' | 'math' | 'system' | 'todoist' | 'spotify' | 'ai';
  title: string;
  subtitle?: string;
  icon?: string;
  score: number;
  requiresConfirm?: boolean;
  action: {
    type: 'execute' | 'copy' | 'open_path' | 'reveal_path' | 'ai_ask' | 'plugin';
    payload: string;
  };
}