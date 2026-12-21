# Unclog

Unclog is a native Windows storage cleaner for AI coding agents. It scans `C:` for Claude Code, Cursor, Codex, OpenCode, WSL2 `ext4.vhdx` disks, and other developer caches, then helps reclaim space with dry-run previews, safe cache cleanup, 14-day quarantine undo, and `C:` to `D:` relocation.

## v0.1 Free Beta

- Read-only scan of known AI agent folders and unknown heavy folders
- Green / amber / red safety tiers
- Dry-run cleanup preview
- WSL2 VHDX compact and move planning
- Local-only operation, no telemetry

## Develop

Requirements: Windows, Node.js, Rust GNU toolchain, WinLibs `x86_64-w64-mingw32-gcc`.

```powershell
npm install
npm run tauri dev
```

Keep build output on `D:` (`src-tauri/target`).

## License

Source for the Unclog v0.1 free beta.
