export type Tier = "green" | "amber" | "red";

export interface AgentToggleItem {
  id: string;
  name: string;
  shortLabel: string;
  gb: number;
  windowsPath: string;
  tier: Tier;
  method: string;
  defaultEnabled: boolean;
  calloutSide: "left" | "right";
}

export const HERO_TOOLS: AgentToggleItem[] = [
  {
    id: "cursor",
    name: "Cursor",
    shortLabel: "CURSOR",
    gb: 6.4,
    windowsPath: "%APPDATA%\\Cursor\\CachedData",
    tier: "green",
    method: "Direct delete via \\\\?\\ path",
    defaultEnabled: true,
    calloutSide: "left",
  },
  {
    id: "claude",
    name: "Claude Code",
    shortLabel: "CLAUDE CODE",
    gb: 3.8,
    windowsPath: "%USERPROFILE%\\.claude\\debug",
    tier: "green",
    method: "Direct delete + CLAUDE_CONFIG_DIR",
    defaultEnabled: true,
    calloutSide: "left",
  },
  {
    id: "codex",
    name: "OpenAI Codex",
    shortLabel: "CODEX CLI",
    gb: 5.4,
    windowsPath: "%USERPROFILE%\\.codex\\sessions",
    tier: "amber",
    method: "14d zstd Quarantine (~85% saved)",
    defaultEnabled: true,
    calloutSide: "left",
  },
  {
    id: "ollama",
    name: "Ollama Models",
    shortLabel: "OLLAMA",
    gb: 14.2,
    windowsPath: "%USERPROFILE%\\.ollama\\models",
    tier: "amber",
    method: "Native OLLAMA_MODELS -> D:",
    defaultEnabled: true,
    calloutSide: "right",
  },
  {
    id: "wsl2",
    name: "WSL2 ext4.vhdx",
    shortLabel: "WSL2 VHDX",
    gb: 22.8,
    windowsPath: "%LOCALAPPDATA%\\Packages\\...\\ext4.vhdx",
    tier: "amber",
    method: "Optimize-VHD compact / wsl --move",
    defaultEnabled: true,
    calloutSide: "right",
  },
  {
    id: "cargo",
    name: "Rust Cargo",
    shortLabel: "CARGO",
    gb: 6.3,
    windowsPath: "%USERPROFILE%\\.cargo\\registry",
    tier: "green",
    method: "Cache purge + CARGO_HOME -> D:",
    defaultEnabled: true,
    calloutSide: "right",
  },
  {
    id: "pnpm",
    name: "pnpm Store",
    shortLabel: "PNPM STORE",
    gb: 4.1,
    windowsPath: "%LOCALAPPDATA%\\pnpm\\store",
    tier: "green",
    method: "Safe `pnpm store prune`",
    defaultEnabled: false,
    calloutSide: "left",
  },
];

export interface AnatomyRow {
  id: string;
  tool: string;
  path: string;
  footprint: string;
  tier: Tier;
  tierLabel: string;
  action: string;
  detail: string;
}

export const ANATOMY_ROWS: AnatomyRow[] = [
  {
    id: "cursor-cache",
    tool: "Cursor",
    path: "%APPDATA%\\Cursor\\CachedData",
    footprint: "6.4 GB",
    tier: "green",
    tierLabel: "Safe · Direct Delete",
    action: "Instant C: drop",
    detail: "Regenerable Electron V8 bytecode and GPU shader caches. Bypasses Recycle Bin via extended \\\\?\\ paths.",
  },
  {
    id: "wsl-vhdx",
    tool: "WSL2 Ubuntu / Docker",
    path: "%LOCALAPPDATA%\\Packages\\...\\LocalState\\ext4.vhdx",
    footprint: "22.8 GB",
    tier: "amber",
    tierLabel: "Review · VHDX Compact",
    action: "Compact or Move to D:",
    detail: "Virtual disks never shrink automatically when Linux files are deleted. Unclog compacts or runs native `wsl --manage --move`.",
  },
  {
    id: "codex-sessions",
    tool: "OpenAI Codex CLI",
    path: "%USERPROFILE%\\.codex\\sessions",
    footprint: "5.4 GB",
    tier: "amber",
    tierLabel: "Review · zstd Quarantine",
    action: "~85% saved + 14d Undo",
    detail: "Inactive JSONL agent transcripts compress into local zstd archives with 1-click restore for 14 days.",
  },
  {
    id: "ollama-models",
    tool: "Ollama Local Models",
    path: "%USERPROFILE%\\.ollama\\models",
    footprint: "14.2 GB",
    tier: "amber",
    tierLabel: "Review · Tier 1 Env Move",
    action: "Set OLLAMA_MODELS",
    detail: "Byte-verified copy to D:\\UnclogData\\ollama with rollback journal and native environment variable update. Zero junctions.",
  },
  {
    id: "cargo-registry",
    tool: "Rust Cargo Registry",
    path: "%USERPROFILE%\\.cargo\\registry\\cache",
    footprint: "6.3 GB",
    tier: "green",
    tierLabel: "Safe · Direct Delete",
    action: "Purge or set CARGO_HOME",
    detail: "Downloaded crate archives and unpacked sources safely cleaned or moved natively via CARGO_HOME.",
  },
  {
    id: "claude-creds",
    tool: "Claude Code & Codex Auth",
    path: "%USERPROFILE%\\.claude\\.credentials.json · .codex\\auth.json",
    footprint: "24 KB",
    tier: "red",
    tierLabel: "Protected · Locked",
    action: "Never selectable",
    detail: "Credentials, API keys, MCP configs, settings.json, dirty git worktrees, and files locked by active processes are hard-locked.",
  },
];
