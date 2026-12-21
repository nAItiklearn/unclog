use crate::safety::paths;
use rayon::prelude::*;
use std::{
    collections::HashSet,
    fs, io,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::Mutex,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
};

fn review(bytes: u64, _matched: bool) -> bool {
    bytes > 250 * 1024 * 1024
}

fn signature(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(
        name.as_str(),
        "cacheddata" | "gpucache" | "logs" | "sessions" | "worktrees" | "models"
    ) || [".jsonl", ".vscdb", ".gguf"]
        .iter()
        .any(|s| name.ends_with(s))
}

type Seen = Mutex<HashSet<(u32, u32, u32)>>;

fn footprint(path: &Path, seen: &Seen) -> io::Result<(u64, bool)> {
    let path = paths::checked(path)?;
    let mut bytes = 0u64;
    let mut matched = false;
    for entry in walkdir::WalkDir::new(path)
        .follow_links(false)
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|e| {
            fs::symlink_metadata(e.path()).is_ok_and(|m| !paths::blocked(m.file_attributes()))
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(e)
                if e.io_error()
                    .is_some_and(|err| err.kind() == io::ErrorKind::PermissionDenied) =>
            {
                continue
            }
            Err(e) => return Err(e.into()),
        };
        matched |= signature(&entry.file_name().to_string_lossy());
        if !entry.file_type().is_file() {
            continue;
        }
        // Metadata-only handle. Keep IDs instead of holding thousands of open files.
        let Ok(file) = fs::OpenOptions::new()
            .access_mode(0)
            .custom_flags(0x00200000)
            .open(entry.path())
        else {
            continue;
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the handle remains open and info has the ABI's required size.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if paths::blocked(info.dwFileAttributes) {
            continue;
        }
        if info.nNumberOfLinks > 1
            && !seen
                .lock()
                .map_err(|_| io::Error::other("file ID lock poisoned"))?
                .insert((
                    info.dwVolumeSerialNumber,
                    info.nFileIndexHigh,
                    info.nFileIndexLow,
                ))
        {
            continue;
        }
        bytes = bytes
            .checked_add((u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow))
            .ok_or(io::ErrorKind::InvalidData)?;
    }
    Ok((bytes, matched))
}

pub(crate) fn unique_bytes(path: &Path) -> io::Result<u64> {
    let seen = Seen::default();
    Ok(footprint(path, &seen)?.0)
}

/// Roots are paired with a dot-directories-only flag. Known paths are expanded app roots.
pub fn radar(roots: &[(&Path, bool)], known: &[PathBuf]) -> io::Result<Vec<(PathBuf, u64)>> {
    let known = known
        .iter()
        .filter_map(|p| paths::checked(p).ok())
        .collect::<Vec<_>>();
    let mut candidates = Vec::new();
    for &(root, dots) in roots {
        let Ok(root) = paths::checked(root) else {
            continue;
        };
        for entry in fs::read_dir(root)?.flatten() {
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if dots && (!name.starts_with('.') || name.eq_ignore_ascii_case(".local")) {
                continue;
            }
            let Ok(path) = paths::checked(&entry.path()) else {
                continue;
            };
            if !known
                .iter()
                .any(|k| k.starts_with(&path) || path.starts_with(k))
            {
                candidates.push(path)
            }
        }
    }
    candidates.sort();
    candidates.dedup();
    let seen = Seen::default();
    candidates
        .into_par_iter()
        .filter_map(|path| match footprint(&path, &seen) {
            Ok((bytes, matched)) => review(bytes, matched).then_some(Ok((path, bytes))),
            Err(e) => Some(Err(e)),
        })
        .collect()
}

pub fn unknown_apps(known: &[PathBuf]) -> io::Result<Vec<(PathBuf, u64)>> {
    let folder = |key| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .ok_or(io::ErrorKind::NotFound)
    };
    let home = folder("USERPROFILE")?;
    radar(
        &[
            (&home, true),
            (&folder("APPDATA")?, false),
            (&folder("LOCALAPPDATA")?, false),
            (&home.join(".local/share"), false),
        ],
        known,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radar_threshold_and_signatures() {
        assert!(!review(250 * 1024 * 1024, false));
        assert!(review(250 * 1024 * 1024 + 1, false));
        assert!(!review(1, true));
        assert!(!review(250 * 1024 * 1024, true));
        for name in ["GPUCache", "debug.JSONL", "s.vscdb", "MODELS", "model.gguf"] {
            assert!(signature(name))
        }
        assert!(!signature("notlogs"));
    }
    #[test]
    fn hardlinks_and_known_apps() -> io::Result<()> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let root = base.join(format!("radar-{}", std::process::id()));
        fs::create_dir(&root)?;
        let app = root.join(".new");
        fs::create_dir(&app)?;
        let file = app.join("a.jsonl");
        fs::write(&file, b"abc")?;
        let link = app.join("b.jsonl");
        fs::hard_link(&file, &link)?;
        let known = root.join(".known");
        fs::create_dir(&known)?;
        fs::create_dir(known.join("logs"))?;
        let seen = Seen::default();
        assert_eq!(footprint(&app, &seen)?.0, 3);
        let rows = radar(&[(&root, true)], std::slice::from_ref(&known))?;
        assert!(rows.is_empty());
        fs::remove_file(file)?;
        fs::remove_file(link)?;
        fs::remove_dir(app)?;
        fs::remove_dir(known.join("logs"))?;
        fs::remove_dir(known)?;
        fs::remove_dir(root)
    }
}

use crate::{
    safety::{drives, locks},
    types::{
        DetectedItem, ItemCategory, LicenseTier, LockStatus, ReclaimStrategy, RulesBundle,
        SafetyTier, ScanReport,
    },
};

pub fn rules() -> io::Result<RulesBundle> {
    let rules: RulesBundle = serde_json::from_str(include_str!("../../../rules/rules.json"))?;
    if rules.schema_version != 2 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(rules)
}

pub(crate) fn expand(raw: &str) -> Option<PathBuf> {
    let (key, relative) = raw.strip_prefix('%')?.split_once("%\\")?;
    if !matches!(key, "USERPROFILE" | "APPDATA" | "LOCALAPPDATA") {
        return None;
    }
    let base = PathBuf::from(std::env::var_os(key)?);
    paths::within(&base, &base.join(relative)).ok()
}

fn item(path: &Path, size_bytes: u64) -> DetectedItem {
    let path = path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    let label = Path::new(&path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    DetectedItem {
        id: format!("radar:{path}"),
        app_id: "radar".into(),
        app_name: label.clone(),
        category: ItemCategory::UnknownRadar,
        path,
        relative_label: label,
        size_bytes,
        tier: SafetyTier::Amber,
        lock_status: LockStatus::Unknown,
        reclaim_strategy: ReclaimStrategy::Protected,
        is_unknown_radar: true,
        session_count: None,
        inactive_days: None,
        orphaned: false,
        native_env_var: None,
        reason: "Unrecognized folder. Inspect contents before taking action.".into(),
    }
}

pub fn scan() -> io::Result<ScanReport> {
    let start = std::time::Instant::now();
    let bundle = rules()?;
    let drives = drives::drive_info()?;
    let processes = locks::snapshot();
    let mut roots = Vec::new();
    let mut targets = Vec::new();
    let mut warnings = Vec::new();
    for rule in &bundle.agents {
        let running = rule.process_match.iter().find_map(|p| {
            let hints = p
                .cmdline_contains
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>();
            locks::blocker(&processes, &p.exe, &hints).map(|pid| LockStatus::ProcessRunning {
                pids: vec![pid],
                process_names: vec![p.exe.clone()],
            })
        });
        for root in rule.roots.iter().filter_map(|p| expand(p)) {
            for (tier, entries) in [
                (SafetyTier::Red, &rule.protected_paths),
                (SafetyTier::Amber, &rule.review_paths),
                (SafetyTier::Green, &rule.safe_paths),
            ] {
                for label in entries {
                    let Ok(path) = paths::within(&root, &root.join(label)) else {
                        continue;
                    };
                    if targets.iter().any(|(other, _): &(PathBuf, DetectedItem)| {
                        path.starts_with(other) || other.starts_with(&path)
                    }) {
                        continue;
                    }
                    let mut row = item(&path, 0);
                    row.id = format!(
                        "{}::{}",
                        rule.id,
                        label.to_ascii_lowercase().replace(['\\', '/', ' '], "_")
                    );
                    row.app_id = rule.id.clone();
                    row.app_name = rule.name.clone();
                    row.category = rule.category;
                    row.relative_label = label.clone();
                    row.is_unknown_radar = false;
                    row.native_env_var = rule.native_relocation.as_ref().map(|r| r.env_var.clone());
                    row.lock_status = running.clone().unwrap_or(LockStatus::Unlocked);
                    row.tier = if running.is_some()
                        || label == "worktrees"
                        || rule.id == "docker-wsl-cache"
                        || (rule.id == "cargo" && label == "bin")
                    {
                        SafetyTier::Red
                    } else {
                        tier
                    };
                    row.reclaim_strategy = match row.tier {
                        SafetyTier::Red => ReclaimStrategy::Protected,
                        SafetyTier::Green => ReclaimStrategy::DirectDelete,
                        SafetyTier::Amber if rule.id == "pnpm-store" => {
                            ReclaimStrategy::PnpmStorePrune
                        }
                        SafetyTier::Amber => ReclaimStrategy::ZstdQuarantine,
                    };
                    row.reason = match row.tier {
                        SafetyTier::Red => "Protected or in use",
                        SafetyTier::Green => "Regenerable cache",
                        SafetyTier::Amber => "Review before cleaning",
                    }
                    .into();
                    targets.push((path, row));
                }
            }
            roots.push(root);
        }
    }
    let seen = Seen::default();
    let mut items = Vec::new();
    let mut totals = [0u64; 3];
    for (path, mut row, result) in targets
        .into_par_iter()
        .map(|(p, row)| {
            let result = footprint(&p, &seen);
            (p, row, result)
        })
        .collect::<Vec<_>>()
    {
        match result {
            Ok((bytes, _)) => {
                row.size_bytes = bytes;
                let slot = match row.tier {
                    SafetyTier::Green => 0,
                    SafetyTier::Amber => 1,
                    SafetyTier::Red => 2,
                };
                totals[slot] = totals[slot].saturating_add(bytes);
                items.push(row)
            }
            Err(e) => warnings.push(format!("{}: {e}", path.display())),
        }
    }
    let unknown_radar_items = unknown_apps(&roots)
        .unwrap_or_else(|e| {
            warnings.push(e.to_string());
            vec![]
        })
        .into_iter()
        .map(|(path, size)| item(&path, size))
        .collect();
    let wsl_distros = crate::relocator::wsl::distros().unwrap_or_else(|e| {
        warnings.push(e.to_string());
        vec![]
    });
    Ok(ScanReport {
        single_drive_mode: !drives.iter().any(|d| !d.is_system_drive && d.is_ntfs),
        drives,
        items,
        unknown_radar_items,
        wsl_distros,
        total_reclaimable_bytes: totals[0].saturating_add(totals[1]),
        green_reclaimable_bytes: totals[0],
        amber_reclaimable_bytes: totals[1],
        protected_bytes: totals[2],
        rules_version: bundle.version,
        license_tier: LicenseTier::FreeBeta,
        scanned_at: chrono::Utc::now().to_rfc3339(),
        scan_duration_ms: start.elapsed().as_millis() as u64,
        warnings,
    })
}

#[test]
fn bundled_rules_are_readable() {
    let bundle = rules().unwrap();
    assert!(bundle.agents.iter().any(|agent| agent.id == "cursor"));
    assert!(expand(r"%UNKNOWN%\folder").is_none());
}
