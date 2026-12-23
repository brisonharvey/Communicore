## Summary

## Verification Checklist
- [ ] `npm run build` passes
- [ ] `npm test` passes
- [ ] `cd src-tauri && cargo clippy --all-targets -- -D warnings` passes
- [ ] `cd src-tauri && cargo test` passes
- [ ] Follows `AGENTS.md` (no `sh -c`, no native `<select>` popups on Wayland, secrets in GNOME Keyring)
