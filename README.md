# Communicore

**A fast, keyboard-first, Wayland-native desktop command palette for Linux (Ubuntu / Debian / Zorin OS / GNOME).**

Built with **Tauri v2 (Rust + Tokio)** and **React 18 + TypeScript + Tailwind CSS**, inspired by the speed of Raycast/Alfred and the classic futurism of EPCOT's CommuniCore.

| 4-Tile Hub (`ZeroQueryHome`) | Mixed Local Search |
| :---: | :---: |
| ![Communicore 4-Tile Hub](screenshots/01-hub-home.png) | ![Communicore Search Results](screenshots/02-search-results.png) |

| Rich & Plain Clipboard History (`cb`) | Plugins & System Health Check |
| :---: | :---: |
| ![Communicore Clipboard History](screenshots/03-clipboard-rich.png) | ![Communicore Plugins and Health](screenshots/04-settings-plugins-health.png) |

---

## Highlights

- **Wayland-First Architecture:** Single-instance Unix domain socket IPC at `$XDG_RUNTIME_DIR/communicore.sock` (`communicore --toggle`) — no fragile X11 global-hotkey hacks.
- **Zero-Latency Local Search:**
  - Cached `.desktop` application launcher with native icon theme resolution and automatic live index refresh.
  - Interactive filesystem browser (`/` and `~/`), Universal File Actions (`Ctrl+K`), Multi-File Staging Buffer (`Alt+B`), inline Quick Preview (`Alt+P`), and full-text content search (`in <text>` via `ripgrep` / `grep`).
  - Inline math (`= ...` or implicit arithmetic), unit/timezone/epoch conversions (`72 F to C`, `3pm EST to UTC`), and currency conversions (`100 usd to eur`).
  - Safe, whitelisted Linux system controls (dark mode, night light, brightness, PipeWire volume/audio/mic switcher, Wi-Fi/Bluetooth, Trash, Eject removable drives, Quit/Force Quit, and confirmed power actions).
  - Clipboard history (`cb`) with retention windows, text merging (`Ctrl+M`), and best-effort PNG image capture (zero `wl-paste` polling).
  - Offline utilities: Emoji picker (`:`), developer tools (`uuid`, `pass`, `b64`, `url`, `jwt`, `sha256`, `lorem`), color converter & Wayland eyedropper, quick Markdown notes (`n`), Pomodoro/countdown timers (`tm`), browser bookmarks (`bm`), local contacts (`ct` — Evolution, Thunderbird, or `.vcf`), offline Aspell spell check (`spell`), and quick terminal commands (`> <cmd>`).
- **Modular Opt-In Plugins:**
  - Zero-key defaults: **Spotify / MPRIS** (`sp`), **Weather** via Open-Meteo (`wx`), **Dictionary** (`def`).
  - Opt-in integrations (enabled in Settings or the First-Run Wizard): **Gemini AI** (`?` + `Tab` fallback with streaming & safe intent routing), **Todoist** (`t` / `td`), **Bitwarden** (`bw` via `rbw`/`bw`), **US Domestic Flights** (`fl`), and **Disney Parks** (`wdw`).
- **Guided First-Run Onboarding:** Built-in 3-step setup wizard with one-click GNOME Wayland shortcut binding (`Super+Space` / `Alt+Space`), terminal & plugin selection, and a live System Dependency Health Check.
- **Built-In Cheatsheet:** Type `help` or press `F1` anytime to browse and filter all active prefixes and shortcuts.

---

## Installation (Ubuntu / Debian / Zorin OS)

### 1. Download & Install `.deb` (Recommended)

Download the latest `Communicore_x.y.z_amd64.deb` from [GitHub Releases](https://github.com/brisonharvey/Communicore/releases), then run:

```bash
sudo apt install ./Communicore_1.0.1_amd64.deb
```

Optional recommended CLI utilities for full feature coverage:

```bash
sudo apt install -y fd-find ripgrep aspell wl-clipboard playerctl wireplumber
```

### 2. Launch Automatically on Startup

Communicore is designed to run silently in the background (`--hidden`) so your global shortcut wakes it in milliseconds.

#### Option A: `systemd` User Service (Recommended for `.deb` installs)

The `.deb` package installs `/usr/lib/systemd/user/communicore.service` tied to `graphical-session.target`. Enable it once to start immediately and auto-launch on every login:

```bash
systemctl --user daemon-reload
systemctl --user enable --now communicore.service
```

Verify it is running (or disable auto-start later):

```bash
systemctl --user status communicore.service
# To disable startup later:
# systemctl --user disable --now communicore.service
```

#### Option B: XDG Autostart (AppImage or Non-`systemd` Desktops)

If you use the AppImage (or prefer GNOME Startup Applications / XDG Autostart), create `~/.config/autostart/communicore.desktop`:

```bash
mkdir -p ~/.config/autostart
cat << 'EOF' > ~/.config/autostart/communicore.desktop
[Desktop Entry]
Type=Application
Name=Communicore
Comment=Keyboard-first Wayland desktop command palette
Exec=/usr/bin/communicore --hidden
Terminal=false
X-GNOME-Autostart-enabled=true
EOF
```

*(If using the AppImage, replace `/usr/bin/communicore` with the full path to your `Communicore_1.0.1_amd64.AppImage`.)*

### 3. Bind Your Global Hotkey

Launch Communicore once (`communicore --toggle`) and use the built-in **First-Run Wizard** to bind `Super+Space` or `Alt+Space` automatically on GNOME Wayland.

On other Wayland compositors (Hyprland, Sway, KDE Plasma), bind your preferred shortcut to:

```text
/usr/bin/communicore --toggle
```

### AppImage

Download `Communicore_1.0.1_amd64.AppImage`, make it executable (`chmod +x`), and launch it directly (or add it to `~/.config/autostart/communicore.desktop` as shown above).

---

## Security & Privacy Model

- **Zero Telemetry:** Communicore collects no analytics or usage telemetry.
- **GNOME Keyring Secrets:** All API keys and tokens (Gemini, Todoist, AirLabs, FlightAware, private `.ics` URL) are stored exclusively in GNOME Keyring (`secret-service`) — never in plaintext JSON, `.env`, or `localStorage`.
- **No `sh -c` Shell Execution:** Every subprocess call uses strictly typed, whitelisted commands with separate `.arg()` arguments.
- **Destructive Action Confirmation:** Power actions (`logout`, `reboot`, `shutdown`), Move to Trash, Empty Trash, and Force Quit (`SIGKILL`) always require explicit confirmation in `ConfirmDialog`.

---

## Development

### Prerequisites (Ubuntu / Debian)

```bash
sudo apt install -y build-essential pkg-config libssl-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libsecret-1-dev patchelf
```

### Build & Test

```bash
npm ci
npm run build
npm test
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
```

### Build `.deb` & `AppImage` Bundles

```bash
npm run tauri -- build --bundles deb,appimage
```

---

## License

MIT — see [LICENSE](LICENSE).
