# Contributing to Communicore

Thanks for your interest in contributing to **Communicore**!

## Architecture & Engineering Rules

Before opening a PR, please read [AGENTS.md](AGENTS.md). Key invariants enforced across the codebase:

1. **Local-First Routing:** Never fire network or LLM requests on every keystroke.
2. **Wayland-Native IPC:** Keep single-instance toggling on `$XDG_RUNTIME_DIR/communicore.sock`; do not add X11-only global hotkey crates.
3. **No `sh -c`:** Pass all subprocess arguments via separate `std::process::Command::arg()` calls.
4. **Secrets in GNOME Keyring:** Never store API keys or tokens in plaintext config files or frontend `localStorage`.
5. **Wayland UI Discipline:** Do not use native `<select>` dropdowns in Settings (they trigger GTK/Wayland popup crashes on blur auto-hide); use in-DOM segmented `role="radiogroup"` controls.
6. **Confirm Destructive Actions:** Any destructive system or file action must require `ConfirmDialog` confirmation and backend `confirmed == true` validation.

## Local Verification Checklist

Run all checks before submitting a pull request:

```bash
npm run build
npm test
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
```
