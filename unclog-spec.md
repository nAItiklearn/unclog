# Unclog: Complete Product & Engineering Spec (`SPEC.md`)

**Brand Name:** Unclog
**Tagline:** *"Unclog your C: drive in 10 seconds."*
**Category:** Native Windows AI Coding Agent Storage Cleaner, WSL2 Compactor & Safe `C:` Drive Relocator
**Tech Stack:** Rust + Tauri v2 + React / TypeScript + Tailwind CSS + SQLite (`rusqlite`) + `zstd`
**Pricing:**
- **Global:** $19 one time (1 PC) / $29 one time (2 PCs) | Founding Launch Offer: $14 (48 hours)
- **India:** ₹999 one time (1 PC) / ₹1,499 one time (2 PCs) | Founding Launch Offer: ₹799
- **Checkout / MoR:** Dodo Payments (clean global USD + India INR payouts)

---

## 1. Brand Identity & Core Positioning

- **The Problem:** Windows developer laptops get their `C:` drive choked by 20 to 60 GB of invisible AI coding agent data (`Claude Code`, `Cursor`, `Codex`, `OpenCode`, `Zed`, `Windsurf`, `Ollama`, `WSL2 ext4.vhdx`, `node_modules`, Cargo `target`). Developers do not know what is safe to delete versus what holds auth tokens or active chats, and Windows apps hardcode `C:` even when `D:` or `E:` sits half empty.
- **Positioning:** Never market Unclog as a generic "PC Optimizer" or CCleaner clone. Market it strictly as **the native Rust storage manager built for Windows devs running AI coding agents**.
- **Visual Direction:** Calm, dark, high contrast Windows 11 native look (matte charcoal canvas, subtle borders, crisp Green / Amber / Red safety pills, live `C:` and `D:` drive bars shrinking in real time).
- **Free vs Paid Funnel:**
  - **Free Scanner:** Scans all AI agents, WSL2 virtual disks, dev caches, and unknown heavy folders for free and shows the exact recoverable GB.
  - **Paid License ($19 one time):** Unlocks one click cleanup, zstd session quarantine with Undo, WSL2 compaction/move, safe `C:` to `D:`/`E:` relocation with health monitoring, and automatic signed `rules.json` updates.

---

## 2. Product Tabs & User Experience

1. **Tab 1: AI Agents**
   - Lists every installed AI coding tool (Claude Code, OpenAI Codex, Cursor, OpenCode, Zed, Windsurf, Gemini CLI / Antigravity, Ollama, LM Studio) with total footprint, session count, and Green/Amber/Red breakdown.
   - Includes **Auto Detected Apps** (Heuristic Heavy Folder Radar) and **+ Add Custom Folder** button.
2. **Tab 2: WSL2 & Dev Bloat**
   - Detects `ext4.vhdx` virtual disks (Ubuntu/Linux distros and Docker Desktop WSL data) with one click **Compact VHDX** and native **Move WSL2 to `D:`** (`wsl --manage <distro> --move`).
   - Scans `node_modules`, Cargo `target/`, `.venv`, pip/npm/pnpm/uv caches, and old installers across user project directories.
3. **Tab 3: `C:` Drive Relocator (Adapts Automatically on Single Drive Laptops)**
   - **If `D:` / `E:` (Fixed NTFS) exists:** Shows heavy relocatable targets with **Tier 1 Native Env Var Moves** first and **Tier 2 Safe Subfolder Junctions** second, plus a **Moved Items Registry** with one click **Restore to `C:`** and live **Junction Health Check**.
   - **If only `C:` exists (Single Drive Laptop):** Automatically switches to **"Compress Cold Data"** mode (in place `zstd` compression of 30+ day transcripts and cold archives for 70% to 85% space savings, plus external archive export without live junctions).
4. **Status Bar:** Live `rules.json` version, **Refresh Rules** button, **Undo / Quarantine** drawer (14 day compressed session history), and **Report Changed Path** link.

---

## 3. Self Healing 3 Layer Detection System

### Layer 1: Open Source, Ed25519 Signed Remote `rules.json` + Refresh Button
- Unclog ships with a bundled baseline `rules.json` inside the Rust binary AND hosts the live `rules.json` + `rules.json.sig` in a public GitHub repo (so the community can submit 3 line PRs whenever an AI tool changes paths).
- Clicking **Refresh Rules** (or an optional weekly silent check) downloads the latest manifest and verifies its **Ed25519 signature** using the public key baked into the Rust binary before applying it. Zero app rebuild or reinstall required.

### Layer 2: Auto Detected Apps Radar (Day 0 Coverage for Brand New Tools)
- During every scan, Rust checks the 4 standard Windows app data roots:
  1. `%USERPROFILE%\.*` (hidden dot folders)
  2. `%APPDATA%`
  3. `%LOCALAPPDATA%`
  4. `%USERPROFILE%\.local\share`
- Any folder **not in `rules.json`** that exceeds **250 MB** (or matches known signatures like `CachedData`, `GPUCache`, `logs`, `sessions`, `worktrees`, `models`, `*.jsonl`, `*.vscdb`, `*.gguf`) automatically appears under **Auto Detected Apps** in Review status. Users can inspect it, clear standard cache subfolders, or relocate it immediately.

### Layer 3: Manual "+ Add Custom Folder" Picker
- Lets power users point Unclog at any custom directory on `C:` to track, clean caches, or relocate safely.

---

## 4. Default `rules.json` Agent Manifest (Windows)

```json
{
  "schema_version": 2,
  "updated_at": "2026-12-21T00:00:00Z",
  "agents": [
    {
      "id": "claude-code",
      "name": "Claude Code",
      "process_match": [
        { "exe": "claude.exe" },
        { "exe": "node.exe", "cmdline_contains": ["claude", "@anthropic-ai/claude-code"] }
      ],
      "roots": ["%USERPROFILE%\\.claude"],
      "safe_paths": ["debug", "shell-snapshots", "todos"],
      "review_paths": ["projects", "file-history", "worktrees"],
      "protected_paths": [".credentials.json", "settings.json", "CLAUDE.md"],
      "native_relocation": { "env_var": "CLAUDE_CONFIG_DIR" },
      "relocatable_subfolders": ["projects", "file-history"]
    },
    {
      "id": "codex",
      "name": "OpenAI Codex CLI",
      "process_match": [
        { "exe": "codex.exe" },
        { "exe": "node.exe", "cmdline_contains": ["codex", "@openai/codex"] }
      ],
      "roots": ["%USERPROFILE%\\.codex"],
      "safe_paths": [".tmp", "logs_*.sqlite"],
      "review_paths": ["sessions", "archived_sessions", "worktrees"],
      "protected_paths": ["auth.json", "config.toml"],
      "relocatable_subfolders": ["sessions", "archived_sessions"]
    },
    {
      "id": "cursor",
      "name": "Cursor",
      "process_match": [{ "exe": "Cursor.exe" }],
      "roots": ["%APPDATA%\\Cursor", "%USERPROFILE%\\.cursor"],
      "safe_paths": ["CachedData", "Cache", "GPUCache", "logs", "Crashpad"],
      "review_paths": ["User\\workspaceStorage", "projects", "worktrees"],
      "protected_paths": ["User\\settings.json", "User\\keybindings.json", "mcp.json"],
      "relocatable_subfolders": ["User\\workspaceStorage", "CachedData"]
    },
    {
      "id": "opencode",
      "name": "OpenCode",
      "process_match": [{ "exe": "opencode.exe" }],
      "roots": ["%USERPROFILE%\\.local\\share\\opencode"],
      "safe_paths": ["log"],
      "review_paths": ["snapshot", "storage"],
      "protected_paths": ["auth.json", "config.json"],
      "relocatable_subfolders": ["snapshot", "storage"]
    },
    {
      "id": "zed",
      "name": "Zed",
      "process_match": [{ "exe": "Zed.exe" }],
      "roots": ["%LOCALAPPDATA%\\Zed"],
      "safe_paths": ["logs", "cache"],
      "review_paths": ["conversations", "db"],
      "protected_paths": ["settings.json", "keymap.json"],
      "relocatable_subfolders": ["conversations"]
    },
    {
      "id": "ollama",
      "name": "Ollama Local Models",
      "process_match": [{ "exe": "ollama.exe" }, { "exe": "ollama app.exe" }],
      "roots": ["%USERPROFILE%\\.ollama"],
      "safe_paths": ["logs"],
      "review_paths": ["models"],
      "protected_paths": ["id_ed25519"],
      "native_relocation": { "env_var": "OLLAMA_MODELS" },
      "relocatable_subfolders": ["models"]
    }
  ]
}
```

*(Also include Windsurf `%APPDATA%\Windsurf`, Gemini CLI / Antigravity `%USERPROFILE%\.gemini`, HuggingFace `%USERPROFILE%\.cache\huggingface` with `HF_HOME`, Cargo `%USERPROFILE%\.cargo` with `CARGO_HOME`, plus `npm`, `pnpm`, `pip`, `uv`, and WSL2 `ext4.vhdx` paths.)*

---

## 5. Session Scanner, Sorting & Two Mode Safe Cleanup Engine (Rust)

1. **Read Only Parallel Scan (`rayon` + `walkdir` with `follow_links(false)`):**
   - Uses Windows extended length paths (`\\?\C:\...`) so deep `node_modules` trees past 260 characters never error out.
   - **OneDrive Guard:** Inspects Windows file attributes (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` `0x00400000` and `FILE_ATTRIBUTE_OFFLINE` `0x00001000`) and skips cloud placeholders completely so scanning never triggers downloads onto `C:`.
2. **Fast Session Metadata Parsing:**
   - **JSONL transcripts:** Reads only the first and last 4 KB (instant even on 500 MB logs) to extract project root, title, and last active timestamp.
   - **SQLite databases:** Opens strictly read only (`SQLITE_OPEN_READ_ONLY`) and skips any DB with an active locked `-wal` / `-shm` sibling.
   - **Orphan Project Detection:** Checks whether the session's original project folder still exists on disk. Missing project + inactive >7 days = flagged **Safe (Orphaned)**.
   - **Git Worktree Safety:** Runs `git status --porcelain` and unpushed commit checks. Any dirty or unpushed worktree is automatically locked as **Protected**.
3. **3 Tier Classification:**
   - **Green (Safe, pre selected):** Regenerable caches (`CachedData`, `GPUCache`, `logs`, `.tmp`), orphaned project sessions, git ignored build folders (`node_modules`, Cargo `target`) idle >14 days.
   - **Amber (Review, unchecked by default):** Inactive sessions (>30 days, grouped by project), local AI model weights, clean idle worktrees.
   - **Red (Protected, never selectable):** Credentials, auth tokens, API keys, `.env`, `.ssh`, MCP configs, `CLAUDE.md`, settings, dirty worktrees, and any folder locked by a running process.
4. **Two Mode Safe Cleanup (Solves the Recycle Bin Paradox):**
   - **Mode A (Regenerable Green Caches):** Direct permanent delete via `\\?\` extended paths -> **frees real GB on `C:` immediately in real time**.
   - **Mode B (Amber User Sessions / Transcripts):** Packs into a **`zstd` compressed Quarantine archive** (`%LOCALAPPDATA%\Unclog\quarantine\`) logged in SQLite with a 14 day expiry -> **reclaims ~85% of bytes on `C:` immediately while staying 100% restorable in one click**, plus a **Purge Now** button.

---

## 6. Two Tier `C:` Drive Relocation Engine (Zero App Breakage)

### Tier 1: Native Relocation First (Zero Junctions!)
Whenever a tool officially supports moving its storage, Unclog uses the native mechanism:
- **WSL2 Distros:** `wsl --manage <distro> --move D:\UnclogData\WSL\<distro>` (plus one click `ext4.vhdx` compaction via `wsl --shutdown` + `Optimize-VHD` / `diskpart`).
- **Ollama:** Copy models to `D:\UnclogData\ollama` + set user env var `OLLAMA_MODELS`.
- **HuggingFace:** Set `HF_HOME`.
- **Cargo:** Set `CARGO_HOME`.
- **Claude Code:** Set `CLAUDE_CONFIG_DIR` (optional native mode).
- **npm / pip / uv:** Set official cache path configs; for `pnpm`, run `pnpm store prune` instead of copying hardlinks.

### Tier 2: Crash Safe Subfolder NTFS Junction State Machine
Used ONLY for isolated heavy data subfolders (NEVER whole app roots like `%APPDATA%\Cursor` or binary/updater folders):
1. **Preflight:** Verify target drive is `DRIVE_FIXED` + `NTFS` (`GetDriveTypeW`, `GetVolumeInformationW`), free space >= `1.2x` source size, BitLocker status checked (warn if `C:` is encrypted and `D:` is not), and folder is unlocked.
2. **Non Destructive Lock Test:** Check `sysinfo` process list + `process.cmd()` first, then perform an instant atomic rename test (`dir` -> `dir.unclog_locktest` -> `dir`). Only if Windows returns `Access Denied` / `SHARING_VIOLATION`, sample `.sqlite`/`.vscdb`/`.lock` files via Restart Manager (`rstrtmgr.dll`) to name the exact blocking PID and abort cleanly before touching any data.
3. **Stage Copy:** Copy to `D:\UnclogData\<agent_id>\<subfolder>` preserving timestamps and skipping symlink loops (`follow_links(false)`).
4. **Verify Integrity:** Verify file count and exact total byte size (plus spot hash check). Abort and clean staging on any mismatch.
5. **Atomic Backup Rename:** Rename original `C:` subfolder to `<subfolder>.unclog_bak`.
6. **Create NTFS Junction:** Call `junction::create(target_on_d, original_c_path)` (no Admin prompt required in user profile folders).
7. **Verify & Finalize:** Verify junction resolves cleanly back to `D:`, delete `.unclog_bak`, and log `(id, c_path, d_path, bytes, moved_at)` in SQLite.
- **Startup Junction Health Check:** Every time Unclog opens, it checks every logged junction; if an app update overwrote a junction with an empty folder, Unclog alerts the user and repairs the link to `D:` in one click.
- **One Click Restore to `C:`:** Reverses the exact 7 step state machine.

---

## 7. Detailed Cons, Adversarial Doubts & Exact Fixes (Mike's 10 Point Cross Examination)

Every single doubt raised during our adversarial review is documented here along with the permanent fix baked into Unclog:

| # | Adversarial Doubt / Con | Why the Doubt Is Real | Exact Technical / Product Fix in Unclog |
|---|---|---|---|
| **1** | **Single Drive Laptop Problem:** Half of modern dev laptops (ThinkPad, XPS, Surface, ZenBook) only have a `C:` drive, making `C:` -> `D:` relocation unusable. | Users with only `C:` will bounce if the headline tab looks broken or greyed out. | Cleanup, session triage, and WSL2 `ext4.vhdx` compaction work 100% on single drive laptops. When no `D:`/`E:` exists, Tab 3 automatically adapts into **"Compress Cold Data"** (in place `zstd` compression of 30+ day logs/sessions for 70% to 85% space savings + external archive export). |
| **2** | **The Recycle Bin Paradox:** Moving 32 GB to the `C:` Recycle Bin frees 0 bytes on `C:`, and Windows Recycle Bin caps (5% to 10%) or >260 char paths silently hard delete files. | Breaks both the instant `C:` storage drop demo and the Undo promise. | Two mode cleanup with `\\?\` extended paths: **Regenerable Green caches** delete directly (instant real GB freed on `C:`), while **Amber user sessions** compress into a local **`zstd` Quarantine** (~85% space freed immediately on `C:` + 100% 1 click restore for 14 days). |
| **3** | **App Auto Updaters Breaking NTFS Junctions:** Relocating whole roots like `%APPDATA%\Cursor` or `%USERPROFILE%\.claude` causes cross volume rename errors (`EXDEV`) or wiped junctions on updates. | Electron/Squirrel updaters assume atomic same volume renames and overwrite root directories. | **Never junction whole app roots.** Use **Tier 1 Native Env Vars** (`OLLAMA_MODELS`, `CARGO_HOME`, `HF_HOME`, `CLAUDE_CONFIG_DIR`, `wsl --manage --move`) first. Use **Tier 2 Junctions** strictly on isolated data subfolders + run a **Startup Junction Health Check** to auto detect and repair any updater override. |
| **4** | **Blind to WSL2 (`ext4.vhdx`):** Half of Windows AI devs run Claude Code, Codex, Docker, and Rust inside WSL2, where 30 to 60 GB is trapped in `ext4.vhdx` and does not shrink when Linux files are deleted. | Scanning only Windows paths misses the biggest `C:` drive hog on dev machines. | Built in **WSL2 Module** scans all `ext4.vhdx` disks, offers 1 click **Compact VHDX** (`wsl --shutdown` + `Optimize-VHD` / `diskpart`), and 1 click native **Move WSL2 to `D:`** (`wsl --manage <distro> --move`). |
| **5** | **Restart Manager & `node.exe` Landmine:** Killing `node.exe` kills every Next.js/Vite dev server, and `RmRegisterResources` does not accept directory paths (hangs on 80,000 files). | Matching generic `node.exe` wrecks active work, and passing directories fails Windows API limits. | Match `node.exe` **only by inspecting `process.cmd()`** for `claude` / `codex` strings. For folder locks, run an instant non destructive **rename test** first; only if Access Denied, pass targeted lock files (`.sqlite`, `.vscdb`, `.lock`) to Restart Manager to identify the exact PID and abort safely. |
| **6** | **OneDrive Files On Demand, pnpm Hardlinks & BitLocker:** Naive scans trigger OneDrive cloud downloads onto `C:`; naive copies explode pnpm hardlinks 10x; moving chat logs from encrypted `C:` to unencrypted `D:` leaks data. | Real Windows filesystem traps that can make `C:` fuller or compromise security. | Skip `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` & `OFFLINE` files. Use `follow_links(false)` and call `pnpm store prune` instead of copying hardlink stores. Query BitLocker status (`Win32_EncryptableVolume`) and warn clearly before moving private transcripts to an unencrypted `D:` drive (defaulting to caches/models only). |
| **7** | **Windows SmartScreen & AV Ransomware Flag:** An unsigned indie `.exe` touching AppData, processes, and NTFS junctions triggers the blue SmartScreen block. | Devs hesitate to click "Run anyway" on an unknown binary touching their IDE folders. | Do not buy a $400/yr EV cert upfront. Ship the scanner core transparent/open source with GitHub Releases + Winget for Day 1 trust, then activate **Microsoft Azure Trusted Signing (~$9.99/mo)** as soon as the first 3 sales land. |
| **8** | **One Corrupted Workspace = Public Death on Reddit (During 12th Grade Exams):** Rushing a 48 hour raw junction mover onto Reddit risks catastrophic bug reports while Naitik is taking exams. | Storage utilities live and die by trust; one lost Cursor workspace triggers chargebacks and Reddit backlash. | **Strict Phased Rollout:** Launch **v0.1 Free Beta** first (Read Only Scanner + Regenerable Cache Cleaner + Native Env Var & WSL2 Mover, zero risky junctions) to 50+ Windows devs. Only unlock **v1.0 Paid ($19)** with subfolder junctions after real world battle testing. |
| **9** | **Why Pay $19 When Free Tools (`WizTree`, `npkill`, `mklink`) Exist?** Developers think they can script it themselves for free. | Hardest audience to monetize if the value looks like a single CLI wrapper. | Same reason Mac devs happily buy **FileOS**, **AgentTidy**, and **Wipecraft** despite `du` and `rm -rf` being free for 25 years. Devs paying $20 to $200/mo for Claude and Cursor gladly pay **$19 once** to reclaim 35 GB across 8 tools + WSL2 in 10 seconds with zero Googling and full safety checks. |
| **10** | **Maintenance Treadmill & Weak Retention:** Disk cleanup is occasional, and AI tools change paths constantly, creating ongoing support burden for a one time $19 fee. | Solo dev updating paths forever for past buyers does not scale if closed source. | Open source `rules.json` on GitHub so the community submits 3 line PRs when tools move folders (published via signed pipeline). And ₹50k/month only requires ~26 sales/month at $19 via steady X + Reddit demos, not SaaS daily retention. |

---

## 8. Repository Structure (`unclog/`)

```text
unclog/
  SPEC.md                         # This blueprint
  rules/
    rules.json                    # Open source manifest (bundled + hosted)
    rules.json.sig                # Ed25519 signature
  src/                            # React + TypeScript + Tailwind UI
    components/
      DriveHeader.tsx             # Live C: / D: / E: storage bars
      AgentScannerTab.tsx         # AI Agents + Auto Detected Radar + 3 tier pills
      WslDevTab.tsx               # WSL2 VHDX compactor/mover + dev caches
      RelocatorTab.tsx            # Tier 1 Native + Tier 2 Junctions (or Cold Compress on single drive)
      QuarantineDrawer.tsx        # 14 day zstd Undo drawer
      RulesStatusBar.tsx          # Refresh Rules + Report Path
  src-tauri/
    src/
      main.rs
      scanner/
        manifest.rs               # Bundled + Ed25519 signed remote rules.json loader
        sessions.rs               # Fast JSONL/SQLite metadata + orphan + git worktree checks
        heuristics.rs             # Auto Detected Heavy Folder Radar (>250 MB)
        wsl.rs                    # ext4.vhdx detection, compact, and wsl --move
      safety/
        locks.rs                  # sysinfo cmdline matcher + rename lock test + Restart Manager
        onedrive.rs               # FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS / OFFLINE filter
        bitlocker.rs              # Volume encryption status checker
        cleanup.rs                # Extended-path direct delete + zstd 14 day Quarantine + SQLite Undo
      relocator/
        native.rs                 # Env var movers (OLLAMA_MODELS, CARGO_HOME, HF_HOME, etc.)
        ntfs.rs                   # Fixed NTFS check, 1.2x free space, junction::create, health check
        state_machine.rs          # Crash safe 7 step copy/verify/rename/junction/restore
```

---

## 9. Coding Agent Workflow: Cursor Premium + Codex (GPT Plus)

Drop this file into your repo root as `SPEC.md` so both agents follow the exact same architecture:
- **Cursor Premium (Main Driver):** Use Cursor to scaffold Tauri v2 + React + Tailwind, build the dark native Windows 11 UI components, wire Tauri IPC commands (`#[tauri::command]`), and iterate fast visually across Rust and TypeScript.
- **Codex on GPT Plus (Deep Rust Systems Engineer):** Assign Codex the isolated, zero margin for error Rust modules with full unit tests on temp directories:
  1. `safety/locks.rs` (cmdline process filtering + atomic rename lock test + Restart Manager)
  2. `safety/cleanup.rs` (`\\?\` extended path delete + `zstd` Quarantine + SQLite Undo)
  3. `relocator/state_machine.rs` (7 step atomic NTFS junction move + restore + health check)
  4. `scanner/manifest.rs` (Ed25519 signature verification + remote refresh)

---

## 10. Phased Build & Launch Plan

- **Phase 1: v0.1 Free Beta (Tonight + Tomorrow, 10 to 12 hours total)**
  1. Scaffold Tauri v2 + React + Tailwind + dark Windows 11 UI.
  2. Build `manifest.rs`, `sessions.rs`, `heuristics.rs`, `onedrive.rs`, and `wsl.rs` scanner.
  3. Build `locks.rs` + `cleanup.rs` (Direct clean for Green caches + `zstd` Quarantine for Amber sessions).
  4. Build Tier 1 Native Relocator (`OLLAMA_MODELS`, `CARGO_HOME`, `HF_HOME`, `wsl --manage --move`, VHDX compact).
  5. Test on Naitik's own laptop first, record the real 20 second before/after `C:` drive demo, and release **Unclog v0.1 Free Beta** on X (`@Naitik59974`) and Reddit (`r/ClaudeAI`, `r/cursor`, `r/Windows11`, `r/LocalLLaMA`).
- **Phase 2: v1.0 Paid Launch ($19 / ₹999 India via Dodo Payments)**
  1. Once 50+ Windows devs validate v0.1 with zero data issues, ship **Tier 2 Subfolder NTFS Junctions + Startup Health Check** and **Signed Remote `rules.json` Auto Refresh**.
  2. Turn on Dodo Payments ($14 / ₹799 48 hour founding launch offer -> $19 / ₹999 regular).
  3. Activate **Azure Trusted Signing ($9.99/mo)** right after the first 3 sales to remove SmartScreen warnings permanently.
