# Unclog Next Version Spec: The Native Windows AI Coding Command Center

**Product Positioning:** Stop selling a twice a year disk cleaner. Unclog evolves into a fast, native Windows system tray command center (Rust + Tauri v2 + OpenCode dark UI) built for developers running **Cursor, OpenAI Codex, Claude Code, Windsurf, OpenCode, VS Code / GitHub Copilot, and Gemini CLI / Antigravity**.

**Pricing Model:** Completely free. Every feature below is unlocked for every user. Fully local. Fully open source (MIT). No paywalls, Pro tiers, license keys, payment code, accounts, telemetry, or cloud uploads. Unclog never sends code, sessions, files, or any other data over the internet. External links open only when the user chooses.

**Core Engineering Principles (Non Negotiable):**
1. **100% Local & Offline First:** Zero cloud uploads of code, transcripts, or keys. Zero MITM network proxies.
2. **Zero Admin / Zero UAC for Daily Features:** No kernel drivers, no Windows ETW hooks, no sketchy system tampering.
3. **Zero Silent Destructive Writes:** Every file mutation, sync, cleanup, or merge previews a clear diff first and keeps an atomic backup or rollback path.
4. **D: Drive & Windows Native Discipline:** `\\?\` extended path handling, OneDrive placeholder protection, `follow_links(false)` directory walks, strict `process.cmd()` matching, and zero `unwrap()` panics in production Rust.

---

## Supported AI Coding Tools Matrix

Every next version feature is designed to work cleanly across the tools Windows developers actually juggle:

| AI Coding Tool | Rules & Ignore Files | MCP / Tool Configs | Local Session / Log Sources |
| :--- | :--- | :--- | :--- |
| **Cursor** | `.cursor/rules/*.mdc`, `.cursorignore`, `AGENTS.md` | `%USERPROFILE%\.cursor\mcp.json`, `.cursor\mcp.json` | `%APPDATA%\Cursor\User\workspaceStorage\*\state.vscdb` |
| **OpenAI Codex** | `AGENTS.md`, `%USERPROFILE%\.codex\AGENTS.md` | `%USERPROFILE%\.codex\config.toml` | `%USERPROFILE%\.codex\sessions\**\*.jsonl` |
| **Claude Code** | `CLAUDE.md`, `.claudeignore`, `%USERPROFILE%\.claude\CLAUDE.md` | `%USERPROFILE%\.claude.json`, `.mcp.json` | `%USERPROFILE%\.claude\projects\**\*.jsonl` |
| **Windsurf** | `.windsurfrules`, `.windsurf\rules\*` | `%USERPROFILE%\.codeium\windsurf\mcp_config.json` | `%APPDATA%\Windsurf\User\workspaceStorage\*` |
| **OpenCode** | `AGENTS.md`, `opencode.json` | `opencode.json`, `%USERPROFILE%\.config\opencode\opencode.json` | `%LOCALAPPDATA%\opencode\` / local SQLite & JSON logs |
| **VS Code / Copilot** | `.github\copilot-instructions.md`, `.vscode\settings.json` | `.vscode\mcp.json`, `%APPDATA%\Code\User\mcp.json` | `%APPDATA%\Code\User\workspaceStorage\*` |
| **Gemini CLI / Antigravity** | `GEMINI.md`, `.geminiignore` | `%USERPROFILE%\.gemini\settings.json` | `%USERPROFILE%\.gemini\tmp\*\chats\*.json` |

*(All tool paths are stored in the open source `rules/rules.json` registry so new tools or moved paths can be updated without shipping a full binary rebuild.)*

---

## The 8 Zero Con Features

### Feature 1: Hidden Token Tax X Ray (MCP & Context Inspector)
**Plain English Value:** Leaving 5 or 6 MCP servers and oversized rules files turned on silently injects 15,000 to 40,000 tokens into EVERY single prompt before you even type hello, quietly draining 20% to 40% of your 5 hour limit. Unclog measures that hidden tax locally and lets you switch lean profiles in 1 click.

**How It Works (Rust + Tauri):**
- Local Rust tokenizer (`tiktoken-rs` or fast BPE approximation with zero network calls) inspects:
  - Every enabled MCP server's tool definitions and config size across Cursor, Codex, Claude Code, Windsurf, OpenCode, VS Code, and Gemini CLI.
  - Project rules files (`AGENTS.md`, `CLAUDE.md`, `.cursor/rules/*.mdc`, `GEMINI.md`, `.github/copilot-instructions.md`).
  - Missing ignore patterns (`target/`, `node_modules/`, `dist/`, `.next/`, `*.lock`) that cause agents to index junk.
- Displays a crisp **Silent Tax Per Prompt** breakdown (tokens + % of typical context window).
- **1 Click MCP Profiles:** Save named profiles (e.g., `Lean Coding`, `Backend + DB`, `Research`) and toggle heavy MCP servers cleanly across tools.

**Cons Eliminated & Zero Con Guardrails:**
- *Con eliminated:* Never corrupts hand edited JSON/TOML configs. Uses format preserving parsers (`toml_edit`, atomic write + `.bak` backup before every toggle).
- *Con eliminated:* Never spawns live MCP servers without user action; estimates from cached schemas and config declarations first, with optional manual refresh.

---

### Feature 2: 5 Hour Quota Burn Radar & Runaway Loop Alert
**Plain English Value:** Shows how fast you are burning through your 5 hour Codex, Claude Code, or Cursor limits and fires a native Windows toast notification the second an agent gets stuck retrying the same failing build or tool call in a loop while you are in another window.

**How It Works (Rust + Tauri):**
- Read only tailing of local session JSONL and SQLite logs across Codex, Claude Code, OpenCode, and Cursor.
- Computes rolling 5 hour token velocity and message frequency (e.g., *"High burn: 185k tokens in last 40 mins"*).
- **Runaway Loop Detector:** Flags when an agent invokes the same failing command/tool or hits the same error signature 4+ times within 3 minutes and pushes a non intrusive native Windows notification with a button to focus that window.
- **Silent Token Killer Scan:** Flags oversized lockfiles, giant log files, or missing `.cursorignore` / `.claudeignore` inside the active repo with 1 click fixes.

**Cons Eliminated & Zero Con Guardrails:**
- *Con eliminated:* Zero TLS/HTTPS MITM proxy (never breaks SSL, VPNs, corporate networks, or terms of service). 100% passive local log reading.
- *Con eliminated:* Clearly labels token/velocity numbers from local logs as measured local telemetry rather than guessing hidden server side subscription billing math.
- *Con eliminated:* Uses lightweight mtime polling (every 5 to 10 seconds when active, paused when idle) so CPU usage stays under 0.5%.

---

### Feature 3: 2 Second Cross Agent Handoff & Unified Session Search
**Plain English Value:** The exact second Codex or Claude Code hits its 5 hour limit (or stalls), press one global hotkey in Unclog. In 2 seconds it copies a razor tight, under 1,500 token Handoff Brief to your clipboard so Cursor (or any other agent) picks up seamlessly without wasting fresh quota re explaining the last two hours.

**How It Works (Rust + Tauri):**
- **Copy Handoff Brief (1 Click / Global Hotkey):**
  1. Reads the latest active session transcript from the source agent (Codex, Claude Code, Cursor, OpenCode, Gemini CLI).
  2. Runs local `git status --short`, `git diff --stat`, and extracts recently modified files + the latest compiler/test error output.
  3. Passes everything through the **Secret Scrubbing Engine (Feature 7)** so zero API keys ever enter the clipboard.
  4. Formats a clean, structured Markdown Handoff Brief (Goal, Completed Changes, Files Touched, Last Error / Blocker, Exact Next Step) capped at a configurable token budget (default 1,500 tokens) and copies it straight to the clipboard.
- **Unified Local Session Search (SQLite FTS5):**
  - Indexes local transcripts from all supported agents into a single local SQLite FTS5 database on `D:` (or user chosen drive).
  - Global shortcut lets you search any error message, function name, or fix across every AI tool instantly and export clean Markdown.

**Cons Eliminated & Zero Con Guardrails:**
- *Con eliminated:* Schema resilient parsers with graceful fallback: if one agent changes its internal DB format in an update, Unclog falls back cleanly to `git diff` + modified files + terminal error extraction and flags that parser for a `rules.json` update instead of crashing.
- *Con eliminated:* Automatic secret scrubbing guarantees you never accidentally paste a live token from one agent into another.

---

### Feature 4: Agent Time Machine (Source Only BLAKE3 Safety Net)
**Plain English Value:** Built in IDE checkpoints miss destructive terminal commands (`rm`, bad scripts) and multi agent edits across Cursor + Codex + Claude Code. Agent Time Machine silently keeps ultra fast local source snapshots so you can inspect a side by side diff and restore any file or folder in 1 click without touching Git.

**How It Works (Rust + Tauri):**
- Watches ONLY tracked project source directories configured by the user.
- Strictly respects `.gitignore` and hard ignores `target/`, `node_modules/`, `.git/`, `dist/`, `build/`, `.venv/`, binaries, and any file over 2 MB.
- Content addressed storage using **BLAKE3** hashing in Rust (deduplicated, microsecond hashing, hard capped at a configurable rolling size like 500 MB per repo, stored on `D:` or user chosen drive).
- Groups snapshots into clean timeline checkpoints (e.g., *"Before Codex burst: 11 files changed"*), with side by side diff view and 1 click selective file or folder restore.

**Cons Eliminated & Zero Con Guardrails:**
- *Con eliminated:* Zero CPU or disk I/O spikes during `cargo build` or `npm install` because build folders and files >2 MB are excluded at the watcher filter level before hashing.
- *Con eliminated:* Zero Git history pollution (never creates messy WIP commits or touches `.git/`).
- *Con eliminated:* Hard storage cap (default 500 MB) automatically prunes oldest snapshots so Time Machine itself never bloats the user's drive.

---

### Feature 5: Parallel Agent Worktree Studio
**Plain English Value:** Running Cursor and Codex (or Claude Code) in the exact same folder causes them to overwrite each other's edits and fight over `Cargo.toml` or `package.json`. Instead of a flaky watcher that warns you *after* a file is wrecked, Worktree Studio spins up isolated Git worktrees in 1 click, copies your `.env` files automatically, and merges back cleanly when done.

**How It Works (Rust + Tauri + Git CLI):**
- **1 Click New Parallel Workspace:**
  1. Creates a clean Git worktree on a dedicated branch (e.g., `D:\unclog-worktrees\codex-scanner`) via `git worktree add`.
  2. Automatically copies your gitignored local files (`.env`, `.env.local`, local secrets/configs you approve) and synced rules into the new worktree (solving the #1 reason devs hate manual `git worktree`).
  3. Launches your chosen tool (Cursor, Codex terminal, Claude Code, VS Code, Windsurf, OpenCode) directly inside that worktree.
- **Live Worktree Strip:** Shows every active worktree's branch, dirty file count, ahead/behind commits, and **1 Click Merge Back & Clean Up** (with diff review) or **Discard**.
- **Zero Admin Overlap Warning:** Uses local session logs (zero kernel tracing, zero Admin rights) to warn if two active agent sessions are pointed at the exact same folder, offering a 1 click *"Move to Worktree"* button.

**Cons Eliminated & Zero Con Guardrails:**
- *Con eliminated:* Killed raw Windows `ReadDirectoryChangesW` collision watching (which cannot identify the writing PID without Admin ETW tracing and spams false alarms from autosave/rust analyzer). Worktrees eliminate collisions at the root with zero false positives and zero UAC prompts.
- *Con eliminated:* Never auto merges with conflicts; if Git reports a merge conflict, opens the exact conflicting files cleanly for manual resolution and preserves the worktree untouched until resolved.

---

### Feature 6: Unified Rules, Skills & Ignore Sync
**Plain English Value:** Stop maintaining 5 separate copies of your coding rules (`AGENTS.md`, `CLAUDE.md`, `.cursor/rules/*.mdc`, `GEMINI.md`, `.windsurfrules`) and ignore files (`.cursorignore`, `.claudeignore`, `.geminiignore`) that constantly drift out of sync. Write once, sync everywhere safely.

**How It Works (Rust + Tauri):**
- Designates one canonical master file per repo (default `AGENTS.md`, plus master `.aiignore`).
- Generates or updates target files for every enabled tool in that repo using clearly delimited managed blocks:
  `<!-- UNCLOG:BEGIN MANAGED RULES --> ... <!-- UNCLOG:END MANAGED RULES -->`
- Preserves Cursor `.mdc` YAML frontmatter (`globs`, `alwaysApply`) and any custom user text outside the managed block.
- **Always shows a clear Diff Preview** before applying changes.
- **Clean Team Repo Mode:** Optional 1 click toggle adds generated tool specific copies to `.git/info/exclude` so teammates who only use one editor never see extra untracked files in `git status`.

**Cons Eliminated & Zero Con Guardrails:**
- *Con eliminated:* Strictly **one way sync** (master -> targets) triggered manually with Diff Preview. Never runs silent two way auto sync that overwrites your latest edit.
- *Con eliminated:* Never destroys Cursor `.mdc` glob frontmatter or custom tool overrides.

---

### Feature 7: Secret & Key Leak Shield Across All AI Configs
**Plain English Value:** AI developers scatter API keys across 6 different MCP JSON/TOML files, `.env` files, and chat handoffs. Unclog scans all local AI tool configs and uncommitted Git diffs for exposed live secrets BEFORE they get pushed to GitHub or pasted into another AI tool.

**How It Works (Rust + Tauri):**
- **Strict Provider Pattern Engine:** Detects real known key prefixes and structures (`sk-proj-`, `sk-ant-`, `ghp_`, `github_pat_`, `AKIA`, `sk_live_`, `re_`, `sbp_`, `fc-`, `AIza`, private key headers) instead of noisy generic entropy checks.
- **3 Scan Surfaces (Read Only by Default):**
  1. All installed AI MCP configs (`mcp.json`, `config.toml`, `.claude.json`, `opencode.json`, `settings.json`).
  2. Project rules files and `.env` files tracked in Git by mistake.
  3. Uncommitted Git diffs (pre push check).
- **Automatic Handoff Scrubbing:** Automatically redacts detected keys into `[REDACTED_OPENAI_KEY]` inside every 2 Second Cross Agent Handoff Brief (Feature 3).
- **Safe Remediation:** Offers 1 click env var migration ONLY for tools verified to support `${VAR}` interpolation (always saving an atomic backup first). For tools that do not support env interpolation, shows exact file/line with safe masking and rotation guidance.

**Cons Eliminated & Zero Con Guardrails:**
- *Con eliminated:* Near zero false positives (no flagging random UUIDs, git SHAs, or test hashes).
- *Con eliminated:* Never blindly rewrites MCP configs with `${VAR}` syntax on tools that pass literal strings and break the MCP server.

---

### Feature 8: Disk Reclaim & Native NTFS LZX Compression (v0.1 Engine Upgraded)
**Plain English Value:** Keeps 100% of the Windows storage engine already built in v0.1, upgraded with Windows native NTFS LZX compression so you can shrink massive Rust `target/` and Python `.venv/` folders by 50% to 70% in place with zero wait time.

**What It Includes:**
- **AI Cache Cleaner & Day 0 Unknown Bloat Radar (>250 MB):** Direct delete for regenerable Green caches (hardlink aware) + 14 day `zstd` compressed Quarantine with 1 click Undo and automatic expiry purge.
- **WSL2 Virtual Disk & RAM Manager:** Live `vmmemWSL` RAM readout, 1 click `ext4.vhdx` compaction and move to `D:`, plus a clean visual `.wslconfig` editor (`memory`, `processors`, `autoMemoryReclaim`, `sparseVhd`) so devs never hand edit hidden config files.
- **Tier 1 Native Env Var Relocator:** Safe move of `OLLAMA_MODELS`, `CARGO_HOME`, `HF_HOME`, and `CLAUDE_CONFIG_DIR` to `D:` with rollback copy confirmation (zero broken auto updaters, zero full AppData junctions).
- **Native NTFS LZX Compression (`compact /c /s /exe:lzx`):** Shrinks cold `target/` and `.venv/` folders in place at the Windows filesystem level. Windows decompresses files transparently on read with zero thaw delay and zero IDE errors.

---

## Implementation Order (All Features Unlocked)

Implement and verify every feature in this order. Previously later-release items ship in the same free local app:

1. **Secret & Key Leak Shield** across all AI configs
2. **Hidden Token Tax X Ray** and MCP profiles
3. **Cross Agent Handoff** and unified local session search
4. **5 Hour Quota Burn Radar** and runaway loop alerts
5. **Agent Time Machine** snapshots and restore
6. **Parallel Agent Worktree Studio**
7. **Unified Rules, Skills & Ignore Sync**
8. **Disk Reclaim upgrades**, WSL2 manager, drive relocation, and native NTFS LZX compression

Do not start a website as part of this work.

---

## Security Checklist
- [ ] Zero telemetry; diagnostic log export automatically redacts `%USERNAME%`, machine names, and any provider key prefixes.
- [ ] Every destructive Rust operation (delete, quarantine, restore, env move, worktree discard, config toggle, compression) requires explicit user confirmation after preview.
- [ ] Rules stay in the bundled local `rules/rules.json`. Unclog does not download remote rules or send data over the internet.
- [ ] `cargo clippy --all-targets -- -D warnings` + `cargo test` pass.
