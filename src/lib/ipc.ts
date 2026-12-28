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
  SecretScanReport,
  TokenTaxReport,
  McpProfile,
  SessionIndexReport,
  SessionHit,
  HandoffBrief,
  QuotaBurnReport,
  SnapshotInfo,
  WorktreeInfo,
  SyncPreview,
  CompressPreview,
} from "../types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function requireTauri(): void {
  if (!isTauriRuntime()) {
    throw new Error(
      "Unclog runs as a native Windows desktop app. Open it with cargo tauri dev or the installed Unclog window.",
    );
  }
}

export async function scanSystem(): Promise<ScanReport> {
  requireTauri();
  return invoke<ScanReport>("scan_system");
}

export async function getRulesBundle(): Promise<RulesBundle> {
  requireTauri();
  return invoke<RulesBundle>("get_rules_bundle");
}

export async function refreshRules(): Promise<RulesRefreshResult> {
  requireTauri();
  return invoke<RulesRefreshResult>("refresh_rules");
}

export async function pickCustomFolder(): Promise<string | null> {
  requireTauri();
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Select a folder on C: to inspect with Unclog",
  });
  return typeof selected === "string" ? selected : null;
}

export async function addCustomFolder(path: string): Promise<DetectedItem> {
  requireTauri();
  return invoke<DetectedItem>("add_custom_folder", { path });
}

export async function previewOrRunCleanup(request: CleanupRequest): Promise<CleanupResult> {
  requireTauri();
  return invoke<CleanupResult>("preview_or_run_cleanup", { request });
}

export async function listQuarantine(): Promise<QuarantineEntry[]> {
  requireTauri();
  return invoke<QuarantineEntry[]>("list_quarantine");
}

export async function restoreQuarantineEntry(id: string): Promise<QuarantineEntry> {
  requireTauri();
  return invoke<QuarantineEntry>("restore_quarantine_entry", { id });
}

export async function planRelocation(request: RelocationRequest): Promise<RelocationPlan> {
  requireTauri();
  return invoke<RelocationPlan>("plan_relocation", { request });
}

export async function discardRelocationRollback(envVar: string): Promise<number> {
  requireTauri();
  return invoke<number>("discard_relocation_rollback", { envVar });
}

export async function executeRelocation(request: RelocationRequest): Promise<RelocationResult> {
  requireTauri();
  return invoke<RelocationResult>("execute_relocation", { request });
}

export async function exportDiagnosticLog(): Promise<DiagnosticExportResult> {
  requireTauri();
  return invoke<DiagnosticExportResult>("export_diagnostic_log");
}

export async function scanSecrets(projectPath: string): Promise<SecretScanReport> {
  requireTauri();
  return invoke<SecretScanReport>("scan_secrets", { projectPath });
}

export async function previewSecretRemediation(projectPath: string): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("preview_secret_remediation", { projectPath });
}

export async function applySecretRemediation(projectPath: string): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("apply_secret_remediation", { projectPath });
}

export async function rollbackSecretRemediation(): Promise<string> {
  requireTauri();
  return invoke<string>("rollback_secret_remediation");
}

export async function openExternalUrl(url: string): Promise<void> {
  requireTauri();
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
}

export async function scanTokenTax(projectPath: string): Promise<TokenTaxReport> {
  requireTauri();
  return invoke<TokenTaxReport>("scan_token_tax", { projectPath });
}

export async function listMcpProfiles(): Promise<McpProfile[]> {
  requireTauri();
  return invoke<McpProfile[]>("list_mcp_profiles");
}

export async function saveMcpProfile(profile: McpProfile): Promise<McpProfile[]> {
  requireTauri();
  return invoke<McpProfile[]>("save_mcp_profile", { profile });
}

export async function previewMcpProfile(profileName: string): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("preview_mcp_profile", { profileName });
}

export async function applyMcpProfile(profileName: string): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("apply_mcp_profile", { profileName });
}

export async function rollbackMcpProfile(): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("rollback_mcp_profile");
}

export async function rebuildSessionIndex(): Promise<SessionIndexReport> {
  requireTauri();
  return invoke<SessionIndexReport>("rebuild_session_index");
}

export async function searchSessions(query: string): Promise<SessionHit[]> {
  requireTauri();
  return invoke<SessionHit[]>("search_sessions", { query });
}

export async function generateHandoff(projectPath: string): Promise<HandoffBrief> {
  requireTauri();
  return invoke<HandoffBrief>("generate_handoff", { projectPath });
}

export async function generateHandoffSelected(
  projectPath: string,
  sourceTool: string,
  sessionId: string,
  tokenBudget: number,
): Promise<HandoffBrief> {
  requireTauri();
  return invoke<HandoffBrief>("generate_handoff_selected", {
    projectPath,
    sourceTool: sourceTool || null,
    sessionId: sessionId || null,
    tokenBudget,
  });
}

export async function openSession(id: string): Promise<string> {
  requireTauri();
  return invoke<string>("open_session", { id });
}

export async function exportSession(id: string): Promise<string> {
  requireTauri();
  return invoke<string>("export_session", { id });
}

export async function scanQuotaBurn(projectPath: string): Promise<QuotaBurnReport> {
  requireTauri();
  return invoke<QuotaBurnReport>("scan_quota_burn", { projectPath });
}

export async function previewTokenKillerFix(projectPath: string, killer: string): Promise<string> {
  requireTauri();
  return invoke<string>("preview_token_killer_fix", { projectPath, killer });
}

export async function applyTokenKillerFix(projectPath: string, killer: string): Promise<string> {
  requireTauri();
  return invoke<string>("apply_token_killer_fix", { projectPath, killer });
}

export async function createSnapshot(projectPath: string): Promise<SnapshotInfo> {
  requireTauri();
  return invoke<SnapshotInfo>("create_snapshot", { projectPath });
}

export async function listSnapshots(): Promise<SnapshotInfo[]> {
  requireTauri();
  return invoke<SnapshotInfo[]>("list_snapshots");
}

export async function previewSnapshotRestore(
  snapshotId: string,
  projectPath: string,
): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("preview_snapshot_restore", { snapshotId, projectPath });
}

export async function restoreSnapshot(snapshotId: string, projectPath: string): Promise<number> {
  requireTauri();
  return invoke<number>("restore_snapshot", { snapshotId, projectPath });
}

export async function listWorktrees(projectPath: string): Promise<WorktreeInfo[]> {
  requireTauri();
  return invoke<WorktreeInfo[]>("list_worktrees", { projectPath });
}

export async function previewWorktree(
  projectPath: string,
  name: string,
  baseBranch: string,
  copyFiles: string[],
): Promise<string> {
  requireTauri();
  return invoke<string>("preview_worktree", { projectPath, name, baseBranch, copyFiles });
}

export async function worktreeOverlapWarning(projectPath: string): Promise<string> {
  requireTauri();
  return invoke<string>("worktree_overlap_warning", { projectPath });
}

export async function createWorktree(
  projectPath: string,
  name: string,
  baseBranch: string,
  copyFiles: string[],
): Promise<WorktreeInfo> {
  requireTauri();
  return invoke<WorktreeInfo>("create_worktree", { projectPath, name, baseBranch, copyFiles });
}

export async function previewWorktreeMerge(projectPath: string, name: string): Promise<string> {
  requireTauri();
  return invoke<string>("preview_worktree_merge", { projectPath, name });
}

export async function mergeWorktree(projectPath: string, name: string): Promise<string> {
  requireTauri();
  return invoke<string>("merge_worktree", { projectPath, name });
}

export async function previewWorktreeDiscard(projectPath: string, name: string): Promise<string> {
  requireTauri();
  return invoke<string>("preview_worktree_discard", { projectPath, name });
}

export async function discardWorktree(projectPath: string, name: string): Promise<string> {
  requireTauri();
  return invoke<string>("discard_worktree", { projectPath, name });
}

export async function launchWorktree(path: string, tool: string): Promise<string> {
  requireTauri();
  return invoke<string>("launch_worktree", { path, tool });
}

export async function previewRulesSync(
  projectPath: string,
  master: string,
  ignoreMaster: string,
  gitExclude: boolean,
  syncSkills: boolean,
): Promise<SyncPreview[]> {
  requireTauri();
  return invoke<SyncPreview[]>("preview_rules_sync", {
    projectPath,
    master,
    ignoreMaster: ignoreMaster || null,
    gitExclude,
    syncSkills,
  });
}

export async function applyRulesSync(
  projectPath: string,
  master: string,
  ignoreMaster: string,
  gitExclude: boolean,
  syncSkills: boolean,
): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("apply_rules_sync", {
    projectPath,
    master,
    ignoreMaster: ignoreMaster || null,
    gitExclude,
    syncSkills,
  });
}

export async function previewLzxCompress(path: string): Promise<CompressPreview> {
  requireTauri();
  return invoke<CompressPreview>("preview_lzx_compress", { path });
}

export async function applyLzxCompress(path: string): Promise<string> {
  requireTauri();
  return invoke<string>("apply_lzx_compress", { path });
}

export async function undoLzxCompress(path: string): Promise<string> {
  requireTauri();
  return invoke<string>("undo_lzx_compress", { path });
}

export async function getDataDir(): Promise<string> {
  requireTauri();
  return invoke<string>("get_data_dir");
}

export async function setDataDir(path: string): Promise<string> {
  requireTauri();
  return invoke<string>("set_data_dir", { path });
}

export async function snapshotFileDiff(
  snapshotId: string,
  projectPath: string,
  relative: string,
): Promise<string> {
  requireTauri();
  return invoke<string>("snapshot_file_diff", { snapshotId, projectPath, relative });
}

export async function readWslConfig(): Promise<string> {
  requireTauri();
  return invoke<string>("read_wslconfig");
}

export async function previewWslConfig(memory: string, processors: string): Promise<string> {
  requireTauri();
  return invoke<string>("preview_wslconfig", { memory, processors });
}

export async function applyWslConfig(memory: string, processors: string): Promise<string> {
  requireTauri();
  return invoke<string>("apply_wslconfig", { memory, processors });
}

export async function previewColdCompress(): Promise<string[]> {
  requireTauri();
  return invoke<string[]>("preview_cold_compress");
}

export async function applyColdCompress(): Promise<number> {
  requireTauri();
  return invoke<number>("apply_cold_compress");
}

export async function restoreColdCompress(id: string): Promise<string> {
  requireTauri();
  return invoke<string>("restore_cold_compress", { id });
}

export async function readWslRam(): Promise<string> {
  requireTauri();
  return invoke<string>("read_wsl_ram");
}
