use crate::safety::{drives, locks, paths};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use winreg::{
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ},
    RegKey,
};

fn mapping(key: &str) -> io::Result<(&'static str, &'static str, &'static str)> {
    match key {
        "OLLAMA_MODELS" => Ok((".ollama/models", "ollama", "ollama.exe")),
        "CARGO_HOME" => Ok((".cargo", "cargo", "cargo.exe")),
        "HF_HOME" => Ok((".cache/huggingface", "huggingface", "hf.exe")),
        "CLAUDE_CONFIG_DIR" => Ok((".claude", "claude", "claude.exe")),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

type Inventory = BTreeMap<PathBuf, Option<u64>>;

fn inventory(root: &Path) -> io::Result<Inventory> {
    paths::checked(root)?;
    let mut result = Inventory::new();
    for entry in walkdir::WalkDir::new(root)
        .follow_links(false)
        .follow_root_links(false)
        .min_depth(1)
    {
        let entry = entry?;
        let meta = fs::symlink_metadata(entry.path())?;
        if paths::blocked(meta.file_attributes()) || !(meta.is_file() || meta.is_dir()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let rel = entry.path().strip_prefix(root).map_err(io::Error::other)?;
        result.insert(rel.to_owned(), meta.is_file().then_some(meta.len()));
    }
    Ok(result)
}

fn verify(src: &Path, dest: &Path, files: &Inventory) -> io::Result<()> {
    if &inventory(src)? != files || &inventory(dest)? != files {
        return Err(io::Error::other("inventory changed"));
    }
    let mut a = vec![0; 65536];
    let mut b = vec![0; 65536];
    for (rel, size) in files {
        if size.is_none() {
            continue;
        }
        let mut original = fs::File::open(paths::within(src, &src.join(rel))?)?;
        let mut copy = fs::File::open(paths::within(dest, &dest.join(rel))?)?;
        loop {
            let n = original.read(&mut a)?;
            copy.read_exact(&mut b[..n])?;
            if a[..n] != b[..n] || (n == 0 && copy.read(&mut b)? != 0) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            if n == 0 {
                break;
            }
        }
    }
    Ok(())
}

fn remove_created_tree(root: &Path) -> io::Result<()> {
    if !root.try_exists()? {
        return Ok(());
    }
    let root = paths::checked(root)?;
    let mut entries = walkdir::WalkDir::new(&root)
        .follow_links(false)
        .follow_root_links(false)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.depth()));
    for entry in entries {
        let path = entry.path();
        if entry.file_type().is_file() {
            fs::remove_file(path)?;
        } else if entry.file_type().is_dir() {
            fs::remove_dir(path)?;
        } else {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}

fn stage(src: &Path, dest: &Path, files: &Inventory) -> io::Result<()> {
    fs::create_dir(dest)?;
    let staged = (|| {
        for (rel, size) in files {
            let target = dest.join(rel);
            let parent = target.parent().ok_or(io::ErrorKind::InvalidInput)?;
            if !paths::checked(parent)?.starts_with(paths::checked(dest)?) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            if size.is_some() {
                let mut input = fs::File::open(paths::within(src, &src.join(rel))?)?;
                let mut out = fs::File::create_new(target)?;
                io::copy(&mut input, &mut out)?;
                out.set_modified(input.metadata()?.modified()?)?;
                out.sync_all()?;
            } else {
                fs::create_dir(target)?
            }
        }
        verify(src, dest, files)
    })();
    if staged.is_err() {
        let _ = remove_created_tree(dest);
    }
    staged
}

/// Copy only from a default location. Retain the source as a rollback copy.
/// Caller must present the encryption warning before allowing an unprotected target.
pub fn relocate(key: &str, letter: char, allow_unprotected: bool) -> io::Result<u64> {
    let (relative, name, exe) = mapping(key)?;
    let home = PathBuf::from(std::env::var_os("USERPROFILE").ok_or(io::ErrorKind::NotFound)?);
    let src = paths::within(&home, &home.join(relative))?;
    if !src.is_dir() || !src.starts_with(r"\\?\C:\") || letter == 'C' {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let env = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", KEY_READ | KEY_SET_VALUE)?;
    let prior = match env.get_raw_value(key) {
        Ok(v) if v.vtype == REG_SZ => Some(env.get_value::<String, _>(key)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        _ => return Err(io::Error::other("unsupported environment value")),
    };
    for value in prior
        .iter()
        .map(PathBuf::from)
        .chain(std::env::var_os(key).map(PathBuf::from))
    {
        if paths::checked(&value)? != src {
            return Err(io::Error::other("custom location already configured"));
        }
    }
    let drives = drives::drive_info()?;
    let drive = drives
        .iter()
        .find(|d| d.drive_letter == format!("{letter}:") && d.is_ntfs)
        .ok_or(io::ErrorKind::Unsupported)?;
    if drive.bitlocker_status != crate::types::BitLockerStatus::Encrypted && !allow_unprotected {
        return Err(io::Error::other("destination encryption unconfirmed"));
    }
    let processes = locks::snapshot();
    if locks::blocker(&processes, exe, &[]).is_some()
        || locks::blocker(&processes, "node.exe", &[name]).is_some()
    {
        return Err(io::Error::other("application running"));
    }
    let files = inventory(&src)?;
    let bytes = files
        .values()
        .flatten()
        .try_fold(0u64, |n, s| n.checked_add(*s))
        .ok_or(io::ErrorKind::InvalidData)?;
    if !drives::enough_space(drive.free_bytes, bytes) {
        return Err(io::Error::other("insufficient space"));
    }
    locks::probe(&home, &src)?;
    let base = crate::datadir::data_dir().map_err(io::Error::other)?;
    let dest_letter = base
        .to_string_lossy()
        .chars()
        .next()
        .map(|ch| ch.to_ascii_uppercase())
        .ok_or(io::ErrorKind::InvalidInput)?;
    if dest_letter != letter {
        return Err(io::Error::other(
            "configured Unclog data folder is not on the selected destination drive",
        ));
    }
    let base = crate::safety::acl::ensure_private_dir(&base)?;
    let dest = base.join(name);
    if dest.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let value = dest.to_string_lossy().into_owned();
    let journal_path = base.join(format!("{name}.rollback.jsonl"));
    let mut journal = fs::File::create_new(&journal_path)?;
    writeln!(
        journal,
        "{}",
        serde_json::json!({"key":key,"previous":prior,"source":src,"target":value,"bytes":bytes})
    )?;
    journal.sync_all()?;
    drop(journal);
    let finished = (|| {
        stage(&src, &dest, &files)?;
        let current = match env.get_value::<String, _>(key) {
            Ok(v) => Some(v),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if current != prior {
            return Err(io::Error::other("environment changed during copy"));
        }
        env.set_value(key, &value)?;
        let _ = crate::broadcast::setting_change();
        Ok(bytes)
    })();
    if finished.is_err() {
        let _ = remove_created_tree(&dest);
        let _ = fs::remove_file(&journal_path);
    }
    finished
}

/// Delete the retained C: source only after the destination copy is verified.
pub fn discard_rollback(key: &str) -> io::Result<u64> {
    let (relative, name, exe) = mapping(key)?;
    let home = PathBuf::from(std::env::var_os("USERPROFILE").ok_or(io::ErrorKind::NotFound)?);
    let src = paths::within(&home, &home.join(relative))?;
    if !src.is_dir() || !src.starts_with(r"\\?\C:\") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let env = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Environment", KEY_READ)?;
    let current: String = env.get_value(key)?;
    let dest = paths::checked(Path::new(&current))?;
    if dest.starts_with(r"\\?\C:\") || !dest.starts_with(r"\\?\") {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let expected = paths::checked(
        &crate::datadir::data_dir()
            .map_err(io::Error::other)?
            .join(name),
    )?;
    if !paths::same_path(&dest, &expected) {
        return Err(io::Error::other(
            "environment does not point at the configured Unclog data folder",
        ));
    }
    let processes = locks::snapshot();
    if locks::blocker(&processes, exe, &[]).is_some()
        || locks::blocker(&processes, "node.exe", &[name]).is_some()
    {
        return Err(io::Error::other("application running"));
    }
    let files = inventory(&src)?;
    verify(&src, &dest, &files)?;
    let bytes = files
        .values()
        .flatten()
        .try_fold(0u64, |n, s| n.checked_add(*s))
        .ok_or(io::ErrorKind::InvalidData)?;
    locks::probe(&home, &src)?;
    remove_created_tree(&src)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whitelist() {
        for key in [
            "OLLAMA_MODELS",
            "CARGO_HOME",
            "HF_HOME",
            "CLAUDE_CONFIG_DIR",
        ] {
            assert!(mapping(key).is_ok())
        }
        assert!(mapping("PATH").is_err());
        assert!(mapping("../HF_HOME").is_err());
    }
    #[test]
    fn copy_preserves_source_and_detects_same_length_corruption() -> io::Result<()> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let root = base.join(format!("copy-{}", std::process::id()));
        fs::create_dir(&root)?;
        let src = root.join("src");
        let dest = root.join("dest");
        fs::create_dir(&src)?;
        fs::write(src.join("data"), b"abc")?;
        fs::create_dir(src.join("empty"))?;
        let files = inventory(&src)?;
        stage(&src, &dest, &files)?;
        assert!(dest.join("empty").is_dir());
        assert!(stage(&src, &dest, &files).is_err());
        assert!(dest.exists());
        fs::write(dest.join("data"), b"def")?;
        assert!(verify(&src, &dest, &files).is_err());
        assert_eq!(fs::read(src.join("data"))?, b"abc");
        fs::remove_file(dest.join("data"))?;
        fs::remove_dir(dest.join("empty"))?;
        fs::remove_dir(&dest)?;
        let broken = Inventory::from([(PathBuf::from("missing"), Some(3))]);
        assert!(stage(&src, &dest, &broken).is_err());
        assert!(!dest.exists());
        fs::remove_file(src.join("data"))?;
        fs::remove_dir(src.join("empty"))?;
        fs::remove_dir(src)?;
        fs::remove_dir(root)
    }
}
