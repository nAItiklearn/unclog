import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  CleanupRequest,
  CleanupResult,
  DetectedItem,
  DiagnosticExportResult,
  QuarantineEntry,
  RelocationPlan,
  RelocationRequest,
  RelocationResult,
  RulesBundle,
  RulesRefreshResult,
  ScanReport,
} from "../types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const GB = 1024 ** 3;
const MB = 1024 ** 2;

const PREVIEW_SCAN_REPORT: ScanReport = {
  drives: [
    {
      drive_letter: "C:",
      label: "System (Windows)",
      free_bytes: 28.4 * GB,
      total_bytes: 476.0 * GB,
      is_ntfs: true,
      is_fixed: true,
      bitlocker_status: "encrypted",
      is_system_drive: true,
    },
    {
      drive_letter: "D:",
      label: "Local Disk (D:)",
      free_bytes: 312.6 * GB,
      total_bytes: 476.0 * GB,
      is_ntfs: true,
      is_fixed: true,
      bitlocker_status: "unencrypted",
      is_system_drive: false,
    },
  ],
  single_drive_mode: false,
  items: [
    {
      id: "cursor::cacheddata",
      app_id: "cursor",
      app_name: "Cursor",
      category: "ai_agent",
      path: "C:\\Users\\Dev\\AppData\\Roaming\\Cursor\\CachedData",
      relative_label: "CachedData",
      size_bytes: 4.8 * GB,
      tier: "green",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "direct_delete",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: 19,
      orphaned: false,
      native_env_var: null,
      reason: "Regenerable Electron V8 cache — safe to delete directly for instant C: recovery.",
    },
    {
      id: "claude-code::debug",
      app_id: "claude-code",
      app_name: "Claude Code",
      category: "ai_agent",
      path: "C:\\Users\\Dev\\.claude\\debug",
      relative_label: "debug",
      size_bytes: 1.9 * GB,
      tier: "green",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "direct_delete",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: 14,
      orphaned: false,
      native_env_var: "CLAUDE_CONFIG_DIR",
      reason: "Debug logs and shell snapshots — safe to delete directly.",
    },
    {
      id: "cargo::registry_cache",
      app_id: "cargo",
      app_name: "Rust Cargo Cache",
      category: "dev_cache",
      path: "C:\\Users\\Dev\\.cargo\\registry\\cache",
      relative_label: "registry\\cache",
      size_bytes: 6.3 * GB,
      tier: "green",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "direct_delete",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: 22,
      orphaned: false,
      native_env_var: "CARGO_HOME",
      reason: "Downloaded crate tarballs — Cargo re-downloads cleanly if needed.",
    },
    {
      id: "npm-cache::_cacache",
      app_id: "npm-cache",
      app_name: "npm Cache",
      category: "dev_cache",
      path: "C:\\Users\\Dev\\AppData\\Local\\npm-cache\\_cacache",
      relative_label: "_cacache",
      size_bytes: 3.1 * GB,
      tier: "green",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "direct_delete",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: 31,
      orphaned: false,
      native_env_var: null,
      reason: "Regenerable package tarball cache.",
    },
    {
      id: "codex::sessions",
      app_id: "codex",
      app_name: "OpenAI Codex CLI",
      category: "ai_agent",
      path: "C:\\Users\\Dev\\.codex\\sessions",
      relative_label: "sessions",
      size_bytes: 5.4 * GB,
      tier: "amber",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "zstd_quarantine",
      is_unknown_radar: false,
      session_count: 142,
      inactive_days: 38,
      orphaned: false,
      native_env_var: null,
      reason: "Historical agent transcripts (>30d). Archive with 14-day zstd Quarantine for ~85% instant savings + 1-click Undo.",
    },
    {
      id: "ollama::models",
      app_id: "ollama",
      app_name: "Ollama Local Models",
      category: "ai_agent",
      path: "C:\\Users\\Dev\\.ollama\\models",
      relative_label: "models",
      size_bytes: 14.2 * GB,
      tier: "amber",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "env_var_relocate",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: 9,
      orphaned: false,
      native_env_var: "OLLAMA_MODELS",
      reason: "Local GGUF weights — relocate natively to D: via OLLAMA_MODELS with zero junctions.",
    },
    {
      id: "claude-code::credentials",
      app_id: "claude-code",
      app_name: "Claude Code",
      category: "ai_agent",
      path: "C:\\Users\\Dev\\.claude\\.credentials.json",
      relative_label: ".credentials.json",
      size_bytes: 12 * 1024,
      tier: "red",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "protected",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: 0,
      orphaned: false,
      native_env_var: "CLAUDE_CONFIG_DIR",
      reason: "Protected auth credentials — never selectable.",
    },
    {
      id: "codex::auth",
      app_id: "codex",
      app_name: "OpenAI Codex CLI",
      category: "ai_agent",
      path: "C:\\Users\\Dev\\.codex\\auth.json",
      relative_label: "auth.json",
      size_bytes: 8 * 1024,
      tier: "red",
      lock_status: {
        state: "process_running",
        pids: [18420],
        process_names: ["codex.exe"],
      },
      reclaim_strategy: "protected",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: 0,
      orphaned: false,
      native_env_var: null,
      reason: "Protected auth token + active process match (`codex.exe`).",
    },
  ],
  unknown_radar_items: [
    {
      id: "radar::.grok",
      app_id: "unknown-radar",
      app_name: ".grok",
      category: "unknown_radar",
      path: "C:\\Users\\Dev\\.grok",
      relative_label: "Auto-Detected (>250 MB or AI signature)",
      size_bytes: 1.45 * GB,
      tier: "amber",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "zstd_quarantine",
      is_unknown_radar: true,
      session_count: 28,
      inactive_days: 12,
      orphaned: false,
      native_env_var: null,
      reason: "Not yet in rules.json; detected by Day 0 heuristic radar (`*.jsonl` + >250 MB).",
    },
    {
      id: "radar::lm-studio-cache",
      app_id: "unknown-radar",
      app_name: ".lmstudio",
      category: "unknown_radar",
      path: "C:\\Users\\Dev\\.lmstudio",
      relative_label: "Auto-Detected (>250 MB or AI signature)",
      size_bytes: 890 * MB,
      tier: "amber",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "zstd_quarantine",
      is_unknown_radar: true,
      session_count: null,
      inactive_days: 41,
      orphaned: false,
      native_env_var: null,
      reason: "Not yet in rules.json; detected by Day 0 heuristic radar (`models` + `logs`).",
    },
  ],
  wsl_distros: [
    {
      name: "Ubuntu-24.04",
      vhdx_path: "C:\\Users\\Dev\\AppData\\Local\\Packages\\CanonicalGroupLimited.Ubuntu24.04\\LocalState\\ext4.vhdx",
      current_size_bytes: 29.6 * GB,
      reclaimable_estimate_bytes: 11.4 * GB,
      drive_letter: "C:",
      version: 2,
    },
  ],
  total_reclaimable_bytes: 38.04 * GB,
  green_reclaimable_bytes: 16.1 * GB,
  amber_reclaimable_bytes: 21.94 * GB,
  protected_bytes: 20 * 1024,
  rules_version: "2026.12.21-beta.1",
  license_tier: "free_beta",
  scanned_at: new Date().toISOString(),
  scan_duration_ms: 412,
  warnings: [],
};

export async function scanSystem(): Promise<ScanReport> {
  if (!isTauriRuntime()) {
    await new Promise((r) => setTimeout(r, 420));
    return { ...PREVIEW_SCAN_REPORT, scanned_at: new Date().toISOString() };
  }
  return invoke<ScanReport>("scan_system");
}

export async function getRulesBundle(): Promise<RulesBundle> {
  if (!isTauriRuntime()) {
    return {
      schema_version: 2,
      version: "2026.12.21-beta.1",
      updated_at: "2026-12-21T00:00:00Z",
      signature: null,
      public_key_id: "unclog-ed25519-v1",
      agents: [
        {
          id: "cursor",
          name: "Cursor",
          category: "ai_agent",
          process_match: [{ exe: "Cursor.exe", cmdline_contains: [] }],
          roots: ["%APPDATA%\\Cursor", "%USERPROFILE%\\.cursor"],
          safe_paths: ["CachedData", "GPUCache", "logs"],
          review_paths: ["User\\workspaceStorage"],
          protected_paths: ["User\\settings.json", "mcp.json"],
          native_relocation: null,
          relocatable_subfolders: ["CachedData"],
        },
        {
          id: "claude-code",
          name: "Claude Code",
          category: "ai_agent",
          process_match: [{ exe: "claude.exe", cmdline_contains: [] }],
          roots: ["%USERPROFILE%\\.claude"],
          safe_paths: ["debug", "shell-snapshots"],
          review_paths: ["projects"],
          protected_paths: [".credentials.json"],
          native_relocation: { env_var: "CLAUDE_CONFIG_DIR", default_relative_path: ".claude" },
          relocatable_subfolders: ["projects"],
        },
      ],
    };
  }
  return invoke<RulesBundle>("get_rules_bundle");
}

export async function refreshRules(): Promise<RulesRefreshResult> {
  if (!isTauriRuntime()) {
    return {
      current_version: "2026.12.21-beta.1",
      updated: false,
      signature_verified: false,
      source: "browser-preview",
      message: "Bundled v0.1 rules active. Ed25519 signed remote refresh activates in v1.0.",
    };
  }
  return invoke<RulesRefreshResult>("refresh_rules");
}

export async function pickCustomFolder(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Select a folder on C: to inspect with Unclog",
  });
  return typeof selected === "string" ? selected : null;
}

export async function addCustomFolder(path: string): Promise<DetectedItem> {
  if (!isTauriRuntime()) {
    return {
      id: `custom::${path.toLowerCase()}`,
      app_id: "custom",
      app_name: path.split("\\").pop() || path,
      category: "custom_folder",
      path,
      relative_label: "Custom Folder",
      size_bytes: 512 * MB,
      tier: "amber",
      lock_status: { state: "unlocked" },
      reclaim_strategy: "zstd_quarantine",
      is_unknown_radar: false,
      session_count: null,
      inactive_days: null,
      orphaned: false,
      native_env_var: null,
      reason: "User-added custom folder.",
    };
  }
  return invoke<DetectedItem>("add_custom_folder", { path });
}

export async function previewOrRunCleanup(request: CleanupRequest): Promise<CleanupResult> {
  if (!isTauriRuntime()) {
    const total = request.targets.reduce((sum, t) => sum + t.expected_bytes, 0);
    return {
      dry_run: request.dry_run,
      total_reclaimed_bytes: total,
      files_affected: request.targets.length * 418,
      outcomes: request.targets.map((t) => ({
        item_id: t.item_id,
        path: t.path,
        mode: t.mode,
        reclaimed_bytes: t.expected_bytes,
        files_affected: 418,
        quarantine_id: t.mode === "zstd_quarantine" ? `q_${t.item_id}` : null,
        skipped_reason: null,
        error: null,
      })),
      errors: [],
      executed_at: new Date().toISOString(),
    };
  }
  return invoke<CleanupResult>("preview_or_run_cleanup", { request });
}

export async function listQuarantine(): Promise<QuarantineEntry[]> {
  if (!isTauriRuntime()) {
    return [
      {
        id: "q_preview_codex_01",
        app_name: "OpenAI Codex CLI",
        original_path: "C:\\Users\\Dev\\.codex\\archived_sessions",
        archive_path: "C:\\Users\\Dev\\AppData\\Local\\Unclog\\quarantine\\codex_20261214.tar.zst",
        original_bytes: 2.8 * GB,
        compressed_bytes: 390 * MB,
        created_at: new Date(Date.now() - 3 * 86400 * 1000).toISOString(),
        expires_at: new Date(Date.now() + 11 * 86400 * 1000).toISOString(),
        restored: false,
      },
    ];
  }
  return invoke<QuarantineEntry[]>("list_quarantine");
}

export async function restoreQuarantineEntry(id: string): Promise<QuarantineEntry> {
  if (!isTauriRuntime()) {
    return {
      id,
      app_name: "OpenAI Codex CLI",
      original_path: "C:\\Users\\Dev\\.codex\\archived_sessions",
      archive_path: "C:\\Users\\Dev\\AppData\\Local\\Unclog\\quarantine\\codex_20261214.tar.zst",
      original_bytes: 2.8 * GB,
      compressed_bytes: 390 * MB,
      created_at: new Date(Date.now() - 3 * 86400 * 1000).toISOString(),
      expires_at: new Date(Date.now() + 11 * 86400 * 1000).toISOString(),
      restored: true,
    };
  }
  return invoke<QuarantineEntry>("restore_quarantine_entry", { id });
}

export async function planRelocation(request: RelocationRequest): Promise<RelocationPlan> {
  if (!isTauriRuntime()) {
    const dest = request.destination_drive || "D:";
    const label =
      request.kind === "wsl_compact"
        ? `Compact WSL2 VHDX (${request.distro_name ?? "Ubuntu-24.04"})`
        : request.kind === "wsl_move"
          ? `Move WSL2 ${request.distro_name ?? "Ubuntu-24.04"} to ${dest}`
          : `Native Tier 1 Move via ${request.env_var ?? "OLLAMA_MODELS"} -> ${dest}`;
    return {
      kind: request.kind,
      target_id: request.target_id,
      label,
      source_path:
        request.kind === "native_env_var"
          ? `C:\\Users\\Dev\\.${(request.env_var ?? "ollama").toLowerCase()}`
          : "C:\\Users\\Dev\\AppData\\Local\\Packages\\CanonicalGroupLimited.Ubuntu24.04\\LocalState\\ext4.vhdx",
      destination_path:
        request.kind === "wsl_compact" ? null : `${dest}\\UnclogData\\${request.target_id}`,
      env_var: request.env_var,
      distro_name: request.distro_name,
      estimated_bytes: request.kind === "wsl_compact" ? 11.4 * GB : 14.2 * GB,
      destination_free_bytes: 312.6 * GB,
      requires_shutdown: request.kind === "wsl_compact" || request.kind === "wsl_move",
      bitlocker_warning:
        request.kind !== "wsl_compact"
          ? `C: is BitLocker encrypted, while ${dest} encryption is not confirmed. Only move caches/models or confirm unprotected target.`
          : null,
      warnings: [
        "Verifies byte-for-byte copy, writes rollback journal, and retains C: source until verified.",
      ],
      can_execute: true,
      blocking_reason: null,
    };
  }
  return invoke<RelocationPlan>("plan_relocation", { request });
}

export async function discardRelocationRollback(envVar: string): Promise<number> {
  if (!isTauriRuntime()) {
    return 0;
  }
  return invoke<number>("discard_relocation_rollback", { envVar });
}

export async function executeRelocation(request: RelocationRequest): Promise<RelocationResult> {
  if (!isTauriRuntime()) {
    return {
      dry_run: request.dry_run,
      kind: request.kind,
      target_id: request.target_id,
      source_path: request.target_id,
      destination_path: request.destination_drive
        ? `${request.destination_drive}\\UnclogData\\${request.target_id}`
        : null,
      moved_bytes: 14.2 * GB,
      reclaimed_bytes: 14.2 * GB,
      rollback_journal_path: request.destination_drive
        ? `${request.destination_drive}\\UnclogData\\${request.target_id}.rollback.jsonl`
        : null,
      warnings: ["Preview mode completed — no files were modified."],
      error: null,
      executed_at: new Date().toISOString(),
    };
  }
  return invoke<RelocationResult>("execute_relocation", { request });
}

export async function exportDiagnosticLog(): Promise<DiagnosticExportResult> {
  if (!isTauriRuntime()) {
    const redacted_log = [
      "Unclog Diagnostic Report — v0.1.0 Free Beta (Browser Preview)",
      `Generated: ${new Date().toISOString()}`,
      "Rules Version: 2026.12.21-beta.1 (schema v2)",
      "User Path: %USERPROFILE% (<REDACTED_USER>)",
      "Drive C: bitlocker=Encrypted",
      "Drive D: bitlocker=Unencrypted",
    ].join("\n");
    return {
      redacted_log,
      line_count: 6,
      generated_at: new Date().toISOString(),
    };
  }
  return invoke<DiagnosticExportResult>("export_diagnostic_log");
}
