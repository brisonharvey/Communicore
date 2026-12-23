# Security Policy

## Security Architecture

Communicore is designed as a local-first desktop launcher with strict OS boundaries:

- **Credential Storage:** All third-party API keys and private URLs are stored via the OS Secret Service (GNOME Keyring) using the Rust `keyring` crate.
- **Command Safety:** System controls and external CLI integrations use whitelisted, typed Rust handlers with explicit `.arg()` calls — never interpolated `sh -c` strings.
- **Config Permissions:** `~/.config/communicore/config.json` and temporary SQLite snapshots in `$XDG_RUNTIME_DIR` are written with `0600` permissions.
- **No Telemetry:** Communicore makes outbound network requests only when you explicitly invoke an enabled online plugin (Gemini, Weather, Dictionary, Todoist, Flights, Disney, Currency FX).

## Reporting a Vulnerability

If you discover a security vulnerability, please **do not** open a public GitHub issue. Instead, report it privately via GitHub Security Advisories on this repository so we can investigate and ship a fix promptly.
