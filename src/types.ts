export type LicenseTier = "free";
export type SafetyTier = "green" | "amber" | "red";
export type ReclaimStrategy =
  | "direct_delete"
  | "zstd_quarantine"
  | "env_var_relocate"
  | "wsl_compact"
  | "wsl_move"
  | "pnpm_store_prune"
  | "cold_compress"
  | "protected";
export type BitLockerStatus = "encrypted" | "unencrypted" | "unknown";
export type ItemCategory =
  | "ai_agent"
  | "unknown_radar"
  | "wsl_distro"
  | "dev_cache"
  | "custom_folder";
export type CleanupMode = "direct_delete" | "zstd_quarantine" | "pnpm_store_prune";
export type RelocationKind = "native_env_var" | "wsl_move" | "wsl_compact" | "cold_compress";

export interface DriveInfo {
  drive_letter: string;
  label: string;
  free_bytes: number;
  total_bytes: number;
  is_ntfs: boolean;
  is_fixed: boolean;
  bitlocker_status: BitLockerStatus;
  is_system_drive: boolean;
}

export type LockStatus =
  | { state: "unlocked" }
  | { state: "process_running"; pids: number[]; process_names: string[] }
  | { state: "file_locked"; pids: number[]; detail: string }
  | { state: "unknown" };

export interface DetectedItem {
  id: string;
  app_id: string;
  app_name: string;
  category: ItemCategory;
  path: string;
  relative_label: string;
  size_bytes: number;
  tier: SafetyTier;
  lock_status: LockStatus;
  reclaim_strategy: ReclaimStrategy;
  is_unknown_radar: boolean;
  session_count: number | null;
  inactive_days: number | null;
  orphaned: boolean;
  native_env_var: string | null;
  reason: string;
}

export interface WslDistroInfo {
  name: string;
  vhdx_path: string;
  current_size_bytes: number;
  reclaimable_estimate_bytes: number;
  drive_letter: string;
  version: number;
  compact_note: string;
}

export interface ScanReport {
  drives: DriveInfo[];
  single_drive_mode: boolean;
  items: DetectedItem[];
  unknown_radar_items: DetectedItem[];
  wsl_distros: WslDistroInfo[];
  total_reclaimable_bytes: number;
  green_reclaimable_bytes: number;
  amber_reclaimable_bytes: number;
  protected_bytes: number;
  rules_version: string;
  license_tier: LicenseTier;
  scanned_at: string;
  scan_duration_ms: number;
  warnings: string[];
}

export interface CleanupTarget {
  item_id: string;
  app_name: string;
  path: string;
  mode: CleanupMode;
  expected_bytes: number;
}

export interface CleanupRequest {
  dry_run: boolean;
  targets: CleanupTarget[];
  allow_amber: boolean;
}

export interface CleanupItemOutcome {
  item_id: string;
  path: string;
  mode: CleanupMode;
  reclaimed_bytes: number;
  files_affected: number;
  quarantine_id: string | null;
  skipped_reason: string | null;
  error: string | null;
}

export interface CleanupResult {
  dry_run: boolean;
  total_reclaimed_bytes: number;
  files_affected: number;
  outcomes: CleanupItemOutcome[];
  errors: string[];
  executed_at: string;
}

export interface QuarantineEntry {
  id: string;
  app_name: string;
  original_path: string;
  archive_path: string;
  original_bytes: number;
  compressed_bytes: number;
  created_at: string;
  expires_at: string;
  restored: boolean;
}

export interface RelocationRequest {
  kind: RelocationKind;
  target_id: string;
  env_var: string | null;
  distro_name: string | null;
  destination_drive: string | null;
  allow_unprotected_destination: boolean;
  dry_run: boolean;
}

export interface RelocationPlan {
  kind: RelocationKind;
  target_id: string;
  label: string;
  source_path: string;
  destination_path: string | null;
  env_var: string | null;
  distro_name: string | null;
  estimated_bytes: number;
  destination_free_bytes: number | null;
  requires_shutdown: boolean;
  bitlocker_warning: string | null;
  warnings: string[];
  can_execute: boolean;
  blocking_reason: string | null;
}

export interface RelocationResult {
  dry_run: boolean;
  kind: RelocationKind;
  target_id: string;
  source_path: string;
  destination_path: string | null;
  moved_bytes: number;
  reclaimed_bytes: number;
  rollback_journal_path: string | null;
  warnings: string[];
  error: string | null;
  executed_at: string;
}

export interface ProcessMatchRule {
  exe: string;
  cmdline_contains: string[];
}

export interface NativeRelocationRule {
  env_var: string;
  default_relative_path: string | null;
}

export interface RuleDefinition {
  id: string;
  name: string;
  category: ItemCategory;
  process_match: ProcessMatchRule[];
  roots: string[];
  safe_paths: string[];
  review_paths: string[];
  protected_paths: string[];
  native_relocation: NativeRelocationRule | null;
  relocatable_subfolders: string[];
}

export interface RulesBundle {
  schema_version: number;
  version: string;
  updated_at: string;
  signature: string | null;
  public_key_id: string | null;
  agents: RuleDefinition[];
}

export interface RulesRefreshResult {
  current_version: string;
  updated: boolean;
  signature_verified: boolean;
  source: string;
  message: string;
}

export interface DiagnosticExportResult {
  redacted_log: string;
  line_count: number;
  generated_at: string;
}

export interface SecretFinding {
  id: string;
  surface: string;
  tool: string;
  provider: string;
  path: string;
  line: number;
  masked: string;
  remediation: string;
}

export interface SecretScanReport {
  findings: SecretFinding[];
  files_scanned: number;
  files_missing: string[];
  warnings: string[];
  scanned_at: string;
}

export interface TokenTaxItem {
  tool: string;
  kind: string;
  name: string;
  path: string;
  enabled: boolean;
  estimated_tokens: number;
}

export interface TokenTaxReport {
  items: TokenTaxItem[];
  total_tokens: number;
  context_percent_200k: number;
  missing_ignores: string[];
  warnings: string[];
  scanned_at: string;
}

export interface McpProfile {
  name: string;
  disabled_servers: string[];
}

export interface SessionHit {
  id: string;
  tool: string;
  path: string;
  title: string;
  snippet: string;
  updated_at: string;
}

export interface SessionIndexReport {
  indexed: number;
  tools: string[];
  warnings: string[];
  db_path: string;
  indexed_at: string;
}

export interface HandoffBrief {
  source_tool: string;
  source_path: string;
  markdown: string;
  estimated_tokens: number;
  generated_at: string;
}

export interface QuotaBurnReport {
  window_hours: number;
  events: number;
  estimated_tokens: number;
  hottest_tool: string;
  loop_alerts: string[];
  token_killers: string[];
  warnings: string[];
  scanned_at: string;
  by_tool: string[];
  velocity_tokens_per_min: number;
}

export interface SnapshotInfo {
  id: string;
  created_at: string;
  file_count: number;
  bytes: number;
}

export interface WorktreeInfo {
  path: string;
  branch: string;
  dirty_files: number;
  ahead: number;
  behind: number;
}

export interface SyncPreview {
  target: string;
  action: string;
  preview: string;
}

export interface CompressPreview {
  path: string;
  bytes: number;
  command_preview: string;
}

export type ActiveTab =
  | "scanner"
  | "cleaner"
  | "relocator"
  | "secrets"
  | "tokens"
  | "sessions"
  | "quota"
  | "timemachine"
  | "worktrees"
  | "rulesync"
  | "settings";
