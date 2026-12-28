use crate::safety::paths;
use crate::types::SnapshotInfo;
use chrono::Utc;
use std::{
    fs,
    path::{Path, PathBuf},
};

const ROOT: &str = r"D:\UnclogData\snapshots";
const STORE_CAP_BYTES: u64 = 500 * 1024 * 1024;
const SKIP: &[&str] = &[
    "target",
    "node_modules",
    ".git",
    "dist",
    "build",
    ".venv",
    ".test-tmp",
];
const BINARY_EXT: &[&str] = &[
    "exe", "dll", "pdb", "png", "jpg", "jpeg", "gif", "webp", "ico", "zip", "7z", "wasm", "rlib",
    "o", "obj", "bin", "so", "dylib",
];

fn skip_name(name: &str) -> bool {
    SKIP.iter().any(|skip| name.eq_ignore_ascii_case(skip))
}

fn snapshot_dir(id: &str) -> Result<PathBuf, String> {
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == 'T' || ch == 'Z')
    {
        return Err("Snapshot id is invalid.".to_string());
    }
    Ok(PathBuf::from(ROOT).join(id))
}

fn gitignore_patterns(project: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(project.join(".gitignore")) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.trim_start_matches('/').replace('\\', "/"))
        .collect()
}

fn ignored(relative: &str, patterns: &[String]) -> bool {
    let normalized = relative.replace('\\', "/");
    patterns.iter().any(|pattern| {
        let trimmed = pattern.trim_end_matches('/');
        normalized == trimmed
            || normalized.starts_with(&format!("{trimmed}/"))
            || normalized.ends_with(&format!("/{trimmed}"))
            || (pattern.starts_with('*') && normalized.ends_with(pattern.trim_start_matches('*')))
    })
}

fn is_binary(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| BINARY_EXT.iter().any(|item| ext.eq_ignore_ascii_case(item)))
        .unwrap_or(false)
}

fn dir_bytes(path: &Path) -> u64 {
    let mut total = 0u64;
    if !path.exists() {
        return 0;
    }
    for entry in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if entry.file_type().is_file() {
            total = total.saturating_add(entry.metadata().map(|meta| meta.len()).unwrap_or(0));
        }
    }
    total
}

fn prune_oldest() -> Result<(), String> {
    let root = PathBuf::from(ROOT);
    if !root.exists() {
        return Ok(());
    }
    loop {
        let mut dirs: Vec<_> = fs::read_dir(&root)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        dirs.sort();
        if dir_bytes(&root) <= STORE_CAP_BYTES || dirs.len() <= 1 {
            return Ok(());
        }
        if let Some(oldest) = dirs.first() {
            fs::remove_dir_all(oldest).map_err(|e| e.to_string())?;
        } else {
            return Ok(());
        }
    }
}

pub fn create(project: &Path) -> Result<SnapshotInfo, String> {
    if !project.is_dir() {
        return Err("Project folder is missing.".to_string());
    }
    let id = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let dest = snapshot_dir(&id)?;
    fs::create_dir_all(dest.join("blobs")).map_err(|e| e.to_string())?;
    let patterns = gitignore_patterns(project);
    let mut file_count = 0u32;
    let mut bytes = 0u64;
    let mut manifest = Vec::new();
    for entry in walkdir::WalkDir::new(project)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            entry
                .file_name()
                .to_str()
                .map(|name| !skip_name(name))
                .unwrap_or(true)
        })
        .flatten()
    {
        let path = entry.path();
        if !path.is_file() || is_binary(path) {
            continue;
        }
        if paths::checked(path).is_err() {
            continue;
        }
        let relative = path
            .strip_prefix(project)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        if ignored(&relative, &patterns) {
            continue;
        }
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 2 * 1024 * 1024 {
            continue;
        }
        let data = fs::read(path).map_err(|e| e.to_string())?;
        let hash = blake3::hash(&data).to_hex().to_string();
        let blob = dest.join("blobs").join(&hash);
        if !blob.exists() {
            fs::write(&blob, &data).map_err(|e| e.to_string())?;
        }
        manifest.push(format!("{hash} {relative}"));
        file_count += 1;
        bytes += meta.len();
    }
    fs::write(dest.join("manifest.txt"), manifest.join("\n")).map_err(|e| e.to_string())?;
    prune_oldest()?;
    Ok(SnapshotInfo {
        id,
        created_at: Utc::now().to_rfc3339(),
        file_count,
        bytes,
    })
}

pub fn list() -> Result<Vec<SnapshotInfo>, String> {
    let root = PathBuf::from(ROOT);
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let manifest = entry.path().join("manifest.txt");
        if !manifest.exists() {
            continue;
        }
        let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
        let file_count = text.lines().filter(|line| !line.is_empty()).count() as u32;
        out.push(SnapshotInfo {
            id: entry.file_name().to_string_lossy().into_owned(),
            created_at: entry.file_name().to_string_lossy().into_owned(),
            file_count,
            bytes: dir_bytes(&entry.path()),
        });
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(out)
}

fn restore_target(project: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.contains("..") || Path::new(relative).is_absolute() {
        return Err("Snapshot path is outside the project.".to_string());
    }
    Ok(project.join(relative))
}

pub fn preview_restore(id: &str, project: &Path) -> Result<Vec<String>, String> {
    let manifest = snapshot_dir(id)?.join("manifest.txt");
    let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
    let mut preview = Vec::new();
    for line in text.lines().take(40) {
        if let Some((hash, relative)) = line.split_once(' ') {
            let target = restore_target(project, relative)?;
            let current = fs::read(&target).ok();
            let current_hash = current
                .as_ref()
                .map(|data| blake3::hash(data).to_hex().to_string());
            let state = match current_hash.as_deref() {
                Some(value) if value == hash => "unchanged",
                Some(_) => "would overwrite",
                None => "would recreate",
            };
            preview.push(format!(
                "{state}: {} from snapshot {id}. No files were changed.",
                target.display()
            ));
        }
    }
    Ok(preview)
}

pub fn restore_to(id: &str, project: &Path) -> Result<u32, String> {
    let manifest = snapshot_dir(id)?.join("manifest.txt");
    let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
    let mut restored = 0u32;
    for line in text.lines() {
        let Some((hash, relative)) = line.split_once(' ') else {
            continue;
        };
        let blob = snapshot_dir(id)?.join("blobs").join(hash);
        let target = restore_target(project, relative)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(&blob, &target).map_err(|e| e.to_string())?;
        restored += 1;
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_and_restore_round_trip_on_d_drive_copy() {
        let project = PathBuf::from(r"D:\unclog\.test-tmp\timemachine\project");
        let _ = fs::remove_dir_all(r"D:\unclog\.test-tmp\timemachine");
        fs::create_dir_all(&project).expect("project");
        fs::write(project.join("hello.txt"), "one").expect("write");
        fs::write(project.join(".gitignore"), "skip-me.txt\n").expect("ignore");
        fs::write(project.join("skip-me.txt"), "nope").expect("skip");
        let snap = create(&project).expect("snap");
        fs::write(project.join("hello.txt"), "two").expect("mutate");
        restore_to(&snap.id, &project).expect("restore");
        let text = fs::read_to_string(project.join("hello.txt")).expect("read");
        assert_eq!(text, "one");
        let preview = preview_restore(&snap.id, &project).expect("preview");
        assert!(preview.iter().any(|line| line.contains("hello.txt")));
    }

    #[test]
    fn rejects_path_escape_in_snapshot_id() {
        assert!(snapshot_dir("../secret").is_err());
    }
}
