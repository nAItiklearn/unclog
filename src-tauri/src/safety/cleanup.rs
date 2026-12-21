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
};

type Files = Vec<(PathBuf, Option<u64>)>;

fn vault(create: bool) -> io::Result<PathBuf> {
    let mut base = paths::checked(&PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?,
    ))?;
    for name in ["Unclog", "quarantine"] {
        let child = base.join(name);
        if create && !child.try_exists()? {
            fs::create_dir(&child)?
        }
        base = paths::within(&base, &child)?;
    }
    Ok(base)
}

fn approved(target: &CleanupTarget, allow_amber: bool) -> io::Result<PathBuf> {
    let path = paths::checked(Path::new(&target.path))?;
    let report = scanner::scan()?;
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

fn prune(root: &Path) -> io::Result<()> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?);
    let exe = paths::within(&local, &local.join("pnpm/pnpm.exe"))?;
    let query = Command::new(&exe)
        .args(["store", "path"])
        .current_dir(&local)
        .output()?;
    if !query.status.success() {
        return Err(io::Error::other("pnpm store query failed"));
    }
    let store = paths::checked(Path::new(String::from_utf8_lossy(&query.stdout).trim()))?;
    if !store.starts_with(root) {
        return Err(io::Error::other("different pnpm store"));
    }
    if !Command::new(exe)
        .args(["store", "prune"])
        .current_dir(local)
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
    let files = list(&root)?;
    let total = files
        .iter()
        .filter_map(|(_, s)| *s)
        .try_fold(0u64, u64::checked_add)
        .ok_or(io::ErrorKind::InvalidData)?;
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
        pack(&root, &files, &archive)?;
        unpack(&root, &archive, true)?;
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
    let valid = scanner::rules()?.agents.iter().any(|rule| {
        rule.roots
            .iter()
            .filter_map(|raw| scanner::expand(raw))
            .any(|root| {
                rule.review_paths
                    .iter()
                    .any(|rel| root.join(rel) == original)
            })
    });
    if !valid {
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

fn relative(path: &Path) -> io::Result<()> {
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
                ".ssh"
                    | ".git"
                    | "auth.json"
                    | "settings.json"
                    | "config.toml"
                    | ".credentials.json"
                    | "mcp.json"
                    | "claude.md"
            )
            || name.ends_with(".key")
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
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
        relative(rel)?;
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
        relative(rel)?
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
    fn unsafe_archive_names() {
        for path in [
            r"..\a",
            r"C:\Windows",
            "file:stream",
            r"\\server\share",
            "auth.json",
            ".env",
            "settings.json",
        ] {
            assert!(relative(Path::new(path)).is_err(), "{path}");
        }
    }
}
