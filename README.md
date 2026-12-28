# Unclog

Unclog is a native Windows desktop app for developers who run AI coding agents. It is **completely free**, every feature is unlocked, it runs **fully local**, and it is **fully open source** under the MIT License.

It scans `C:` for Claude Code, Cursor, Codex, OpenCode, Windsurf, VS Code, Gemini CLI / Antigravity, WSL2 `ext4.vhdx` disks, and other developer caches. It helps reclaim space with dry-run previews, safe cache cleanup, 14-day quarantine undo, and `C:` to `D:` relocation. Later tabs cover secret scanning, token tax, session handoff, quota radar, snapshots, worktrees, rules sync, and NTFS LZX compression.

Unclog never uploads code, sessions, files, configs, or any other user data. External links open only when you choose to open them.

## Features

- Read-only scan of known AI agent folders and unknown heavy folders
- Green / amber / red safety tiers
- Dry-run cleanup preview, quarantine, and undo
- WSL2 VHDX compact and move planning
- Secret and key leak shield
- Hidden token tax X-ray and MCP profiles
- Cross-agent handoff and local session search
- 5-hour quota burn radar
- Agent time machine snapshots
- Parallel git worktrees
- Unified rules, skills, and ignore sync
- Native NTFS LZX compression

## Develop

Requirements: Windows, Node.js, Rust GNU toolchain, WinLibs `x86_64-w64-mingw32-gcc`.

```powershell
npm install
npm run tauri dev
```

Keep build output on `D:` (`src-tauri/target`).

## License

MIT. See [LICENSE](LICENSE).
