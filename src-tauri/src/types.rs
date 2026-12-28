use serde::{Deserialize, Serialize};

/// Unclog is fully free and open source. Every feature stays unlocked locally.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LicenseTier {
    Free,
}

/// Three-tier storage safety classification from `unclog-spec.md`.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SafetyTier {
    /// Regenerable caches, orphaned project sessions, stale build outputs.
    Green,
    /// Inactive sessions (>30d), local models, unknown >250 MB folders requiring review.
    Amber,
    /// Credentials, auth tokens, settings, MCP configs, dirty worktrees, locked folders.
    Red,
}

/// How Unclog safely reclaims or relocates a detected item.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReclaimStrategy {
    DirectDelete,
    ZstdQuarantine,
    EnvVarRelocate,
    WslCompact,
    WslMove,
    PnpmStorePrune,
    ColdCompress,
    Protected,
}

/// Tri-state BitLocker protection status for a Windows volume.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BitLockerStatus {
    Encrypted,
    Unencrypted,
    Unknown,
}

/// Fixed local drive telemetry (`C:`, `D:`, `E:`, etc.).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct DriveInfo {
    pub drive_letter: String,
    pub label: String,
    pub free_bytes: u64,
    pub total_bytes: u64,
    pub is_ntfs: bool,
    pub is_fixed: bool,
    pub bitlocker_status: BitLockerStatus,
    pub is_system_drive: bool,
}

/// Lock inspection result for a target path.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LockStatus {
    Unlocked,
    ProcessRunning {
        pids: Vec<u32>,
        process_names: Vec<String>,
    },
    FileLocked {
        pids: Vec<u32>,
        detail: String,
    },
    Unknown,
}

/// High-level UI grouping for detected items.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ItemCategory {
    AiAgent,
    UnknownRadar,
    WslDistro,
    DevCache,
    CustomFolder,
}

/// Single detected storage target returned by the scanner.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct DetectedItem {
    pub id: String,
    pub app_id: String,
    pub app_name: String,
    pub category: ItemCategory,
    pub path: String,
    pub relative_label: String,
    pub size_bytes: u64,
    pub tier: SafetyTier,
    pub lock_status: LockStatus,
    pub reclaim_strategy: ReclaimStrategy,
    pub is_unknown_radar: bool,
    pub session_count: Option<u32>,
    pub inactive_days: Option<u32>,
    pub orphaned: bool,
    pub native_env_var: Option<String>,
    pub reason: String,
}

/// WSL2 virtual disk (`ext4.vhdx`) telemetry.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WslDistroInfo {
    pub name: String,
    pub vhdx_path: String,
    pub current_size_bytes: u64,
    pub reclaimable_estimate_bytes: u64,
    pub drive_letter: String,
    pub version: u32,
    pub compact_note: String,
}

/// Complete read-only scan snapshot rendered by the desktop UI.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ScanReport {
    pub drives: Vec<DriveInfo>,
    pub single_drive_mode: bool,
    pub items: Vec<DetectedItem>,
    pub unknown_radar_items: Vec<DetectedItem>,
    pub wsl_distros: Vec<WslDistroInfo>,
    pub total_reclaimable_bytes: u64,
    pub green_reclaimable_bytes: u64,
    pub amber_reclaimable_bytes: u64,
    pub protected_bytes: u64,
    pub rules_version: String,
    pub license_tier: LicenseTier,
    pub scanned_at: String,
    pub scan_duration_ms: u64,
    pub warnings: Vec<String>,
}

/// Two-mode cleanup operation selector.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CleanupMode {
    DirectDelete,
    ZstdQuarantine,
    PnpmStorePrune,
}

/// Individual target inside a cleanup request.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CleanupTarget {
    pub item_id: String,
    pub app_name: String,
    pub path: String,
    pub mode: CleanupMode,
    pub expected_bytes: u64,
}

/// IPC payload for dry-run preview or real cleanup execution.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CleanupRequest {
    pub dry_run: bool,
    pub targets: Vec<CleanupTarget>,
    pub allow_amber: bool,
}

/// Outcome for a single cleaned or previewed item.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CleanupItemOutcome {
    pub item_id: String,
    pub path: String,
    pub mode: CleanupMode,
    pub reclaimed_bytes: u64,
    pub files_affected: u64,
    pub quarantine_id: Option<String>,
    pub skipped_reason: Option<String>,
    pub error: Option<String>,
}

/// Aggregate result returned after dry-run or real cleanup.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CleanupResult {
    pub dry_run: bool,
    pub total_reclaimed_bytes: u64,
    pub files_affected: u64,
    pub outcomes: Vec<CleanupItemOutcome>,
    pub errors: Vec<String>,
    pub executed_at: String,
}

/// Metadata for a 14-day `zstd` quarantined item that can be restored in one click.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct QuarantineEntry {
    pub id: String,
    pub app_name: String,
    pub original_path: String,
    pub archive_path: String,
    pub original_bytes: u64,
    pub compressed_bytes: u64,
    pub created_at: String,
    pub expires_at: String,
    pub restored: bool,
}

/// Kind of relocation operation.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RelocationKind {
    NativeEnvVar,
    WslMove,
    WslCompact,
    ColdCompress,
}

/// Request to build a dry-run relocation plan or execute it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RelocationRequest {
    pub kind: RelocationKind,
    pub target_id: String,
    pub env_var: Option<String>,
    pub distro_name: Option<String>,
    pub destination_drive: Option<String>,
    pub allow_unprotected_destination: bool,
    pub dry_run: bool,
}

/// Preview plan presented before mutating env vars, drives, or WSL2 VHDX files.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RelocationPlan {
    pub kind: RelocationKind,
    pub target_id: String,
    pub label: String,
    pub source_path: String,
    pub destination_path: Option<String>,
    pub env_var: Option<String>,
    pub distro_name: Option<String>,
    pub estimated_bytes: u64,
    pub destination_free_bytes: Option<u64>,
    pub requires_shutdown: bool,
    pub bitlocker_warning: Option<String>,
    pub warnings: Vec<String>,
    pub can_execute: bool,
    pub blocking_reason: Option<String>,
}

/// Execution outcome of a relocation or WSL2 compaction.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RelocationResult {
    pub dry_run: bool,
    pub kind: RelocationKind,
    pub target_id: String,
    pub source_path: String,
    pub destination_path: Option<String>,
    pub moved_bytes: u64,
    pub reclaimed_bytes: u64,
    pub rollback_journal_path: Option<String>,
    pub warnings: Vec<String>,
    pub error: Option<String>,
    pub executed_at: String,
}

/// Process matching signature for safe running-process detection.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ProcessMatchRule {
    pub exe: String,
    #[serde(default)]
    pub cmdline_contains: Vec<String>,
}

/// Tier 1 native relocation metadata for an agent or dev toolchain.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct NativeRelocationRule {
    pub env_var: String,
    #[serde(default)]
    pub default_relative_path: Option<String>,
}

/// Single tool/agent rule inside `rules/rules.json`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RuleDefinition {
    pub id: String,
    pub name: String,
    #[serde(default = "default_rule_category")]
    pub category: ItemCategory,
    #[serde(default)]
    pub process_match: Vec<ProcessMatchRule>,
    pub roots: Vec<String>,
    #[serde(default)]
    pub safe_paths: Vec<String>,
    #[serde(default)]
    pub review_paths: Vec<String>,
    #[serde(default)]
    pub protected_paths: Vec<String>,
    #[serde(default)]
    pub native_relocation: Option<NativeRelocationRule>,
    #[serde(default)]
    pub relocatable_subfolders: Vec<String>,
    #[serde(default)]
    pub env_home: Option<String>,
    #[serde(default)]
    pub extra_roots: Vec<String>,
    #[serde(default)]
    pub config_files: Vec<String>,
    #[serde(default)]
    pub config_format: Option<String>,
    #[serde(default)]
    pub mcp_disable: Option<String>,
    #[serde(default)]
    pub session_roots: Vec<String>,
    #[serde(default)]
    pub rules_files: Vec<String>,
    #[serde(default)]
    pub ignore_files: Vec<String>,
}

fn default_rule_category() -> ItemCategory {
    ItemCategory::AiAgent
}

/// Signed rules manifest bundled with Unclog and updatable remotely.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RulesBundle {
    pub schema_version: u32,
    pub version: String,
    pub updated_at: String,
    #[serde(default)]
    pub signature: Option<String>,
    #[serde(default)]
    pub public_key_id: Option<String>,
    pub agents: Vec<RuleDefinition>,
}

/// Result of clicking "Refresh Rules".
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RulesRefreshResult {
    pub current_version: String,
    pub updated: bool,
    pub signature_verified: bool,
    pub source: String,
    pub message: String,
}

/// Redacted diagnostic bundle for user bug reports.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticExportResult {
    pub redacted_log: String,
    pub line_count: usize,
    pub generated_at: String,
}

/// One masked secret hit. The raw secret is never returned over IPC.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SecretFinding {
    pub id: String,
    pub surface: String,
    pub tool: String,
    pub provider: String,
    pub path: String,
    pub line: u32,
    pub masked: String,
    pub remediation: String,
}

/// Read-only secret scan across local AI configs, project files, and git diffs.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SecretScanReport {
    pub findings: Vec<SecretFinding>,
    pub files_scanned: u32,
    pub files_missing: Vec<String>,
    pub warnings: Vec<String>,
    pub scanned_at: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct TokenTaxItem {
    pub tool: String,
    pub kind: String,
    pub name: String,
    pub path: String,
    pub enabled: bool,
    pub estimated_tokens: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct TokenTaxReport {
    pub items: Vec<TokenTaxItem>,
    pub total_tokens: u32,
    pub context_percent_200k: u32,
    pub missing_ignores: Vec<String>,
    pub warnings: Vec<String>,
    pub scanned_at: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct McpProfile {
    pub name: String,
    pub disabled_servers: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SessionHit {
    pub id: String,
    pub tool: String,
    pub path: String,
    pub title: String,
    pub snippet: String,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SessionIndexReport {
    pub indexed: u32,
    pub tools: Vec<String>,
    pub warnings: Vec<String>,
    pub db_path: String,
    pub indexed_at: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct HandoffBrief {
    pub source_tool: String,
    pub source_path: String,
    pub markdown: String,
    pub estimated_tokens: u32,
    pub generated_at: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct QuotaBurnReport {
    pub window_hours: u32,
    pub events: u32,
    pub estimated_tokens: u32,
    pub hottest_tool: String,
    pub loop_alerts: Vec<String>,
    pub token_killers: Vec<String>,
    pub warnings: Vec<String>,
    pub scanned_at: String,
    #[serde(default)]
    pub by_tool: Vec<String>,
    #[serde(default)]
    pub velocity_tokens_per_min: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    pub id: String,
    pub created_at: String,
    pub file_count: u32,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WorktreeInfo {
    pub path: String,
    pub branch: String,
    pub dirty_files: u32,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SyncPreview {
    pub target: String,
    pub action: String,
    pub preview: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CompressPreview {
    pub path: String,
    pub bytes: u64,
    pub command_preview: String,
}
