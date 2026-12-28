use crate::safety::paths;
use rayon::prelude::*;
use std::{
    collections::HashSet,
    ffi::OsString,
    fs, io,
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
};
use windows_sys::{
    Wdk::Storage::FileSystem::{
        FileIdBothDirectoryInformation, NtQueryDirectoryFile, FILE_ID_BOTH_DIR_INFORMATION,
    },
    Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE, STATUS_NO_MORE_FILES, STATUS_SUCCESS},
        Storage::FileSystem::{
            CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
            FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::IO::IO_STATUS_BLOCK,
    },
};

const RADAR_WALK_BUDGET: u64 = 200_000;
const RADAR_THRESHOLD: u64 = 250 * 1024 * 1024;

fn review(bytes: u64, _matched: bool) -> bool {
    bytes > RADAR_THRESHOLD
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

fn skip_radar_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(
        name.as_str(),
        "microsoft"
            | "packages"
            | "package cache"
            | "google"
            | "mozilla"
            | "bravesoftware"
            | "temp"
            | "crashdumps"
            | "squirreltemp"
            | "programs"
            | "temporary internet files"
            | "windowsapps"
            | "application data"
            | "onedrive"
            | "history"
            | "intel"
    ) || name.starts_with("nvidia")
        || name.starts_with("amd")
        || name.starts_with("intel ")
}

fn skipped_walk_error(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound
    ) || matches!(err.raw_os_error(), Some(5 | 32 | 1392 | 1393))
}

struct Seen {
    shards: [Mutex<HashSet<(u32, u32, u32)>>; 32],
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            shards: std::array::from_fn(|_| Mutex::new(HashSet::new())),
        }
    }
}

impl Seen {
    fn insert(&self, key: (u32, u32, u32)) -> io::Result<bool> {
        let shard = (key.2 as usize) % self.shards.len();
        Ok(self.shards[shard]
            .lock()
            .map_err(|_| io::Error::other("file ID lock poisoned"))?
            .insert(key))
    }
}

#[derive(Debug, Default)]
struct WalkStats {
    bytes: u64,
    matched: bool,
    skipped: u64,
    partial: bool,
}

fn unique_file_bytes(path: &Path, seen: &Seen) -> io::Result<Option<u64>> {
    let file = match fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(0x00200000)
        .open(path)
    {
        Ok(file) => file,
        Err(err) if skipped_walk_error(&err) => return Ok(None),
        Err(_) => return Ok(None),
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle remains open and info has the ABI's required size.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Ok(None);
    }
    if paths::blocked(info.dwFileAttributes) {
        return Ok(Some(0));
    }
    if info.nNumberOfLinks > 1
        && !seen.insert((
            info.dwVolumeSerialNumber,
            info.nFileIndexHigh,
            info.nFileIndexLow,
        ))?
    {
        return Ok(Some(0));
    }
    Ok(Some(
        (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
    ))
}

struct FastEntry {
    name: OsString,
    is_dir: bool,
    attributes: u32,
    size: u64,
    file_id: u64,
    volume: u32,
}

fn wide_path(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn read_dir_fast(path: &Path) -> io::Result<Vec<FastEntry>> {
    let wide = wide_path(path);
    // SAFETY: wide is a NUL-terminated UTF-16 path that lives for the call.
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: handle is a live directory handle.
    let volume = if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        unsafe { CloseHandle(handle) };
        return Err(io::Error::last_os_error());
    } else {
        info.dwVolumeSerialNumber
    };

    let mut entries = Vec::new();
    let mut buffer = vec![0u64; 8 * 1024];
    let mut restart = true;
    loop {
        let mut status_block = IO_STATUS_BLOCK::default();
        // SAFETY: handle is valid, buffer is writable, and status_block is exclusive.
        let status = unsafe {
            NtQueryDirectoryFile(
                handle,
                std::ptr::null_mut(),
                None,
                std::ptr::null(),
                &mut status_block,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                FileIdBothDirectoryInformation,
                false,
                std::ptr::null(),
                restart,
            )
        };
        restart = false;
        if status == STATUS_NO_MORE_FILES {
            break;
        }
        if status != STATUS_SUCCESS {
            unsafe { CloseHandle(handle) };
            return Err(io::Error::from_raw_os_error(status));
        }
        let mut offset = 0usize;
        let bytes =
            unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), buffer.len() * 8) };
        loop {
            if offset + std::mem::size_of::<FILE_ID_BOTH_DIR_INFORMATION>() > bytes.len() {
                break;
            }
            // SAFETY: offset stays inside the query buffer and the struct is packed by NT.
            let info = unsafe {
                &*bytes
                    .as_ptr()
                    .add(offset)
                    .cast::<FILE_ID_BOTH_DIR_INFORMATION>()
            };
            let name_len = (info.FileNameLength / 2) as usize;
            let name_off = std::mem::offset_of!(FILE_ID_BOTH_DIR_INFORMATION, FileName);
            let name_ptr = unsafe { bytes.as_ptr().add(offset + name_off).cast::<u16>() };
            let name = unsafe { std::slice::from_raw_parts(name_ptr, name_len) };
            let name = OsString::from_wide(name);
            if name != "." && name != ".." {
                let attributes = info.FileAttributes;
                entries.push(FastEntry {
                    name,
                    is_dir: attributes & 0x10 != 0,
                    attributes,
                    size: info.EndOfFile.max(0) as u64,
                    file_id: info.FileId as u64,
                    volume,
                });
            }
            if info.NextEntryOffset == 0 {
                break;
            }
            offset = offset.saturating_add(info.NextEntryOffset as usize);
        }
    }
    unsafe { CloseHandle(handle) };
    Ok(entries)
}

fn measure(path: &Path, seen: &Seen, budget: Option<u64>) -> io::Result<WalkStats> {
    measure_with(path, seen, budget, false)
}

fn add_unique_size(seen: &Seen, volume: u32, file_id: u64, size: u64) -> io::Result<u64> {
    let key = (volume, (file_id >> 32) as u32, file_id as u32);
    if !seen.insert(key)? {
        return Ok(0);
    }
    Ok(size)
}

struct WalkCtx<'a> {
    seen: &'a Seen,
    budget: Option<u64>,
    skip_noisy: bool,
    bytes: &'a AtomicU64,
    skipped: &'a AtomicU64,
    visited: &'a AtomicU64,
    matched: &'a AtomicBool,
    partial: &'a AtomicBool,
    lock_error: &'a Mutex<Option<io::Error>>,
}

fn walk_fast(path: &Path, ctx: &WalkCtx<'_>) {
    if ctx.partial.load(Ordering::Relaxed) {
        return;
    }
    let entries = match read_dir_fast(path) {
        Ok(entries) => entries,
        Err(_) => {
            ctx.skipped.fetch_add(1, Ordering::Relaxed);
            return;
        }
    };
    let mut subdirs = Vec::new();
    for entry in entries {
        if ctx.partial.load(Ordering::Relaxed) {
            return;
        }
        let seen_count = ctx.visited.fetch_add(1, Ordering::Relaxed) + 1;
        if ctx.budget.is_some_and(|limit| seen_count > limit) {
            ctx.partial.store(true, Ordering::Relaxed);
            return;
        }
        let name = entry.name.to_string_lossy();
        if ctx.skip_noisy && skip_radar_name(&name) {
            continue;
        }
        if paths::blocked(entry.attributes) {
            continue;
        }
        if signature(&name) {
            ctx.matched.store(true, Ordering::Relaxed);
        }
        if entry.is_dir {
            subdirs.push(path.join(&entry.name));
            continue;
        }
        match add_unique_size(ctx.seen, entry.volume, entry.file_id, entry.size) {
            Ok(size) => {
                ctx.bytes.fetch_add(size, Ordering::Relaxed);
            }
            Err(err) => {
                if let Ok(mut slot) = ctx.lock_error.lock() {
                    *slot = Some(err);
                }
            }
        }
    }
    for dir in subdirs {
        walk_fast(&dir, ctx);
    }
}

fn jwalk_fallback(
    path: &Path,
    seen: &Seen,
    budget: Option<u64>,
    skip_noisy: bool,
    bytes: &AtomicU64,
    skipped: &AtomicU64,
    matched: &AtomicBool,
) -> io::Result<()> {
    let mut visited = 0u64;
    for entry in jwalk::WalkDir::new(path)
        .follow_links(false)
        .skip_hidden(false)
    {
        visited = visited.saturating_add(1);
        if budget.is_some_and(|limit| visited > limit) {
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                skipped.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy();
        if skip_noisy && skip_radar_name(&name) {
            continue;
        }
        if signature(&name) {
            matched.store(true, Ordering::Relaxed);
        }
        if !entry.file_type().is_file() {
            continue;
        }
        match unique_file_bytes(&entry.path(), seen) {
            Ok(Some(size)) => {
                bytes.fetch_add(size, Ordering::Relaxed);
            }
            Ok(None) => {
                skipped.fetch_add(1, Ordering::Relaxed);
            }
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

fn measure_with(
    path: &Path,
    seen: &Seen,
    budget: Option<u64>,
    skip_noisy: bool,
) -> io::Result<WalkStats> {
    let path = paths::checked(path)?;
    let bytes = AtomicU64::new(0);
    let skipped = AtomicU64::new(0);
    let visited = AtomicU64::new(0);
    let matched = AtomicBool::new(false);
    let partial = AtomicBool::new(false);
    let lock_error = Mutex::new(None::<io::Error>);

    let meta = fs::symlink_metadata(&path)?;
    if meta.is_file() {
        if signature(
            &path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ) {
            matched.store(true, Ordering::Relaxed);
        }
        match unique_file_bytes(&path, seen) {
            Ok(Some(size)) => {
                bytes.store(size, Ordering::Relaxed);
            }
            Ok(None) => {
                skipped.fetch_add(1, Ordering::Relaxed);
            }
            Err(err) => return Err(err),
        }
    } else {
        walk_fast(
            &path,
            &WalkCtx {
                seen,
                budget,
                skip_noisy,
                bytes: &bytes,
                skipped: &skipped,
                visited: &visited,
                matched: &matched,
                partial: &partial,
                lock_error: &lock_error,
            },
        );
        if bytes.load(Ordering::Relaxed) == 0 && skipped.load(Ordering::Relaxed) > 0 {
            jwalk_fallback(&path, seen, budget, skip_noisy, &bytes, &skipped, &matched)?;
        }
    }

    if let Ok(mut slot) = lock_error.lock() {
        if let Some(err) = slot.take() {
            return Err(err);
        }
    }

    Ok(WalkStats {
        bytes: bytes.load(Ordering::Relaxed),
        matched: matched.load(Ordering::Relaxed),
        skipped: skipped.load(Ordering::Relaxed),
        partial: partial.load(Ordering::Relaxed),
    })
}

fn footprint(path: &Path, seen: &Seen) -> io::Result<(u64, bool)> {
    let stats = measure(path, seen, None)?;
    Ok((stats.bytes, stats.matched))
}

pub(crate) fn unique_bytes(path: &Path) -> io::Result<u64> {
    let seen = Seen::default();
    Ok(footprint(path, &seen)?.0)
}

fn radar_candidates(roots: &[(&Path, bool)], known: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let known = known
        .iter()
        .filter_map(|p| paths::checked(p).ok())
        .collect::<Vec<_>>();
    let mut candidates = Vec::new();
    for &(root, dots) in roots {
        let Ok(root) = paths::checked(root) else {
            continue;
        };
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if skip_radar_name(&name) {
                continue;
            }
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
    Ok(candidates)
}

struct RadarScan {
    items: Vec<(PathBuf, u64)>,
    skipped: u64,
    partial: u64,
}

/// Roots are paired with a dot-directories-only flag. Known paths are expanded app roots.
pub fn radar(roots: &[(&Path, bool)], known: &[PathBuf]) -> io::Result<Vec<(PathBuf, u64)>> {
    Ok(radar_scan(roots, known)?.items)
}

fn radar_scan(roots: &[(&Path, bool)], known: &[PathBuf]) -> io::Result<RadarScan> {
    let candidates = radar_candidates(roots, known)?;
    let seen = Seen::default();
    let skipped = AtomicU64::new(0);
    let partial = AtomicU64::new(0);
    let items = candidates
        .into_par_iter()
        .filter_map(
            |path| match measure_with(&path, &seen, Some(RADAR_WALK_BUDGET), true) {
                Ok(stats) => {
                    skipped.fetch_add(stats.skipped, Ordering::Relaxed);
                    if stats.partial {
                        partial.fetch_add(1, Ordering::Relaxed);
                    }
                    review(stats.bytes, stats.matched).then_some((path, stats.bytes))
                }
                Err(_) => {
                    skipped.fetch_add(1, Ordering::Relaxed);
                    None
                }
            },
        )
        .collect();
    Ok(RadarScan {
        items,
        skipped: skipped.load(Ordering::Relaxed),
        partial: partial.load(Ordering::Relaxed),
    })
}

pub fn unknown_apps(known: &[PathBuf]) -> io::Result<Vec<(PathBuf, u64)>> {
    Ok(unknown_apps_scan(known)?.items)
}

fn unknown_apps_scan(known: &[PathBuf]) -> io::Result<RadarScan> {
    let folder = |key| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .ok_or(io::ErrorKind::NotFound)
    };
    let home = folder("USERPROFILE")?;
    radar_scan(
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

    fn test_tmp(name: &str) -> io::Result<PathBuf> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let root = base.join(format!("{name}-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root)?;
        }
        fs::create_dir(&root)?;
        Ok(root)
    }

    #[test]
    fn radar_skip_list_covers_noisy_windows_dirs() {
        for name in [
            "Microsoft",
            "Packages",
            "Google",
            "Mozilla",
            "BraveSoftware",
            "Temp",
            "CrashDumps",
            "NVIDIA",
            "NVIDIA Corporation",
            "Intel",
            "AMD",
            "SquirrelTemp",
        ] {
            assert!(skip_radar_name(name), "{name} should be skipped");
        }
        assert!(!skip_radar_name("JetBrains"));
        assert!(!skip_radar_name("UnknownHeavyApp"));
        assert!(!skip_radar_name(".rustup"));
    }

    #[test]
    fn radar_does_not_collect_skipped_noisy_folders() -> io::Result<()> {
        let root = test_tmp("radar-skip")?;
        fs::create_dir(root.join("Microsoft"))?;
        fs::create_dir(root.join("Google"))?;
        fs::create_dir(root.join("UnknownHeavyApp"))?;
        fs::write(root.join("Microsoft").join("a.bin"), b"abc")?;
        fs::write(root.join("Google").join("b.bin"), b"abc")?;
        fs::write(root.join("UnknownHeavyApp").join("c.bin"), b"abc")?;
        let candidates = radar_candidates(&[(&root, false)], &[])?;
        let names: Vec<_> = candidates
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        assert!(names.iter().any(|n| n == "UnknownHeavyApp"));
        assert!(!names.iter().any(|n| n.eq_ignore_ascii_case("Microsoft")));
        assert!(!names.iter().any(|n| n.eq_ignore_ascii_case("Google")));
        fs::remove_dir_all(root)
    }

    #[test]
    fn walk_budget_marks_partial_instead_of_finishing() -> io::Result<()> {
        let root = test_tmp("walk-budget")?;
        for i in 0..12 {
            fs::write(root.join(format!("f{i}.bin")), b"abcd")?;
        }
        let seen = Seen::default();
        let stats = measure(&root, &seen, Some(5))?;
        assert!(stats.partial, "budget must stop a large walk");
        assert!(stats.bytes < 12 * 4);
        fs::remove_dir_all(root)
    }

    #[test]
    fn unreadable_walk_errors_are_counted_as_skips() {
        assert!(skipped_walk_error(&io::Error::from_raw_os_error(1392)));
        assert!(skipped_walk_error(&io::Error::from_raw_os_error(5)));
        assert!(skipped_walk_error(&io::Error::from(
            io::ErrorKind::PermissionDenied
        )));
        assert!(!skipped_walk_error(&io::Error::from(
            io::ErrorKind::InvalidData
        )));
    }

    #[test]
    fn unreadable_entries_increment_skipped_count() -> io::Result<()> {
        let root = test_tmp("skip-unreadable")?;
        fs::write(root.join("ok.bin"), b"abc")?;
        let locked = root.join("locked");
        fs::create_dir(&locked)?;
        fs::write(locked.join("secret.bin"), b"xyz")?;
        let status = std::process::Command::new("icacls")
            .args([
                locked.to_string_lossy().as_ref(),
                "/deny",
                &format!(
                    "{}:(OI)(CI)(R)",
                    std::env::var("USERNAME").unwrap_or_default()
                ),
            ])
            .status()?;
        assert!(status.success());
        let seen = Seen::default();
        let stats = measure(&root, &seen, None)?;
        let _ = std::process::Command::new("icacls")
            .args([
                locked.to_string_lossy().as_ref(),
                "/remove:d",
                &std::env::var("USERNAME").unwrap_or_default(),
            ])
            .status();
        assert_eq!(stats.bytes, 3);
        assert!(stats.skipped >= 1, "denied folder should count as skipped");
        fs::remove_dir_all(root)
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

fn gemini_tmp_has_chats(tmp: &Path) -> bool {
    let Ok(entries) = fs::read_dir(tmp) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let chats = entry.path().join("chats");
        chats.is_dir()
    })
}

pub(crate) fn expand(raw: &str) -> Option<PathBuf> {
    let (key, relative) = raw.strip_prefix('%')?.split_once("%\\")?;
    if !matches!(key, "USERPROFILE" | "APPDATA" | "LOCALAPPDATA") {
        return None;
    }
    let base = crate::registry::home_var(key)?;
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
        let mut rule_roots: Vec<PathBuf> = rule.roots.iter().filter_map(|p| expand(p)).collect();
        if let Some(env_name) = &rule.env_home {
            if let Some(overridden) = crate::registry::override_dir(env_name) {
                if !rule_roots.iter().any(|root| root == &overridden) {
                    rule_roots.push(overridden);
                }
            }
        }
        if let Some(home) = crate::registry::tool_home(&rule.id) {
            if !rule_roots.iter().any(|root| root == &home) {
                rule_roots.push(home);
            }
        }
        for root in rule_roots {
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
                        "{}::{}::{}",
                        rule.id,
                        path.to_string_lossy()
                            .to_ascii_lowercase()
                            .replace(['\\', '/', ' ', ':'], "_"),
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
                        || (rule.id == "gemini-cli"
                            && label == "tmp"
                            && gemini_tmp_has_chats(&path))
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
    let mut skipped_entries = 0u64;
    let (drives, (known_rows, radar)) = rayon::join(drives::drive_info, || {
        rayon::join(
            || {
                targets
                    .into_par_iter()
                    .map(|(path, row)| {
                        let result = measure(&path, &seen, None);
                        (path, row, result)
                    })
                    .collect::<Vec<_>>()
            },
            || unknown_apps_scan(&roots),
        )
    });
    let drives = drives?;
    for (_path, mut row, result) in known_rows {
        match result {
            Ok(stats) => {
                skipped_entries = skipped_entries.saturating_add(stats.skipped);
                row.size_bytes = stats.bytes;
                let slot = match row.tier {
                    SafetyTier::Green => 0,
                    SafetyTier::Amber => 1,
                    SafetyTier::Red => 2,
                };
                totals[slot] = totals[slot].saturating_add(stats.bytes);
                items.push(row)
            }
            Err(_) => skipped_entries = skipped_entries.saturating_add(1),
        }
    }
    let radar = radar.unwrap_or_else(|_| {
        skipped_entries = skipped_entries.saturating_add(1);
        RadarScan {
            items: vec![],
            skipped: 0,
            partial: 0,
        }
    });
    skipped_entries = skipped_entries.saturating_add(radar.skipped);
    if skipped_entries > 0 {
        warnings.push(format!(
            "Skipped {skipped_entries} unreadable or inaccessible entries"
        ));
    }
    if radar.partial > 0 {
        warnings.push(format!(
            "Stopped {} radar folders after the walk budget",
            radar.partial
        ));
    }
    let unknown_radar_items = radar
        .items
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
        license_tier: LicenseTier::Free,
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
