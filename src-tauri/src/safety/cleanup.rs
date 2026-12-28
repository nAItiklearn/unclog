use super::{locks, paths};
use crate::{
    scanner,
    types::{CleanupMode, CleanupTarget, QuarantineEntry, ReclaimStrategy, SafetyTier},
};
use chrono::Utc;
use std::{
    fs,
    io::{self, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};

static SCAN_CACHE: Mutex<Option<(Instant, crate::types::ScanReport)>> = Mutex::new(None);

fn current_scan() -> io::Result<crate::types::ScanReport> {
    let mut guard = SCAN_CACHE
        .lock()
        .map_err(|_| io::Error::other("scan cache poisoned"))?;
    if let Some((cached_at, report)) = guard.as_ref() {
        if cached_at.elapsed() < Duration::from_secs(900) {
            return Ok(report.clone());
        }
    }
    let report = scanner::scan()?;
    *guard = Some((Instant::now(), report.clone()));
    Ok(report)
}

pub fn remember_scan(report: crate::types::ScanReport) {
    if let Ok(mut guard) = SCAN_CACHE.lock() {
        *guard = Some((Instant::now(), report));
    }
}

type Files = Vec<(PathBuf, Option<u64>)>;

#[cfg(test)]
thread_local! {
    static TEST_VAULT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn vault(create: bool) -> io::Result<PathBuf> {
    #[cfg(test)]
    if let Some(base) = TEST_VAULT.with(|slot| slot.borrow().clone()) {
        if create && !base.try_exists()? {
            fs::create_dir_all(&base)?;
        }
        return paths::checked(&base);
    }
    let data = crate::datadir::data_dir().map_err(io::Error::other)?;
    fs::create_dir_all(&data)?;
    let mut base = paths::checked(&data)?;
    let child = base.join("quarantine");
    if create && !child.try_exists()? {
        fs::create_dir(&child)?;
    }
    if child.try_exists()? {
        base = paths::within(&base, &child)?;
    } else if create {
        return Err(io::ErrorKind::NotFound.into());
    } else {
        return Ok(child);
    }
    Ok(base)
}

fn approved(target: &CleanupTarget, allow_amber: bool) -> io::Result<PathBuf> {
    let path = paths::checked(Path::new(&target.path))?;
    let report = current_scan()?;
    for row in report.items {
        if row.id != target.item_id
            || row.size_bytes != target.expected_bytes
            || paths::checked(Path::new(&row.path))? != path
        {
            continue;
        }
        match (row.tier, row.reclaim_strategy, target.mode) {
            (SafetyTier::Green, ReclaimStrategy::DirectDelete, CleanupMode::DirectDelete) => {
                return Ok(path)
            }
            (SafetyTier::Amber, ReclaimStrategy::ZstdQuarantine, CleanupMode::ZstdQuarantine)
                if allow_amber =>
            {
                return Ok(path)
            }
            (SafetyTier::Amber, ReclaimStrategy::PnpmStorePrune, CleanupMode::PnpmStorePrune)
                if allow_amber =>
            {
                return Ok(path)
            }
            _ => break,
        }
    }
    Err(io::Error::other(
        "target changed, locked, or not authorized",
    ))
}

pub fn preview(target: &CleanupTarget, allow_amber: bool) -> io::Result<Vec<(PathBuf, u64)>> {
    let root = approved(target, allow_amber)?;
    if target.mode == CleanupMode::PnpmStorePrune {
        return Err(io::Error::other("pnpm does not expose an exact dry run"));
    }
    Ok(list(&root)?
        .into_iter()
        .filter_map(|(p, s)| s.map(|bytes| (root.join(p), bytes)))
        .collect())
}

fn locate_pnpm() -> io::Result<PathBuf> {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        let bundled = local.join("pnpm").join("pnpm.exe");
        if bundled.is_file() {
            return paths::checked(&bundled);
        }
    }
    let path = std::env::var_os("PATH").ok_or(io::ErrorKind::NotFound)?;
    for dir in std::env::split_paths(&path) {
        for name in ["pnpm.exe", "pnpm.cmd"] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return paths::checked(&candidate).or(Ok(candidate));
            }
        }
    }
    Err(io::Error::other("pnpm executable not found"))
}

fn prune(root: &Path) -> io::Result<()> {
    let exe = locate_pnpm()?;
    let workdir = exe.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut query_cmd = Command::new(&exe);
    crate::procutil::hide_window(&mut query_cmd);
    let query = query_cmd
        .args(["store", "path"])
        .current_dir(workdir)
        .output()?;
    if !query.status.success() {
        return Err(io::Error::other("pnpm store query failed"));
    }
    let store = paths::checked(Path::new(String::from_utf8_lossy(&query.stdout).trim()))?;
    if !store.starts_with(root) && !paths::same_path(&store, root) {
        return Err(io::Error::other("different pnpm store"));
    }
    let mut prune_cmd = Command::new(&exe);
    crate::procutil::hide_window(&mut prune_cmd);
    if !prune_cmd
        .args(["store", "prune"])
        .current_dir(workdir)
        .output()?
        .status
        .success()
    {
        return Err(io::Error::other("pnpm prune failed"));
    }
    Ok(())
}

/// Execute one confirmed target only. The dry-run command must call preview instead.
pub fn execute(target: &CleanupTarget, allow_amber: bool) -> io::Result<Option<QuarantineEntry>> {
    let root = approved(target, allow_amber)?;
    if target.mode == CleanupMode::PnpmStorePrune {
        prune(&root)?;
        return Ok(None);
    }
    if tool_running_for(&root)? {
        return Err(io::Error::other(
            "matching tool process started after preview",
        ));
    }
    let files = list(&root)?;
    preflight(&root, &files)?;
    let total = scanner::unique_bytes(&root)?;
    if total != target.expected_bytes {
        return Err(io::Error::other("size changed or hardlinks present"));
    }
    let parent = root.parent().ok_or(io::ErrorKind::InvalidInput)?;
    locks::probe(parent, &root)?;
    let mut entry = None;
    if target.mode == CleanupMode::ZstdQuarantine {
        let now = Utc::now();
        let id = format!("{}-{}", now.timestamp_micros(), std::process::id());
        let base = vault(true)?;
        let archive = base.join(format!("{id}.zst"));
        if let Err(error) = pack(&root, &files, &archive) {
            let _ = fs::remove_file(&archive);
            return Err(error);
        }
        if let Err(error) = unpack(&root, &archive, true) {
            let _ = fs::remove_file(&archive);
            return Err(error);
        }
        let record = QuarantineEntry {
            app_name: target.app_name.clone(),
            original_path: root.to_string_lossy().into_owned(),
            archive_path: archive.to_string_lossy().into_owned(),
            original_bytes: total,
            compressed_bytes: fs::metadata(&archive)?.len(),
            created_at: now.to_rfc3339(),
            expires_at: (now + chrono::Duration::days(14)).to_rfc3339(),
            restored: false,
            id,
        };
        let mut manifest = fs::File::create_new(base.join(format!("{}.json", record.id)))?;
        serde_json::to_writer(&mut manifest, &record)?;
        manifest.sync_all()?;
        entry = Some(record)
    }
    erase(&root, &files)?;
    Ok(entry)
}

pub fn restore(id: &str) -> io::Result<QuarantineEntry> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let base = vault(false)?;
    let manifest = paths::within(&base, &base.join(format!("{id}.json")))?;
    let mut entry: QuarantineEntry = serde_json::from_reader(fs::File::open(&manifest)?)?;
    if entry.id != id || entry.restored {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let original = paths::extended(Path::new(&entry.original_path))?;
    if !restore_allowed(&original)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let archive = paths::within(&base, &base.join(format!("{id}.zst")))?;
    unpack(&original, &archive, false)?;
    entry.restored = true;
    let mut saved = fs::File::create_new(base.join(format!("{id}.restored.json")))?;
    serde_json::to_writer(&mut saved, &entry)?;
    saved.sync_all()?;
    Ok(entry)
}

fn restore_allowed(original: &Path) -> io::Result<bool> {
    #[cfg(test)]
    {
        let tmp = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        if tmp.exists() {
            let original_key = paths::comparable_key(original)?;
            let tmp_key = paths::comparable_key(&tmp)?;
            if original_key == tmp_key || original_key.starts_with(&(tmp_key + "\\")) {
                return Ok(true);
            }
        }
    }
    Ok(scanner::rules()?.agents.iter().any(|rule| {
        rule.roots
            .iter()
            .filter_map(|raw| scanner::expand(raw))
            .any(|root| {
                rule.review_paths
                    .iter()
                    .any(|rel| paths::same_path(&root.join(rel), original))
            })
    }))
}

pub fn purge_expired() -> io::Result<u64> {
    let Ok(base) = vault(false) else {
        return Ok(0);
    };
    if !base.try_exists()? {
        return Ok(0);
    }
    let now = Utc::now();
    let mut purged = 0u64;
    for dirent in fs::read_dir(&base)? {
        let dirent = dirent?;
        let path = dirent.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".json") || name.ends_with(".restored.json") {
            continue;
        }
        let manifest = paths::within(&base, &path)?;
        let entry: QuarantineEntry = serde_json::from_reader(fs::File::open(&manifest)?)?;
        let Ok(expires) = chrono::DateTime::parse_from_rfc3339(&entry.expires_at) else {
            continue;
        };
        if expires.with_timezone(&Utc) > now {
            continue;
        }
        let archive = base.join(format!("{}.zst", entry.id));
        if archive.try_exists()? {
            fs::remove_file(paths::within(&base, &archive)?)?;
        }
        fs::remove_file(&manifest)?;
        let restored = base.join(format!("{}.restored.json", entry.id));
        if restored.try_exists()? {
            fs::remove_file(paths::within(&base, &restored)?)?;
        }
        purged = purged.saturating_add(1);
    }
    Ok(purged)
}

fn regenerable_cache_component(name: &str) -> bool {
    matches!(
        name,
        "cache"
            | "cacheddata"
            | "code cache"
            | "gpucache"
            | "logs"
            | "log"
            | "crashpad"
            | "cachestorage"
            | "cachedextensionvsixs"
            | "tmp"
            | ".tmp"
            | "debug"
            | "shell-snapshots"
            | "todos"
            | "statsig"
            | "xet"
            | "_cacache"
            | "_logs"
            | "_npx"
            | "metadata-cache"
            | "dlx"
            | "http"
            | "http-v2"
            | "wheels"
            | "archive-v0"
            | "wheels-v3"
    )
}

fn protected_config_name(name: &str) -> bool {
    matches!(
        name,
        "settings.json" | "config.toml" | "mcp.json" | "claude.md"
    )
}

fn in_regenerable_cache(root: Option<&Path>, rel: &Path) -> bool {
    root.into_iter()
        .flat_map(|path| path.components())
        .chain(rel.components())
        .filter_map(|component| component.as_os_str().to_str())
        .any(|name| regenerable_cache_component(&name.to_ascii_lowercase()))
}

fn relative_in(root: Option<&Path>, path: &Path) -> io::Result<()> {
    if path.as_os_str().is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for component in path.components() {
        let Component::Normal(name) = component else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        let name = name
            .to_str()
            .ok_or(io::ErrorKind::InvalidData)?
            .to_ascii_lowercase();
        if name.contains([':', '/', '\\', '\0'])
            || name.ends_with(['.', ' '])
            || name.starts_with(".env")
            || matches!(
                name.as_str(),
                ".ssh" | ".git" | "auth.json" | ".credentials.json" | "chats"
            )
            || name.ends_with(".key")
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("blocked file {name}"),
            ));
        }
        if protected_config_name(&name) && !in_regenerable_cache(root, path) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("blocked protected file {name}"),
            ));
        }
    }
    Ok(())
}

fn tool_running_for(path: &Path) -> io::Result<bool> {
    let processes = locks::snapshot();
    for rule in scanner::rules()?.agents {
        let owns = rule
            .roots
            .iter()
            .filter_map(|raw| scanner::expand(raw))
            .any(|root| {
                paths::comparable_key(path)
                    .ok()
                    .zip(paths::comparable_key(&root).ok())
                    .is_some_and(|(item, base)| item == base || item.starts_with(&(base + "\\")))
            });
        if !owns {
            continue;
        }
        for matcher in &rule.process_match {
            let hints = matcher
                .cmdline_contains
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>();
            if locks::blocker(&processes, &matcher.exe, &hints).is_some() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn preflight(root: &Path, files: &Files) -> io::Result<()> {
    for (rel, size) in files {
        if size.is_none() {
            continue;
        }
        let path = paths::within(root, &root.join(rel))?;
        let meta = fs::metadata(&path)?;
        if meta.permissions().readonly() {
            return Err(io::Error::other(format!(
                "read-only file {}",
                path.display()
            )));
        }
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| {
                io::Error::other(format!("locked or unreadable {}: {e}", path.display()))
            })?;
    }
    Ok(())
}

fn list(root: &Path) -> io::Result<Files> {
    let root = paths::checked(root)?;
    if !root.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut files = vec![];
    for entry in walkdir::WalkDir::new(&root)
        .min_depth(1)
        .follow_links(false)
        .follow_root_links(false)
    {
        let entry = entry?;
        let rel = entry.path().strip_prefix(&root).map_err(io::Error::other)?;
        relative_in(Some(&root), rel)?;
        let meta = fs::symlink_metadata(entry.path())?;
        if paths::blocked(meta.file_attributes()) || !(meta.is_dir() || meta.is_file()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        files.push((rel.to_owned(), meta.is_file().then_some(meta.len())));
    }
    files.sort();
    Ok(files)
}

fn pack(root: &Path, files: &Files, archive: &Path) -> io::Result<()> {
    let mut stream = zstd::Encoder::new(fs::File::create_new(archive)?, 3)?;
    stream.include_checksum(true)?;
    let header = serde_json::to_vec(files)?;
    if header.len() > 64 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    stream.write_all(&(header.len() as u64).to_le_bytes())?;
    stream.write_all(&header)?;
    for (rel, size) in files {
        if let Some(size) = size {
            let mut file = fs::File::open(paths::within(root, &root.join(rel))?)?;
            if io::copy(&mut file, &mut stream)? != *size {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
    }
    stream.finish()?.sync_all()
}

fn unpack(root: &Path, archive: &Path, verify: bool) -> io::Result<()> {
    let mut stream = zstd::Decoder::new(fs::File::open(paths::checked(archive)?)?)?;
    let mut len = [0u8; 8];
    stream.read_exact(&mut len)?;
    let len = u64::from_le_bytes(len);
    if len > 64 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut header = vec![0; len as usize];
    stream.read_exact(&mut header)?;
    let files: Files = serde_json::from_slice(&header)?;
    for (rel, _) in &files {
        relative_in(Some(root), rel)?;
    }
    if verify {
        if list(root)? != files {
            return Err(io::ErrorKind::InvalidData.into());
        }
    } else {
        paths::checked(root.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        fs::create_dir(root)?;
    }
    let mut buf = vec![0; 65536];
    let mut original = vec![0; 65536];
    for (rel, size) in files {
        let path = root.join(rel);
        let parent = paths::checked(path.parent().ok_or(io::ErrorKind::InvalidData)?)?;
        if !parent.starts_with(root) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let Some(mut remaining) = size else {
            if !verify {
                fs::create_dir(path)?
            }
            continue;
        };
        let mut file = if verify {
            fs::File::open(paths::within(root, &path)?)?
        } else {
            fs::File::create_new(path)?
        };
        while remaining > 0 {
            let n = remaining.min(buf.len() as u64) as usize;
            stream.read_exact(&mut buf[..n])?;
            if verify {
                file.read_exact(&mut original[..n])?;
                if original[..n] != buf[..n] {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            } else {
                file.write_all(&buf[..n])?
            }
            remaining -= n as u64;
        }
        if !verify {
            file.sync_all()?
        }
    }
    if stream.read(&mut buf)? != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn erase(root: &Path, files: &Files) -> io::Result<()> {
    if &list(root)? != files {
        return Err(io::Error::other("target changed"));
    }
    for (rel, size) in files.iter().rev() {
        let path = paths::within(root, &root.join(rel))?;
        if size.is_some() {
            fs::remove_file(path)?
        } else {
            fs::remove_dir(path)?
        }
    }
    fs::remove_dir(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_delete() -> io::Result<()> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let root = base.join(format!("clean-{}", std::process::id()));
        fs::create_dir(&root)?;
        let root = paths::checked(&root)?;
        let src = root.join("cache");
        fs::create_dir(&src)?;
        fs::create_dir(src.join("empty"))?;
        fs::write(src.join("log"), b"abc")?;
        let files = list(&src)?;
        assert_eq!(files.iter().filter_map(|(_, s)| *s).sum::<u64>(), 3);
        let archive = root.join("copy.zst");
        pack(&src, &files, &archive)?;
        unpack(&src, &archive, true)?;
        erase(&src, &files)?;
        assert!(!src.exists());
        unpack(&src, &archive, false)?;
        assert!(src.join("empty").is_dir());
        assert_eq!(fs::read(src.join("log"))?, b"abc");
        assert!(unpack(&src, &archive, false).is_err());
        fs::write(src.join("log"), b"xyz")?;
        assert!(unpack(&src, &archive, true).is_err());
        erase(&src, &files)?;
        fs::remove_file(archive)?;
        fs::remove_dir(root)
    }

    #[test]
    fn hardlink_bytes_match_scanner() -> io::Result<()> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let root = base.join(format!("hardlink-{}", std::process::id()));
        fs::create_dir(&root)?;
        let src = root.join("cache");
        fs::create_dir(&src)?;
        let file = src.join("blob");
        fs::write(&file, b"abc")?;
        fs::hard_link(&file, src.join("alias"))?;
        let naive = list(&src)?
            .iter()
            .filter_map(|(_, size)| *size)
            .sum::<u64>();
        assert_eq!(naive, 6);
        assert_eq!(scanner::unique_bytes(&src)?, 3);
        fs::remove_file(src.join("alias"))?;
        fs::remove_file(file)?;
        fs::remove_dir(src)?;
        fs::remove_dir(root)
    }

    #[test]
    fn quarantine_restore_round_trip() -> io::Result<()> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let root = base.join(format!("restore-{}", std::process::id()));
        fs::create_dir(&root)?;
        let vault_dir = root.join("vault");
        fs::create_dir(&vault_dir)?;
        TEST_VAULT.with(|slot| *slot.borrow_mut() = Some(vault_dir.clone()));
        let src = root.join("Sessions");
        fs::create_dir(&src)?;
        fs::write(src.join("chat.jsonl"), b"hello")?;
        let files = list(&src)?;
        let id = format!("{}-{}", Utc::now().timestamp_micros(), std::process::id());
        let archive = vault_dir.join(format!("{id}.zst"));
        pack(&src, &files, &archive)?;
        erase(&src, &files)?;
        assert!(!src.exists());
        let record = QuarantineEntry {
            app_name: "test".into(),
            original_path: src.to_string_lossy().into_owned(),
            archive_path: archive.to_string_lossy().into_owned(),
            original_bytes: 5,
            compressed_bytes: fs::metadata(&archive)?.len(),
            created_at: Utc::now().to_rfc3339(),
            expires_at: (Utc::now() + chrono::Duration::days(14)).to_rfc3339(),
            restored: false,
            id: id.clone(),
        };
        serde_json::to_writer(
            fs::File::create_new(vault_dir.join(format!("{id}.json")))?,
            &record,
        )?;
        let mixed = src.to_string_lossy().to_ascii_uppercase();
        assert!(paths::same_path(Path::new(&mixed), &src));
        let restored = restore(&id)?;
        assert!(restored.restored);
        assert_eq!(fs::read(src.join("chat.jsonl"))?, b"hello");
        TEST_VAULT.with(|slot| *slot.borrow_mut() = None);
        fs::remove_file(src.join("chat.jsonl"))?;
        fs::remove_dir(&src)?;
        fs::remove_file(vault_dir.join(format!("{id}.json")))?;
        fs::remove_file(vault_dir.join(format!("{id}.restored.json")))?;
        fs::remove_file(archive)?;
        fs::remove_dir(vault_dir)?;
        fs::remove_dir(root)
    }

    #[test]
    fn restore_path_compare_is_case_insensitive() -> io::Result<()> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let root = base.join(format!("case-{}", std::process::id()));
        fs::create_dir_all(&root)?;
        let mixed = PathBuf::from(root.to_string_lossy().to_ascii_uppercase());
        assert!(paths::same_path(&root, &mixed));
        fs::remove_dir(root)
    }
    #[test]
    fn unsafe_archive_names() {
        for path in [
            r"..\a",
            r"C:\Windows",
            "file:stream",
            r"\\server\share",
            "auth.json",
            ".env",
            "chats",
        ] {
            assert!(relative_in(None, Path::new(path)).is_err(), "{path}");
        }
        assert!(relative_in(None, Path::new("settings.json")).is_err());
        assert!(relative_in(None, Path::new("config.toml")).is_err());
        assert!(relative_in(None, Path::new("mcp.json")).is_err());
        assert!(relative_in(None, Path::new("CLAUDE.md")).is_err());
        assert!(relative_in(
            Some(Path::new(
                r"C:\Users\demo\AppData\Roaming\Cursor\CachedData"
            )),
            Path::new("settings.json")
        )
        .is_ok());
        assert!(relative_in(
            Some(Path::new(r"C:\Users\demo\AppData\Roaming\Cursor\User")),
            Path::new("settings.json")
        )
        .is_err());
    }
}
