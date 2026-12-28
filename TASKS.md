# TASKS.md: Unclog Free Local Open Source Tracker

Check off items (`- [x]`) only after running all verification commands in `AGENTS.md` (`cargo clippy`, `cargo test`, `tsc --noEmit`, `npm run build`).

Unclog is completely free, every feature unlocked, fully local, and fully open source (MIT). There are no paywalls, Pro tiers, license keys, payment code, accounts, telemetry, or cloud uploads.

---

## Current product direction (Dec 28, 2026)
- [x] Rewrite `unclog-spec.md`, `unclog-next-version-spec.md`, `AGENTS.md`, `TASKS.md`, and `README.md` for the free local open source product.
- [x] Add MIT `LICENSE`.
- [x] Remove production mock/preview IPC data. The desktop app now requires real Tauri IPC.
- [x] Keep `LicenseTier` as `Free` only.

## Next version features (implement and verify in this order)
- [x] 1. Secret and Key Leak Shield across all AI configs
- [x] 2. Hidden Token Tax X Ray and MCP profiles
- [x] 3. Cross Agent Handoff and unified local session search
- [ ] 4. 5 Hour Quota Burn Radar and runaway loop alerts
- [ ] 5. Agent Time Machine snapshots and restore
- [ ] 6. Parallel Agent Worktree Studio
- [ ] 7. Unified Rules, Skills and Ignore Sync
- [ ] 8. Disk Reclaim upgrades, WSL2 manager, drive relocation, and native NTFS LZX compression

### Live verification log
- Dec 28, 2026 14:47 IST: `cargo tauri dev` launched the native Unclog window. Live `C:` scan reported 13.2 GB reclaimable. Compared with real folders: `C:\Users\Lenovo\.codex\sessions` 297.7 MB, `C:\Users\Lenovo\.codex\.tmp` 63.4 MB, VS Code `CachedExtensionVSIXs` about 1.92 GB. OpenCode snapshot scanner size 8.22 GB vs recursive 8,414.9 MB is consistent with hardlink-aware unique size.
- Secret Shield live IPC scan of this laptop: 8 files scanned, 0 known provider keys, missing `C:\Users\Lenovo\.claude\.mcp.json` and Windsurf `mcp_config.json`. Independent prefix grep of Cursor, Codex, Claude, OpenCode, VS Code, and Gemini configs found no matching live keys. Console errors: 0.
- Windsurf MCP config is not installed at the spec path on this laptop, so Windsurf secret scanning is not marked verified.
- BitLocker labels stay `unknown` without administrator rights. `manage-bde` is denied in this session. This is expected for a zero-admin daily app.
- Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (29 passed), `npx tsc --noEmit`, `npm run build`.
- Token Tax live IPC: Cursor/OpenCode/VS Code/Gemini `unityMCP`, Codex `node_repl` enabled and `cua_repl` disabled, `AGENTS.md` 5889 bytes estimated as 1473 tokens. Missing `.cursorignore`, `.claudeignore`, `.geminiignore` matched the real project folder. Saved profile `Lean Coding` to `D:\UnclogData\mcp-profiles.json`. Preview apply listed the three enabled servers and changed no configs. Apply/rollback passed on a disposable copy under `D:\unclog\.test-tmp\mcp-profile`. Real MCP config rewrite is waiting for user confirmation.
- Session index live IPC: 335 sessions written to `D:\UnclogData\sessions.sqlite`. Search for `scanner` returned real Codex rollout files that exist on disk. Handoff brief used the latest Antigravity summary and real `git status` / `git diff --stat` from `D:\unclog`. Windsurf workspaceStorage is empty on this laptop. Gemini CLI `%USERPROFILE%\.gemini\tmp\*\chats` is missing; Antigravity summaries were used instead.
- Rechecked after features 2 and 3: `cargo clippy --all-targets -- -D warnings`, `cargo test` (34 passed), `npx tsc --noEmit`, `npm run build`.

---

---

## Phase 0: Repo Hygiene & Shared Contract
- [x] **[Cursor]** Verify `.gitignore` blocks `design-refs/`, `target/`, `node_modules/`, `dist/`, `.env*`, `*.sqlite`, `*.log`, `.test-tmp/`, `*.key`, `*.pem`.
- [x] **[Cursor]** Scaffold Tauri v2 + React + TypeScript + Tailwind CSS inside this `D:` repo and verify `npm run build` + `cargo check` work cleanly.
- [x] **[Cursor]** Create `src-tauri/src/types.rs` with complete `serde` structs for:
  - `DriveInfo` (drive letter, free/total bytes, BitLocker status, single-drive detection)
  - `SafetyTier` (`Green`, `Amber`, `Red`)
  - `DetectedItem` (id, app name, category, path, size bytes, tier, lock status, reclaim strategy, is_unknown_radar)
  - `ScanReport` (drives, items, total reclaimable bytes, unknown radar items, timestamp)
  - `CleanupRequest` / `CleanupResult` (dry-run flag, direct delete vs quarantine, reclaimed bytes, errors)
  - `RelocationPlan` / `RelocationResult` (Tier 1 env var moves & WSL2 VHDX compact/move, dry-run preview)
  - `WslDistroInfo` (name, vhdx path, current size, reclaimable estimate)
  - `RuleDefinition` / `RulesBundle` (version, signature field, rules array)
  - `LicenseTier` (`Free`)
- [x] **[Cursor]** Create initial `rules/rules.json` covering Cursor, VS Code, Claude Code, Codex, Windsurf, Ollama, HuggingFace, Cargo, npm/pnpm/yarn, pip/uv, Docker/WSL2 caches per `unclog-spec.md`.

---

## Phase 1A: Rust Systems Engines (Codex)
- [x] **[Codex]** Build `src-tauri/src/safety/paths.rs`: `\\?\` extended path normalization, path canonicalization, OneDrive cloud-file attribute guard (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` / `OFFLINE`), and safe boundary validator + unit tests.
- [x] **[Codex]** Build `src-tauri/src/safety/locks.rs`: targeted lock checker using instant non-destructive rename test + Windows Restart Manager (`rstrtmgr.dll`) + `sysinfo` `process.cmd()` matching (never killing generic `node.exe`) + unit tests.
- [x] **[Codex]** Build `src-tauri/src/safety/drives.rs`: enumerate fixed drives (`C:`, `D:`, `E:`), free/total space, single-drive detection, and BitLocker status detection + unit tests.
- [x] **[Codex]** Build `src-tauri/src/scanner/mod.rs`: fast parallel `walkdir` / `jwalk` scanner with `follow_links(false)` that evaluates `rules/rules.json` AND runs the **Day 0 Auto Detected Apps Radar** (>250 MB unknown folders in `%USERPROFILE%\.*`, `%APPDATA%`, `%LOCALAPPDATA%`, `%USERPROFILE%\.local\share`) + unit tests on `D:\...\.test-tmp\`.
- [x] **[Codex]** Build cleanup in `src-tauri/src/safety/cleanup.rs` (the live cleaner; `cleaner/mod.rs` was not added):
  - Dry-run mode (returns exact byte count & file list without deleting).
  - Green direct delete with `\\?\` paths (bypasses Recycle Bin for real `C:` drop).
  - Amber 14-day `zstd` compressed Quarantine + 1-click Undo restore + manifest metadata.
  - Safe `pnpm store prune` runner + unit tests verifying delete, quarantine, and restore round-trip.
- [x] **[Codex]** Build `src-tauri/src/relocator/env_mover.rs`: Tier 1 Native Env Var relocator (`OLLAMA_MODELS`, `CARGO_HOME`, `HF_HOME`, `CLAUDE_CONFIG_DIR`) with preflight space check, safe copy + verify + User env var update + rollback journal + unit tests.
- [x] **[Codex]** Build `src-tauri/src/relocator/wsl.rs`: detect WSL2 `ext4.vhdx` paths/sizes, safe dry-run plan, 1-click VHDX compaction (`wsl --shutdown` + `Optimize-VHD` / `diskpart` fallback), and `wsl --manage <distro> --move` wrapper + unit tests for parsing/planning.

---

## Phase 1B: Desktop UI & Tauri IPC Wiring (Cursor)
- [x] **[Cursor]** Wire Tauri commands in `src-tauri/src/lib.rs` / `main.rs` calling Codex's modules. Scan, dry-run preview, cleanup execute, quarantine list/restore, WSL, and relocation plan/execute call the real Rust engines. Radar and custom folders stay review-only.
- [x] **[Cursor]** Build **Overview / Scanner Dashboard** (`src/components/`): drive bar (`C:` vs `D:` free space), big "Scan C: Drive" action, live progress indicator, categorized results with Green/Amber/Red badges, and dry-run preview modal.
- [x] **[Cursor]** Build **Day 0 Unknown Bloat Radar** + **+ Add Custom Folder** picker inside the Scanner view.
- [x] **[Cursor]** Build **Cleaner & Quarantine Tab**: Green direct delete controls, Amber Quarantine list with 1-click Undo and expiry countdown, plus instant "Reclaimed GB" summary card.
- [x] **[Cursor]** Build **WSL2 & Drive Relocator Tab**: adapts cleanly if user has only a single drive (shows WSL2 VHDX Compactor + Cold Compression instead of `D:` move), shows BitLocker warning banner if `C:` is encrypted and `D:` is not, and previews every move before execution.
- [x] **[Cursor]** Build **Settings & Rules Tab**: shows current `rules.json` version, "Refresh Rules" button (prepared for Ed25519 signature verification), and Export Diagnostic Log (with personal usernames redacted).
- [x] **[Cursor]** Historical marketing website (`web/`) exists in the repo. Current work does not start or ship the website.

---

## Phase 1C: End-to-End Verification & Clean GitHub Push
- [x] **[Codex]** Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` and fix all warnings/failures.
- [ ] **[Cursor]** Run `npx tsc --noEmit`, `npm run build`, and `cargo tauri build --debug` and verify full desktop app launches, scans `C:` read-only, and passes dry-run tests with zero panics.
- [ ] **[Both]** Run `security-review` skill across all file deletion, env var, and WSL command paths.
- [x] **[Cursor]** Audit `git status` and push clean v0.1 Beta commit to `https://github.com/nAItiklearn/unclog`.

---

## Handoff Notes
*(Codex and Cursor leave short notes here when adding a new struct, command, or dependency.)*

## Handoff Notes for Cursor
- Use `scanner::scan()` for the bundled ScanReport and merge custom folders separately. Keep unknown radar items review-only.
- Cleanup lives in `safety::cleanup`. `lib.rs` now calls `preview`, `execute`, and `restore`. Quarantine entries are loaded from `%LOCALAPPDATA%\Unclog\quarantine\*.json`. Radar items and user-added custom folders stay review-only.
- Native env relocation reports `reclaimed_bytes = 0` until `discard_relocation_rollback` deletes the retained C: copy after the same path guards.
- Cleanup byte checks use the scanner hardlink-aware unique size. Restore compares canonicalized paths case-insensitively.
- Removed the in-memory `quarantine_entries` mutex; list/restore read the on-disk vault.
- Cargo uses sysinfo 0.37, winreg 0.56 and windows-sys 0.60. Put WinLibs x86_64 ahead of C:\MinGW on PATH.

## Handoff Notes for Codex
- `rust-toolchain.toml` pins `stable-x86_64-pc-windows-gnu`, `src-tauri/.cargo/config.toml` sets `linker = "x86_64-w64-mingw32-gcc"` + `link-self-contained=yes` + `CC/AR`, and `Cargo.toml` uses `crate-type = ["rlib"]` (removing mobile `cdylib` avoids the Windows PE 65,535 export ordinal limit). All 21 Rust unit tests pass (`cargo test`).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` now pass. The `drives.rs` `items_after_test_module` lint was fixed by moving `FixedDrive` / `fixed_drives()` above the test module.
- All `[Cursor]` Phase 0, Phase 1B desktop UI (`src/`), and marketing website (`web/`) builds pass `tsc --noEmit` + `vite build`.
- Cursor Phase 1B IPC now executes cleanup through `safety::cleanup::execute` and restores quarantine through `safety::cleanup::restore`. Heavy Tauri commands are marked `#[tauri::command(async)]` so a live `C:` scan does not freeze the native window.
- Native `cargo tauri dev` launched the real Unclog window, loaded live `C:` and `D:` drive stats with no Preview badge, completed a read-only `C:` scan, and opened Cleanup Dry Run Preview without deleting files.
- Scanner now walks known `rules.json` targets first with a hardlink-aware NT directory listing, overlaps drive telemetry with the walk, skips noisy Unknown Radar folders, caps radar walk budgets, and reports unreadable entries as skipped counts. `jwalk` 0.9 is the fallback walker.
