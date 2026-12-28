pub mod broadcast;
pub mod coldcompress;
pub mod compress;
pub mod datadir;
#[cfg(test)]
mod fixtures;
pub mod mcpapply;
pub mod parseconf;
pub mod procutil;
pub mod quota;
pub mod registry;
pub mod relocator;
pub mod rulesync;
pub mod safety;
pub mod scanner;
pub mod secrets;
pub mod sessions;
pub mod timemachine;
pub mod tokenizer;
pub mod tokenxray;
pub mod types;
pub mod worktrees;
pub mod wslconfig;

use chrono::Utc;
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Mutex,
};
use types::*;

struct AppState {
    custom_folders: Mutex<Vec<PathBuf>>,
    last_scan_warnings: Mutex<Vec<String>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            custom_folders: Mutex::new(Vec::new()),
            last_scan_warnings: Mutex::new(Vec::new()),
        }
    }
}

fn strip_extended_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

fn measure_path_bytes(path: &Path) -> u64 {
    let Ok(checked) = safety::paths::checked(path) else {
        return 0;
    };
    let Ok(meta) = fs::symlink_metadata(&checked) else {
        return 0;
    };
    if safety::paths::blocked(meta.file_attributes()) {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(&checked)
        .follow_links(false)
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|e| {
            fs::symlink_metadata(e.path())
                .is_ok_and(|m| !safety::paths::blocked(m.file_attributes()))
        })
        .flatten()
    {
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

fn custom_folder_item(path: &Path) -> DetectedItem {
    let clean_path = strip_extended_prefix(path);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| clean_path.clone());
    DetectedItem {
        id: format!("custom::{}", clean_path.to_ascii_lowercase()),
        app_id: "custom".to_string(),
        app_name: name,
        category: ItemCategory::CustomFolder,
        path: clean_path,
        relative_label: "Custom Folder".to_string(),
        size_bytes: measure_path_bytes(path),
        tier: SafetyTier::Amber,
        lock_status: LockStatus::Unlocked,
        reclaim_strategy: ReclaimStrategy::Protected,
        is_unknown_radar: false,
        session_count: None,
        inactive_days: None,
        orphaned: false,
        native_env_var: None,
        reason: "User-added custom folder. Review only until it is added to rules.json."
            .to_string(),
    }
}

fn is_custom_target(state: &AppState, target: &CleanupTarget) -> bool {
    let Ok(guard) = state.custom_folders.lock() else {
        return false;
    };
    guard.iter().any(|folder| {
        strip_extended_prefix(folder).eq_ignore_ascii_case(&target.path)
            || folder.to_string_lossy().eq_ignore_ascii_case(&target.path)
    })
}

fn recount_scan_totals(report: &mut ScanReport) {
    let mut green = 0u64;
    let mut amber = 0u64;
    let mut red = 0u64;
    for item in &report.items {
        if item.reclaim_strategy == ReclaimStrategy::Protected {
            red = red.saturating_add(item.size_bytes);
            continue;
        }
        match item.tier {
            SafetyTier::Green => green = green.saturating_add(item.size_bytes),
            SafetyTier::Amber => amber = amber.saturating_add(item.size_bytes),
            SafetyTier::Red => red = red.saturating_add(item.size_bytes),
        }
    }
    report.green_reclaimable_bytes = green;
    report.amber_reclaimable_bytes = amber;
    report.protected_bytes = red;
    report.total_reclaimable_bytes = green.saturating_add(amber);
}

fn cleanup_outcome(
    target: &CleanupTarget,
    reclaimed_bytes: u64,
    files_affected: u64,
    skipped_reason: Option<String>,
    error: Option<String>,
) -> CleanupItemOutcome {
    cleanup_outcome_with_quarantine(
        target,
        reclaimed_bytes,
        files_affected,
        None,
        skipped_reason,
        error,
    )
}

fn cleanup_outcome_with_quarantine(
    target: &CleanupTarget,
    reclaimed_bytes: u64,
    files_affected: u64,
    quarantine_id: Option<String>,
    skipped_reason: Option<String>,
    error: Option<String>,
) -> CleanupItemOutcome {
    CleanupItemOutcome {
        item_id: target.item_id.clone(),
        path: target.path.clone(),
        mode: target.mode,
        reclaimed_bytes,
        files_affected,
        quarantine_id,
        skipped_reason,
        error,
    }
}

fn quarantine_vault_dir() -> Result<PathBuf, String> {
    datadir::quarantine_dir()
}

fn project_or_cwd(project_path: Option<String>) -> Result<PathBuf, String> {
    let raw = project_path
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    safety::paths::checked(&raw).map_err(|e| format!("Project path blocked: {e}"))
}

fn load_quarantine_from_disk() -> Result<Vec<QuarantineEntry>, String> {
    let vault = quarantine_vault_dir()?;
    if !vault.exists() {
        return Ok(Vec::new());
    }
    let checked =
        safety::paths::checked(&vault).map_err(|e| format!("quarantine vault blocked: {e}"))?;
    let mut entries = Vec::new();
    for dirent in fs::read_dir(&checked).map_err(|e| e.to_string())? {
        let dirent = dirent.map_err(|e| e.to_string())?;
        let path = dirent.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".json") || name.ends_with(".restored.json") {
            continue;
        }
        let checked_file = safety::paths::within(&checked, &path)
            .map_err(|e| format!("quarantine manifest blocked: {e}"))?;
        let file = fs::File::open(&checked_file).map_err(|e| e.to_string())?;
        let mut record: QuarantineEntry = serde_json::from_reader(file)
            .map_err(|e| format!("invalid quarantine manifest: {e}"))?;
        let restored_marker = checked.join(format!("{}.restored.json", record.id));
        if restored_marker.exists() {
            record.restored = true;
        }
        entries.push(record);
    }
    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(entries)
}

fn build_drive_list(warnings: &mut Vec<String>) -> Vec<DriveInfo> {
    match safety::drives::drive_info() {
        Ok(drives) => drives,
        Err(e) => {
            warnings.push(format!("Could not enumerate fixed drives: {e}"));
            Vec::new()
        }
    }
}

#[tauri::command(async)]
fn get_rules_bundle() -> Result<RulesBundle, String> {
    scanner::rules().map_err(|e| format!("failed to load bundled rules.json: {e}"))
}

#[tauri::command(async)]
fn refresh_rules() -> Result<RulesRefreshResult, String> {
    let bundle = get_rules_bundle()?;
    Ok(RulesRefreshResult {
        current_version: bundle.version,
        updated: false,
        signature_verified: bundle.signature.is_some(),
        source: "bundled-local-manifest".to_string(),
        message: "Using the bundled local rules manifest. Unclog does not download rules or send data over the internet."
            .to_string(),
    })
}

#[tauri::command(async)]
fn add_custom_folder(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<DetectedItem, String> {
    let candidate = PathBuf::from(&path);
    let checked = safety::paths::checked(&candidate)
        .map_err(|e| format!("Invalid or cloud-only folder path: {e}"))?;
    if !checked.is_dir() {
        return Err("Selected path must be a directory.".to_string());
    }

    let mut guard = state
        .custom_folders
        .lock()
        .map_err(|_| "custom folder lock poisoned".to_string())?;
    if !guard.iter().any(|p| p == &checked) {
        guard.push(checked.clone());
    }
    drop(guard);

    Ok(custom_folder_item(&checked))
}

#[tauri::command(async)]
fn scan_system(state: tauri::State<'_, AppState>) -> Result<ScanReport, String> {
    let _ = safety::cleanup::purge_expired();
    let mut report = scanner::scan().map_err(|e| format!("Scan failed: {e}"))?;

    let custom_guard = state
        .custom_folders
        .lock()
        .map_err(|_| "custom folder lock poisoned".to_string())?;
    for folder in custom_guard.iter() {
        if folder.exists() {
            let item = custom_folder_item(folder);
            if !report.items.iter().any(|existing| existing.id == item.id) {
                report.items.push(item);
            }
        }
    }
    drop(custom_guard);

    report
        .items
        .sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    report
        .unknown_radar_items
        .sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    recount_scan_totals(&mut report);

    let mut warnings = state
        .last_scan_warnings
        .lock()
        .map_err(|_| "scan warning lock poisoned".to_string())?;
    *warnings = report.warnings.clone();
    drop(warnings);

    safety::cleanup::remember_scan(report.clone());
    Ok(report)
}

#[tauri::command(async)]
fn preview_or_run_cleanup(
    request: CleanupRequest,
    state: tauri::State<'_, AppState>,
) -> Result<CleanupResult, String> {
    let mut outcomes = Vec::new();
    let mut errors = Vec::new();
    let mut total_reclaimed = 0u64;
    let mut total_files = 0u64;

    for target in &request.targets {
        if target.item_id.starts_with("radar:") || target.item_id.starts_with("radar::") {
            let msg = "Unknown radar items stay review-only until they are added to rules.json."
                .to_string();
            outcomes.push(cleanup_outcome(target, 0, 0, Some(msg.clone()), None));
            continue;
        }

        if (target.mode == CleanupMode::ZstdQuarantine
            || target.mode == CleanupMode::PnpmStorePrune)
            && !request.allow_amber
        {
            outcomes.push(cleanup_outcome(
                target,
                0,
                0,
                Some("Amber review confirmation required.".to_string()),
                None,
            ));
            continue;
        }

        if is_custom_target(&state, target) {
            let msg =
                "Custom folders stay review-only until they are added to rules.json.".to_string();
            outcomes.push(cleanup_outcome(target, 0, 0, Some(msg), None));
            continue;
        }

        if request.dry_run {
            let preview = if target.mode == CleanupMode::PnpmStorePrune {
                Ok((target.expected_bytes, 0))
            } else {
                safety::cleanup::preview(target, request.allow_amber)
                    .map(|files| {
                        let bytes = scanner::unique_bytes(Path::new(&target.path))
                            .unwrap_or_else(|_| files.iter().map(|(_, size)| *size).sum());
                        (bytes, files.len() as u64)
                    })
                    .map_err(|e| e.to_string())
            };

            match preview {
                Ok((bytes, files)) => {
                    total_reclaimed = total_reclaimed.saturating_add(bytes);
                    total_files = total_files.saturating_add(files);
                    outcomes.push(cleanup_outcome(target, bytes, files, None, None));
                }
                Err(e) => {
                    let msg = format!("Preview blocked for {}: {e}", target.path);
                    errors.push(msg.clone());
                    outcomes.push(cleanup_outcome(target, 0, 0, None, Some(msg)));
                }
            }
            continue;
        }

        let preview_files = if target.mode == CleanupMode::PnpmStorePrune {
            0
        } else {
            safety::cleanup::preview(target, request.allow_amber)
                .map(|files| files.len() as u64)
                .unwrap_or(0)
        };
        match safety::cleanup::execute(target, request.allow_amber) {
            Ok(entry) => {
                let reclaimed = entry
                    .as_ref()
                    .map(|record| {
                        record
                            .original_bytes
                            .saturating_sub(record.compressed_bytes)
                    })
                    .unwrap_or(target.expected_bytes);
                total_reclaimed = total_reclaimed.saturating_add(reclaimed);
                total_files = total_files.saturating_add(preview_files);
                outcomes.push(cleanup_outcome_with_quarantine(
                    target,
                    reclaimed,
                    preview_files,
                    entry.map(|record| record.id),
                    None,
                    None,
                ));
            }
            Err(e) => {
                let msg = format!("Cleanup blocked for {}: {e}", target.path);
                errors.push(msg.clone());
                outcomes.push(cleanup_outcome(target, 0, 0, None, Some(msg)));
            }
        }
    }

    Ok(CleanupResult {
        dry_run: request.dry_run,
        total_reclaimed_bytes: total_reclaimed,
        files_affected: total_files,
        outcomes,
        errors,
        executed_at: Utc::now().to_rfc3339(),
    })
}

#[tauri::command(async)]
fn list_quarantine() -> Result<Vec<QuarantineEntry>, String> {
    let _ = safety::cleanup::purge_expired();
    load_quarantine_from_disk()
}

#[tauri::command(async)]
fn restore_quarantine_entry(id: String) -> Result<QuarantineEntry, String> {
    safety::cleanup::restore(&id).map_err(|e| format!("Quarantine restore failed: {e}"))
}

#[tauri::command(async)]
fn plan_relocation(request: RelocationRequest) -> Result<RelocationPlan, String> {
    let mut warnings = Vec::new();
    let drives = build_drive_list(&mut warnings);
    let system_encrypted = drives
        .iter()
        .find(|d| d.is_system_drive)
        .is_some_and(|d| d.bitlocker_status == BitLockerStatus::Encrypted);

    let dest_char = request
        .destination_drive
        .as_deref()
        .and_then(|s| s.chars().next())
        .map(|c| c.to_ascii_uppercase());

    let dest_drive = dest_char.and_then(|ch| {
        let key = format!("{ch}:");
        drives.iter().find(|d| d.drive_letter == key).cloned()
    });

    let bitlocker_warning = match &dest_drive {
        Some(d) if d.bitlocker_status != BitLockerStatus::Encrypted => Some(if system_encrypted {
            format!(
                "C: is BitLocker encrypted, while {} encryption is not confirmed. Only move non-sensitive caches/models or confirm unprotected destination.",
                d.drive_letter
            )
        } else {
            format!(
                "{} encryption is not confirmed. Confirm the unprotected destination before relocating.",
                d.drive_letter
            )
        }),
        _ => None,
    };

    match request.kind {
        RelocationKind::WslCompact => {
            let distro = request
                .distro_name
                .clone()
                .ok_or_else(|| "Missing WSL distro name.".to_string())?;
            let (disk, size, _) = relocator::wsl::preview(&distro, None)
                .map_err(|e| format!("WSL2 preview failed: {e}"))?;
            Ok(RelocationPlan {
                kind: RelocationKind::WslCompact,
                target_id: request.target_id,
                label: format!("Compact WSL2 VHDX ({distro})"),
                source_path: strip_extended_prefix(&disk),
                destination_path: None,
                env_var: None,
                distro_name: Some(distro),
                estimated_bytes: size / 4,
                destination_free_bytes: None,
                requires_shutdown: true,
                bitlocker_warning: None,
                warnings: vec![
                    "Runs `wsl --shutdown` before compacting ext4.vhdx via Optimize-VHD / diskpart."
                        .to_string(),
                ],
                can_execute: true,
                blocking_reason: None,
            })
        }
        RelocationKind::WslMove => {
            let distro = request
                .distro_name
                .clone()
                .ok_or_else(|| "Missing WSL distro name.".to_string())?;
            let ch = dest_char.ok_or_else(|| "Missing destination drive letter.".to_string())?;
            match relocator::wsl::preview(&distro, Some(ch)) {
                Ok((disk, size, target)) => Ok(RelocationPlan {
                    kind: RelocationKind::WslMove,
                    target_id: request.target_id,
                    label: format!("Move WSL2 `{distro}` to {ch}:"),
                    source_path: strip_extended_prefix(&disk),
                    destination_path: target.map(|p| strip_extended_prefix(&p)),
                    env_var: None,
                    distro_name: Some(distro),
                    estimated_bytes: size,
                    destination_free_bytes: dest_drive.as_ref().map(|d| d.free_bytes),
                    requires_shutdown: true,
                    bitlocker_warning,
                    warnings,
                    can_execute: true,
                    blocking_reason: None,
                }),
                Err(e) => Ok(RelocationPlan {
                    kind: RelocationKind::WslMove,
                    target_id: request.target_id,
                    label: format!("Move WSL2 `{distro}` to {ch}:"),
                    source_path: String::new(),
                    destination_path: None,
                    env_var: None,
                    distro_name: Some(distro),
                    estimated_bytes: 0,
                    destination_free_bytes: dest_drive.as_ref().map(|d| d.free_bytes),
                    requires_shutdown: true,
                    bitlocker_warning,
                    warnings,
                    can_execute: false,
                    blocking_reason: Some(e.to_string()),
                }),
            }
        }
        RelocationKind::NativeEnvVar => {
            let env_var = request
                .env_var
                .clone()
                .ok_or_else(|| "Missing environment variable key.".to_string())?;
            let ch = dest_char.ok_or_else(|| "Missing destination drive letter.".to_string())?;
            let (rel, folder_name) = match env_var.as_str() {
                "OLLAMA_MODELS" => (r".ollama\models", "ollama"),
                "CARGO_HOME" => (".cargo", "cargo"),
                "HF_HOME" => (r".cache\huggingface", "huggingface"),
                "CLAUDE_CONFIG_DIR" => (".claude", "claude"),
                _ => return Err(format!("Unsupported native env var `{env_var}`.")),
            };
            let home =
                std::env::var("USERPROFILE").map_err(|_| "USERPROFILE not set".to_string())?;
            let src = PathBuf::from(&home).join(rel);
            let bytes = measure_path_bytes(&src);
            let dest_free = dest_drive.as_ref().map(|d| d.free_bytes);
            let has_space = dest_free.is_some_and(|free| safety::drives::enough_space(free, bytes));
            let dest = datadir::data_dir().ok().map(|base| base.join(folder_name));
            let dest_on_drive = dest.as_ref().is_some_and(|path| {
                path.to_string_lossy()
                    .chars()
                    .next()
                    .map(|letter| letter.to_ascii_uppercase())
                    == Some(ch)
            });
            let blocking_reason = if !src.exists() {
                Some("Source folder does not exist on C:.".to_string())
            } else if dest.is_none() {
                Some("Unclog data folder is not configured.".to_string())
            } else if !dest_on_drive {
                Some(
                    "Configured Unclog data folder is not on the selected destination drive."
                        .to_string(),
                )
            } else if !has_space {
                Some("Destination drive needs at least 1.2x free space.".to_string())
            } else {
                None
            };
            Ok(RelocationPlan {
                kind: RelocationKind::NativeEnvVar,
                target_id: request.target_id,
                label: format!("Native Tier 1 Move via `{env_var}` -> {ch}:"),
                source_path: strip_extended_prefix(&src),
                destination_path: dest.map(|path| strip_extended_prefix(&path)),
                env_var: Some(env_var),
                distro_name: None,
                estimated_bytes: bytes,
                destination_free_bytes: dest_free,
                requires_shutdown: false,
                bitlocker_warning,
                warnings: vec![
                    "Verifies byte-for-byte copy, writes rollback journal, and retains C: source until you confirm."
                        .to_string(),
                ],
                can_execute: blocking_reason.is_none(),
                blocking_reason,
            })
        }
        RelocationKind::ColdCompress => Ok(RelocationPlan {
            kind: RelocationKind::ColdCompress,
            target_id: request.target_id,
            label: "In-place zstd cold transcript compression (Single-Drive Mode)".to_string(),
            source_path: String::new(),
            destination_path: None,
            env_var: None,
            distro_name: None,
            estimated_bytes: 0,
            destination_free_bytes: None,
            requires_shutdown: false,
            bitlocker_warning: None,
            warnings: coldcompress::preview().unwrap_or_else(|e| vec![e]),
            can_execute: true,
            blocking_reason: None,
        }),
    }
}

#[tauri::command(async)]
fn discard_relocation_rollback(env_var: String) -> Result<u64, String> {
    relocator::env_mover::discard_rollback(&env_var)
        .map_err(|e| format!("Rollback copy deletion failed: {e}"))
}

#[tauri::command(async)]
fn execute_relocation(request: RelocationRequest) -> Result<RelocationResult, String> {
    if request.dry_run {
        let plan = plan_relocation(request.clone())?;
        return Ok(RelocationResult {
            dry_run: true,
            kind: plan.kind,
            target_id: plan.target_id,
            source_path: plan.source_path,
            destination_path: plan.destination_path,
            moved_bytes: plan.estimated_bytes,
            reclaimed_bytes: if plan.kind == RelocationKind::NativeEnvVar {
                0
            } else {
                plan.estimated_bytes
            },
            rollback_journal_path: None,
            warnings: plan.warnings,
            error: plan.blocking_reason,
            executed_at: Utc::now().to_rfc3339(),
        });
    }

    let dest_char = request
        .destination_drive
        .as_deref()
        .and_then(|s| s.chars().next())
        .map(|c| c.to_ascii_uppercase());

    match request.kind {
        RelocationKind::NativeEnvVar => {
            let env_var = request
                .env_var
                .clone()
                .ok_or_else(|| "Missing env var key.".to_string())?;
            let ch = dest_char.ok_or_else(|| "Missing destination drive.".to_string())?;
            let bytes =
                relocator::env_mover::relocate(&env_var, ch, request.allow_unprotected_destination)
                    .map_err(|e| format!("Native env relocation failed: {e}"))?;
            Ok(RelocationResult {
                dry_run: false,
                kind: RelocationKind::NativeEnvVar,
                target_id: request.target_id,
                source_path: env_var.clone(),
                destination_path: datadir::data_dir()
                    .ok()
                    .map(|path| strip_extended_prefix(&path)),
                moved_bytes: bytes,
                reclaimed_bytes: 0,
                rollback_journal_path: datadir::data_dir().ok().map(|path| {
                    format!("{}\\*.rollback.jsonl", strip_extended_prefix(&path))
                }),
                warnings: vec![
                    "C: rollback copy retained. Confirm deletion separately to reclaim space. Restart open terminals/IDEs so they inherit the updated user environment variable."
                        .to_string(),
                ],
                error: None,
                executed_at: Utc::now().to_rfc3339(),
            })
        }
        RelocationKind::WslCompact => {
            let distro = request
                .distro_name
                .clone()
                .ok_or_else(|| "Missing WSL distro name.".to_string())?;
            relocator::wsl::compact(&distro).map_err(|e| format!("WSL2 compaction failed: {e}"))?;
            Ok(RelocationResult {
                dry_run: false,
                kind: RelocationKind::WslCompact,
                target_id: request.target_id,
                source_path: distro,
                destination_path: None,
                moved_bytes: 0,
                reclaimed_bytes: 0,
                rollback_journal_path: None,
                warnings: vec!["Re-scan drives to see updated VHDX footprint.".to_string()],
                error: None,
                executed_at: Utc::now().to_rfc3339(),
            })
        }
        RelocationKind::WslMove => {
            let distro = request
                .distro_name
                .clone()
                .ok_or_else(|| "Missing WSL distro name.".to_string())?;
            let ch = dest_char.ok_or_else(|| "Missing destination drive.".to_string())?;
            relocator::wsl::move_distro(&distro, ch, request.allow_unprotected_destination)
                .map_err(|e| format!("WSL2 move failed: {e}"))?;
            Ok(RelocationResult {
                dry_run: false,
                kind: RelocationKind::WslMove,
                target_id: request.target_id,
                source_path: distro.clone(),
                destination_path: datadir::data_dir()
                    .ok()
                    .map(|path| strip_extended_prefix(&path.join("WSL").join(&distro))),
                moved_bytes: 0,
                reclaimed_bytes: 0,
                rollback_journal_path: None,
                warnings: vec![
                    "WSL2 distribution relocated cleanly via `wsl --manage --move`.".to_string(),
                ],
                error: None,
                executed_at: Utc::now().to_rfc3339(),
            })
        }
        RelocationKind::ColdCompress => {
            let moved = coldcompress::apply()?;
            Ok(RelocationResult {
                dry_run: false,
                kind: RelocationKind::ColdCompress,
                target_id: request.target_id,
                source_path: "transcripts older than 30 days".to_string(),
                destination_path: datadir::join("cold-transcripts")
                    .ok()
                    .map(|path| strip_extended_prefix(&path)),
                moved_bytes: 0,
                reclaimed_bytes: 0,
                rollback_journal_path: None,
                warnings: vec![format!(
                    "Compressed {moved} cold transcripts into the Unclog data folder. Restore is available from the same folder."
                )],
                error: None,
                executed_at: Utc::now().to_rfc3339(),
            })
        }
    }
}

#[tauri::command(async)]
fn scan_secrets(project_path: Option<String>) -> Result<SecretScanReport, String> {
    let project = project_or_cwd(project_path)?;
    secrets::scan(Some(project.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
fn preview_secret_remediation(project_path: Option<String>) -> Result<Vec<String>, String> {
    let project = project_or_cwd(project_path)?;
    secrets::preview_remediation(Some(project.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
fn apply_secret_remediation(project_path: Option<String>) -> Result<Vec<String>, String> {
    let project = project_or_cwd(project_path)?;
    secrets::apply_remediation(Some(project.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
fn rollback_secret_remediation() -> Result<String, String> {
    secrets::rollback_remediation()
}

#[tauri::command(async)]
fn scan_token_tax(project_path: Option<String>) -> Result<TokenTaxReport, String> {
    let project = project_or_cwd(project_path)?;
    tokenxray::scan(Some(project.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
fn list_mcp_profiles() -> Result<Vec<McpProfile>, String> {
    tokenxray::list_profiles()
}

#[tauri::command(async)]
fn save_mcp_profile(profile: McpProfile) -> Result<Vec<McpProfile>, String> {
    tokenxray::save_profile(profile)
}

#[tauri::command(async)]
fn preview_mcp_profile(profile_name: String) -> Result<Vec<String>, String> {
    mcpapply::preview(&profile_name)
}

#[tauri::command(async)]
fn apply_mcp_profile(profile_name: String) -> Result<Vec<String>, String> {
    mcpapply::apply(&profile_name)
}

#[tauri::command(async)]
fn rollback_mcp_profile() -> Result<Vec<String>, String> {
    mcpapply::rollback()
}

#[tauri::command(async)]
fn rebuild_session_index() -> Result<SessionIndexReport, String> {
    sessions::rebuild_index()
}

#[tauri::command(async)]
fn search_sessions(query: String) -> Result<Vec<SessionHit>, String> {
    sessions::search(&query)
}

#[tauri::command(async)]
fn generate_handoff(project_path: Option<String>) -> Result<HandoffBrief, String> {
    let project = project_or_cwd(project_path)?;
    sessions::handoff(Some(project.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
fn generate_handoff_selected(
    project_path: Option<String>,
    source_tool: Option<String>,
    session_id: Option<String>,
    token_budget: Option<u32>,
) -> Result<HandoffBrief, String> {
    let project = project_or_cwd(project_path)?;
    sessions::handoff_selected(
        Some(project.to_string_lossy().into_owned()),
        source_tool,
        session_id,
        token_budget.unwrap_or(1200),
    )
}

#[tauri::command(async)]
fn open_session(id: String) -> Result<String, String> {
    sessions::open_session(&id)
}

#[tauri::command(async)]
fn export_session(id: String) -> Result<String, String> {
    sessions::export_session(&id)
}

#[tauri::command(async)]
fn scan_quota_burn(
    app: tauri::AppHandle,
    project_path: Option<String>,
) -> Result<QuotaBurnReport, String> {
    let project = project_or_cwd(project_path)?;
    let report = quota::scan(Some(project.to_string_lossy().into_owned()))?;
    if !report.loop_alerts.is_empty() {
        quota::notify_loops(&report.loop_alerts);
        use tauri_plugin_notification::NotificationExt;
        if let Some(alert) = report.loop_alerts.first() {
            let _ = app
                .notification()
                .builder()
                .title("Unclog runaway loop")
                .body(alert)
                .show();
        }
    }
    Ok(report)
}

#[tauri::command(async)]
fn preview_token_killer_fix(
    project_path: Option<String>,
    killer: String,
) -> Result<String, String> {
    quota::preview_token_killer_fix(&project_or_cwd(project_path)?, &killer)
}

#[tauri::command(async)]
fn apply_token_killer_fix(project_path: Option<String>, killer: String) -> Result<String, String> {
    quota::apply_token_killer_fix(&project_or_cwd(project_path)?, &killer)
}

#[tauri::command(async)]
fn create_snapshot(project_path: Option<String>) -> Result<SnapshotInfo, String> {
    let project = project_or_cwd(project_path)?;
    timemachine::create(&project)
}

#[tauri::command(async)]
fn list_snapshots() -> Result<Vec<SnapshotInfo>, String> {
    timemachine::list()
}

#[tauri::command(async)]
fn preview_snapshot_restore(
    snapshot_id: String,
    project_path: Option<String>,
) -> Result<Vec<String>, String> {
    let project = project_or_cwd(project_path)?;
    timemachine::preview_restore(&snapshot_id, &project)
}

#[tauri::command(async)]
fn restore_snapshot(snapshot_id: String, project_path: Option<String>) -> Result<u32, String> {
    let project = project_or_cwd(project_path)?;
    timemachine::restore_to(&snapshot_id, &project, None)
}

#[tauri::command(async)]
fn list_worktrees(project_path: Option<String>) -> Result<Vec<WorktreeInfo>, String> {
    let project = project_or_cwd(project_path)?;
    worktrees::list(&project)
}

#[tauri::command(async)]
fn preview_worktree(
    project_path: Option<String>,
    name: String,
    base_branch: Option<String>,
    copy_files: Option<Vec<String>>,
) -> Result<String, String> {
    let project = project_or_cwd(project_path)?;
    worktrees::preview_create(
        &project,
        &name,
        base_branch.as_deref().unwrap_or("HEAD"),
        &copy_files.unwrap_or_else(|| vec![".env".into(), ".env.local".into()]),
    )
}

#[tauri::command(async)]
fn worktree_overlap_warning(project_path: Option<String>) -> Result<String, String> {
    let project = project_or_cwd(project_path)?;
    Ok(worktrees::overlap_warning(&project))
}

#[tauri::command(async)]
fn create_worktree(
    project_path: Option<String>,
    name: String,
    base_branch: Option<String>,
    copy_files: Option<Vec<String>>,
) -> Result<WorktreeInfo, String> {
    let project = project_or_cwd(project_path)?;
    worktrees::create(
        &project,
        &name,
        base_branch.as_deref().unwrap_or("HEAD"),
        &copy_files.unwrap_or_else(|| vec![".env".into(), ".env.local".into()]),
    )
}

#[tauri::command(async)]
fn preview_worktree_merge(project_path: Option<String>, name: String) -> Result<String, String> {
    worktrees::preview_merge(&project_or_cwd(project_path)?, &name)
}

#[tauri::command(async)]
fn merge_worktree(project_path: Option<String>, name: String) -> Result<String, String> {
    worktrees::merge_back(&project_or_cwd(project_path)?, &name)
}

#[tauri::command(async)]
fn preview_worktree_discard(project_path: Option<String>, name: String) -> Result<String, String> {
    worktrees::preview_discard(&project_or_cwd(project_path)?, &name)
}

#[tauri::command(async)]
fn discard_worktree(project_path: Option<String>, name: String) -> Result<String, String> {
    worktrees::discard(&project_or_cwd(project_path)?, &name)
}

#[tauri::command(async)]
fn launch_worktree(path: String, tool: String) -> Result<String, String> {
    worktrees::launch(Path::new(&path), &tool)
}

#[tauri::command(async)]
fn preview_rules_sync(
    project_path: Option<String>,
    master: Option<String>,
    ignore_master: Option<String>,
    git_exclude: Option<bool>,
    sync_skills: Option<bool>,
) -> Result<Vec<SyncPreview>, String> {
    let project = project_or_cwd(project_path)?;
    rulesync::preview_with(
        &project,
        &rulesync::SyncOptions {
            master: master.unwrap_or_else(|| "AGENTS.md".to_string()),
            ignore_master,
            git_exclude: git_exclude.unwrap_or(false),
            sync_skills: sync_skills.unwrap_or(true),
        },
    )
}

#[tauri::command(async)]
fn apply_rules_sync(
    project_path: Option<String>,
    master: Option<String>,
    ignore_master: Option<String>,
    git_exclude: Option<bool>,
    sync_skills: Option<bool>,
) -> Result<Vec<String>, String> {
    let project = project_or_cwd(project_path)?;
    rulesync::apply_with(
        &project,
        &rulesync::SyncOptions {
            master: master.unwrap_or_else(|| "AGENTS.md".to_string()),
            ignore_master,
            git_exclude: git_exclude.unwrap_or(false),
            sync_skills: sync_skills.unwrap_or(true),
        },
    )
}

#[tauri::command(async)]
fn preview_lzx_compress(path: String) -> Result<CompressPreview, String> {
    compress::preview(Path::new(&path))
}

#[tauri::command(async)]
fn apply_lzx_compress(path: String) -> Result<String, String> {
    compress::compress(Path::new(&path))
}

#[tauri::command(async)]
fn undo_lzx_compress(path: String) -> Result<String, String> {
    compress::decompress(Path::new(&path))
}

#[tauri::command]
fn get_data_dir() -> Result<String, String> {
    datadir::data_dir().map(|path| path.to_string_lossy().into_owned())
}

#[tauri::command]
fn set_data_dir(path: String) -> Result<String, String> {
    datadir::set_data_dir(Path::new(&path)).map(|value| value.to_string_lossy().into_owned())
}

#[tauri::command(async)]
fn snapshot_file_diff(
    snapshot_id: String,
    project_path: Option<String>,
    relative: String,
) -> Result<String, String> {
    timemachine::file_diff(&snapshot_id, &project_or_cwd(project_path)?, &relative)
}

#[tauri::command(async)]
fn read_wsl_ram() -> Result<String, String> {
    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut total = 0u64;
    let mut found = false;
    for process in system.processes().values() {
        let name = process.name().to_string_lossy();
        if name.eq_ignore_ascii_case("vmmemWSL") || name.eq_ignore_ascii_case("vmmem") {
            total = total.saturating_add(process.memory());
            found = true;
        }
    }
    if found {
        Ok(format!("vmmemWSL is using {total} bytes of RAM."))
    } else {
        Ok("vmmemWSL is not running.".to_string())
    }
}

#[tauri::command(async)]
fn read_wslconfig() -> Result<String, String> {
    wslconfig::read()
}

#[tauri::command(async)]
fn preview_wslconfig(memory: String, processors: String) -> Result<String, String> {
    wslconfig::preview(&memory, &processors)
}

#[tauri::command(async)]
fn apply_wslconfig(memory: String, processors: String) -> Result<String, String> {
    wslconfig::apply(&memory, &processors)
}

#[tauri::command(async)]
fn preview_cold_compress() -> Result<Vec<String>, String> {
    coldcompress::preview()
}

#[tauri::command(async)]
fn apply_cold_compress() -> Result<u32, String> {
    coldcompress::apply()
}

#[tauri::command(async)]
fn restore_cold_compress(id: String) -> Result<String, String> {
    coldcompress::restore(&id)
}

#[tauri::command(async)]
fn export_diagnostic_log(
    state: tauri::State<'_, AppState>,
) -> Result<DiagnosticExportResult, String> {
    let rules = get_rules_bundle()?;
    let user = std::env::var("USERNAME").unwrap_or_default();
    let home = std::env::var("USERPROFILE").unwrap_or_default();

    let redact = |input: &str| -> String {
        let mut s = input.to_string();
        if !home.is_empty() {
            s = s.replace(&home, "%USERPROFILE%");
        }
        if !user.is_empty() {
            s = s.replace(&user, "<REDACTED_USER>");
        }
        secrets::scrub(&s)
    };

    let mut lines = vec![
        "Unclog Diagnostic Report — fully local, fully free".to_string(),
        format!("Generated: {}", Utc::now().to_rfc3339()),
        format!(
            "Rules Version: {} (schema v{})",
            rules.version, rules.schema_version
        ),
        format!("Tracked Rule Definitions: {}", rules.agents.len()),
    ];

    if let Ok(drives) = safety::drives::drive_info() {
        for drive in drives {
            lines.push(format!(
                "Drive {} free={}B total={}B ntfs={} bitlocker={:?}",
                drive.drive_letter,
                drive.free_bytes,
                drive.total_bytes,
                drive.is_ntfs,
                drive.bitlocker_status
            ));
        }
    }

    let warn_guard = state
        .last_scan_warnings
        .lock()
        .map_err(|_| "scan warning lock poisoned".to_string())?;
    if warn_guard.is_empty() {
        lines.push("Last Scan Warnings: none".to_string());
    } else {
        for warning in warn_guard.iter() {
            lines.push(format!("Warning: {}", redact(warning)));
        }
    }
    drop(warn_guard);

    let redacted_log = lines.join("\n");
    Ok(DiagnosticExportResult {
        line_count: lines.len(),
        redacted_log,
        generated_at: Utc::now().to_rfc3339(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            use tauri::Emitter;
            use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
            let handle = app.handle().clone();
            let hotkey_handle = handle.clone();
            let _ = handle.global_shortcut().on_shortcut(
                "ctrl+shift+h",
                move |_app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let _ = hotkey_handle.emit("unclog-handoff-hotkey", ());
                    }
                },
            );
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                if let Ok(report) = quota::scan(None) {
                    if !report.loop_alerts.is_empty() {
                        quota::notify_loops(&report.loop_alerts);
                        use tauri_plugin_notification::NotificationExt;
                        if let Some(alert) = report.loop_alerts.first() {
                            let _ = handle
                                .notification()
                                .builder()
                                .title("Unclog runaway loop")
                                .body(alert)
                                .show();
                        }
                    }
                }
            });
            Ok(())
        })
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_rules_bundle,
            refresh_rules,
            add_custom_folder,
            scan_system,
            preview_or_run_cleanup,
            list_quarantine,
            restore_quarantine_entry,
            plan_relocation,
            execute_relocation,
            discard_relocation_rollback,
            export_diagnostic_log,
            scan_secrets,
            preview_secret_remediation,
            apply_secret_remediation,
            rollback_secret_remediation,
            scan_token_tax,
            list_mcp_profiles,
            save_mcp_profile,
            preview_mcp_profile,
            apply_mcp_profile,
            rollback_mcp_profile,
            rebuild_session_index,
            search_sessions,
            generate_handoff,
            generate_handoff_selected,
            open_session,
            export_session,
            scan_quota_burn,
            preview_token_killer_fix,
            apply_token_killer_fix,
            create_snapshot,
            list_snapshots,
            preview_snapshot_restore,
            restore_snapshot,
            list_worktrees,
            preview_worktree,
            worktree_overlap_warning,
            create_worktree,
            preview_worktree_merge,
            merge_worktree,
            preview_worktree_discard,
            discard_worktree,
            launch_worktree,
            preview_rules_sync,
            apply_rules_sync,
            preview_lzx_compress,
            apply_lzx_compress,
            undo_lzx_compress,
            get_data_dir,
            set_data_dir,
            snapshot_file_diff,
            read_wslconfig,
            preview_wslconfig,
            apply_wslconfig,
            preview_cold_compress,
            apply_cold_compress,
            restore_cold_compress,
            read_wsl_ram,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Unclog desktop application");
}
