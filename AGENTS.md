# AGENTS.md: Unclog Multi-Agent Engineering Contract

You are building **Unclog** for Naitik (`https://github.com/nAItiklearn/unclog`), a native Windows AI coding agent storage cleaner, WSL2 `ext4.vhdx` compactor/mover, and safe `C:` to `D:` drive relocator built with **Rust + Tauri v2 + React + TypeScript + Tailwind CSS**.

**Single Source of Truth:** Read `unclog-spec.md` in the repo root before writing any code.

---

## 1. Hard Storage & Environment Rules (`D:` Drive Only)
- **ALL project files, temp test folders, build caches, and artifacts MUST stay on `D:` drive.**
- Never create scratch folders, test fixtures, or `target/` output on `C:` or inside `OneDrive`.
- Use `std::env::temp_dir()` only when overridden or use a local ignored folder inside the repo on `D:` (e.g., `.test-tmp/`, listed in `.gitignore`).
- Keep `CARGO_TARGET_DIR` inside the `D:` project (default `src-tauri/target` on `D:`).

---

## 2. Mandatory Skills to Load & Apply
Your local skill libraries are at `%USERPROFILE%\.codex\skills\` and `%USERPROFILE%\.agents\skills\`. Load and follow the relevant skill before coding each area:

- **For Rust / Systems / Backend (Codex):**
  - `rust-patterns`: idiomatic Rust, zero `unwrap()` in production code, explicit `thiserror` / `anyhow` error handling.
  - `tdd-workflow`: write unit and integration tests for every scanner, lock detector, cleaner, and relocator module before marking complete.
  - `security-review`: audit every file deletion, path join, shell/PowerShell invocation, and environment variable mutation.
  - `verification-loop` & `review-agent`: run full checks and self-review every diff before checking off a task.
- **For Frontend / Tauri UI (Cursor):**
  - `design-taste-frontend`: crisp, restrained, native desktop utility design (zero generic AI gradients, clean typography, fast visual hierarchy).
  - `react-patterns`, `typescript-patterns`, `frontend-patterns`, `vite-patterns`: strict TypeScript (zero `any`), clean state management, fast Vite builds.
  - `verification-loop`: verify TypeScript compile, Vite build, and Tauri IPC types match `src-tauri/src/types.rs`.
- **For Both Agents:**
  - `project-workflow`: work in small, focused increments, update `TASKS.md` after each finished item, and commit cleanly.

---

## 3. Strict Folder Ownership (Zero Merge Conflicts)
- **Cursor owns:**
  - `src/` (React, TypeScript, Tailwind UI)
  - `index.html`, `package.json`, `tsconfig.json`, `vite.config.ts`, `tailwind.config.*`
  - `src-tauri/src/main.rs` and `src-tauri/src/lib.rs` (Tauri v2 command registration & IPC wiring)
 - New desktop modules wired through `lib.rs`: `registry.rs`, `parseconf.rs`, `tokenizer.rs`, `mcpapply.rs`, `wslconfig.rs`, `coldcompress.rs`, `broadcast.rs`
  - `src-tauri/tauri.conf.json`
  - `rules/rules.json`
- **Codex owns:**
  - `src-tauri/src/scanner/` (disk scanner, AI tool detection, Day 0 unknown bloat radar, OneDrive/reparse point guards)
  - `src-tauri/src/safety/` (process lock check via `process.cmd()` + rename test + Restart Manager, BitLocker check, path canonicalization, `\\?\` extended path helpers)
  - `src-tauri/src/relocator/` (Tier 1 native env var relocator, WSL2 `ext4.vhdx` detection/compaction/move, dry-run planner, rollback journal)
  - `src-tauri/src/cleaner/` (Green direct delete, Amber `zstd` 14-day Quarantine + Undo, `pnpm store prune`)
  - All Rust unit and integration tests (`#[cfg(test)]` and `src-tauri/tests/`).
- **Shared Contract (`src-tauri/src/types.rs`):**
  - Cursor creates `src-tauri/src/types.rs` first with all `#[derive(Serialize, Deserialize, Debug, Clone)]` structs.
  - Never rename or break existing struct fields without noting it under `Handoff Notes` in `TASKS.md`.
  - If Codex needs a new crate in `src-tauri/Cargo.toml`, Codex may add dependencies only and leave Tauri config untouched.

---

## 4. Zero-Slop Quality & Security Bar
Before checking off ANY task in `TASKS.md`, the agent MUST verify:
1. **Rust:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` all pass with zero warnings.
2. **Frontend:** `npx tsc --noEmit` and `npm run build` pass with zero errors.
3. **Filesystem Safety (Non-Negotiable):**
   - Never delete or move any path outside canonicalized, explicitly matched targets or user-approved custom folders.
   - Skip OneDrive cloud placeholders (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` / `FILE_ATTRIBUTE_OFFLINE`).
   - Always use `follow_links(false)` when traversing directories to avoid junction/symlink loops and hardlink double-counting.
   - Never kill generic `node.exe` processes; match strictly by `process.cmd()`.
   - Never junction whole app roots (`%APPDATA%\Cursor`, `%USERPROFILE%\.claude`); Phase 1 uses Tier 1 native env vars and WSL2 moves only.
   - Never pass unescaped user paths into PowerShell or `cmd`; always pass arguments as arrays via `std::process::Command::args(...)`.
4. **Fully Free, Local, and Open Source:**
   - Unclog is completely free. Every feature is unlocked. There are no paywalls, Pro tiers, license keys, payment flows, accounts, telemetry, or cloud uploads.
   - Never send code, sessions, files, configs, or any other user data over the internet. Open an external link only when the user chooses to.
   - Keep `LicenseTier` as `Free` so the IPC contract stays stable while the product remains unlocked.

---

## 5. Clean GitHub Rules (`https://github.com/nAItiklearn/unclog`)
- Push **ONLY** necessary source files: `src/`, `src-tauri/src/`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `src-tauri/icons/`, `rules/rules.json`, `package.json`, `package-lock.json` (or `pnpm-lock.yaml`), config files, `README.md`, `AGENTS.md`, `TASKS.md`, `LICENSE`, `unclog-spec.md`, and `unclog-next-version-spec.md`.
- **NEVER commit:** `target/`, `node_modules/`, `dist/`, `.env`, `.env.*`, `*.key`, `*.pem`, `*.sqlite`, `*.log`, `.test-tmp/`, OS junk (`Thumbs.db`, `.DS_Store`), or personal paths/API keys.
- Verify `git status` and `git diff --cached` before every commit.
