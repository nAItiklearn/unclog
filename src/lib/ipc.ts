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
