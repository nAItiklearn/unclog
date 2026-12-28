use crate::safety::paths;
use crate::types::SnapshotInfo;
use chrono::Utc;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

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

#[derive(Serialize, Deserialize)]
struct SnapshotMeta {
    project: String,
    created_at: String,
}

fn skip_name(name: &str) -> bool {
    SKIP.iter().any(|skip| name.eq_ignore_ascii_case(skip))
}

fn store_root() -> Result<PathBuf, String> {
    let root = crate::datadir::snapshots_dir()?;
    fs::create_dir_all(root.join("blobs")).map_err(|e| e.to_string())?;
    fs::create_dir_all(root.join("sets")).map_err(|e| e.to_string())?;
    Ok(root)
}

fn snapshot_dir(id: &str) -> Result<PathBuf, String> {
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == 'T' || ch == 'Z')
    {
        return Err("Snapshot id is invalid.".to_string());
    }
    Ok(store_root()?.join("sets").join(id))
}

fn blob_path(hash: &str) -> Result<PathBuf, String> {
    if hash.len() != 64 || !hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err("Snapshot blob hash is invalid.".to_string());
    }
    Ok(store_root()?.join("blobs").join(hash))
}

fn gitignore(project: &Path) -> Gitignore {
    let mut builder = GitignoreBuilder::new(project);
    let file = project.join(".gitignore");
    if file.exists() {
        let _ = builder.add(file);
    }
    builder.build().unwrap_or_else(|_| Gitignore::empty())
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
    let sets = store_root()?.join("sets");
    loop {
        let mut dirs: Vec<_> = fs::read_dir(&sets)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        dirs.sort();
        if dir_bytes(&store_root()?) <= STORE_CAP_BYTES || dirs.len() <= 1 {
            return Ok(());
        }
        if let Some(oldest) = dirs.first() {
            fs::remove_dir_all(oldest).map_err(|e| e.to_string())?;
        } else {
            return Ok(());
        }
    }
}

fn project_key(project: &Path) -> Result<String, String> {
    paths::comparable_key(project).map_err(|e| e.to_string())
}

fn restore_target(project: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.is_empty()
        || relative.contains('\0')
        || Path::new(relative).is_absolute()
        || relative.contains(':')
    {
        return Err("Snapshot path is outside the project.".to_string());
    }
    let mut current = project.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(name) => current.push(name),
            _ => return Err("Snapshot path is outside the project.".to_string()),
        }
        if current.exists() {
            paths::checked(&current).map_err(|e| format!("Restore path blocked: {e}"))?;
        } else if let Some(parent) = current.parent() {
            if parent.exists() {
                paths::checked(parent).map_err(|e| format!("Restore parent blocked: {e}"))?;
            }
        }
    }
    let project_checked = if project.exists() {
        paths::checked(project).map_err(|e| e.to_string())?
    } else {
        project.to_path_buf()
    };
    if !current.starts_with(project) && !current.starts_with(&project_checked) {
        return Err("Snapshot path is outside the project.".to_string());
    }
    Ok(current)
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        paths::checked(parent).map_err(|e| format!("Restore parent blocked: {e}"))?;
    }
    let tmp = path.with_extension(format!(
        "{}.unclog.tmp",
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("tmp")
    ));
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn read_verified_blob(hash: &str) -> Result<Vec<u8>, String> {
    let path = blob_path(hash)?;
    let data = fs::read(&path).map_err(|e| format!("Missing snapshot blob {hash}: {e}"))?;
    let actual = blake3::hash(&data).to_hex().to_string();
    if actual != hash {
        return Err(format!("Snapshot blob {hash} failed hash verification."));
    }
    Ok(data)
}

fn load_meta(id: &str) -> Result<SnapshotMeta, String> {
    let path = snapshot_dir(id)?.join("meta.json");
    if !path.exists() {
        return Err(
            "This snapshot was created before project binding and cannot be restored. Create a new snapshot."
                .to_string(),
        );
    }
    serde_json::from_str(&fs::read_to_string(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

fn require_same_project(id: &str, project: &Path) -> Result<(), String> {
    let meta = load_meta(id)?;
    if project_key(Path::new(&meta.project))? != project_key(project)? {
        return Err(format!(
            "Snapshot {id} belongs to {} and cannot be restored into {}.",
            meta.project,
            project.display()
        ));
    }
    Ok(())
}

pub fn create(project: &Path) -> Result<SnapshotInfo, String> {
    if !project.is_dir() {
        return Err("Project folder is missing.".to_string());
    }
    let checked = paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))?;
    let id = Utc::now().format("%Y%m%dT%H%M%S%3fZ").to_string();
    let dest = snapshot_dir(&id)?;
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let ignore = gitignore(&checked);
    let mut file_count = 0u32;
    let mut bytes = 0u64;
    let mut manifest = Vec::new();
    for entry in walkdir::WalkDir::new(&checked)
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
        if ignore.matched_path_or_any_parents(path, false).is_ignore() {
            continue;
        }
        let relative = path
            .strip_prefix(&checked)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 2 * 1024 * 1024 {
            continue;
        }
        let data = fs::read(path).map_err(|e| e.to_string())?;
        let hash = blake3::hash(&data).to_hex().to_string();
        let blob = blob_path(&hash)?;
        if !blob.exists() {
            atomic_write(&blob, &data)?;
        }
        manifest.push(format!("{hash} {relative}"));
        file_count += 1;
        bytes += meta.len();
    }
    fs::write(dest.join("manifest.txt"), manifest.join("\n")).map_err(|e| e.to_string())?;
    let meta = SnapshotMeta {
        project: checked
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string(),
        created_at: Utc::now().to_rfc3339(),
    };
    fs::write(
        dest.join("meta.json"),
        serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    prune_oldest()?;
    Ok(SnapshotInfo {
        id,
        created_at: meta.created_at,
        file_count,
        bytes,
    })
}

pub fn list() -> Result<Vec<SnapshotInfo>, String> {
    let sets = store_root()?.join("sets");
    if !sets.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(sets).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let manifest = entry.path().join("manifest.txt");
        if !manifest.exists() {
            continue;
        }
        let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
        let file_count = text.lines().filter(|line| !line.is_empty()).count() as u32;
        let created_at = fs::read_to_string(entry.path().join("meta.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<SnapshotMeta>(&text).ok())
            .map(|meta| meta.created_at)
            .unwrap_or_else(|| entry.file_name().to_string_lossy().into_owned());
        out.push(SnapshotInfo {
            id: entry.file_name().to_string_lossy().into_owned(),
            created_at,
            file_count,
            bytes: dir_bytes(&entry.path()),
        });
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(out)
}

pub fn preview_restore(id: &str, project: &Path) -> Result<Vec<String>, String> {
    require_same_project(id, project)?;
    let manifest = snapshot_dir(id)?.join("manifest.txt");
    let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
    let mut preview = Vec::new();
    for line in text.lines() {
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

pub fn file_diff(id: &str, project: &Path, relative: &str) -> Result<String, String> {
    require_same_project(id, project)?;
    let manifest =
        fs::read_to_string(snapshot_dir(id)?.join("manifest.txt")).map_err(|e| e.to_string())?;
    let hash = manifest
        .lines()
        .find_map(|line| {
            let (found, path) = line.split_once(' ')?;
            (path == relative).then_some(found.to_string())
        })
        .ok_or("That file is not in the snapshot.")?;
    let snapshot = String::from_utf8_lossy(&read_verified_blob(&hash)?).into_owned();
    let current = fs::read_to_string(restore_target(project, relative)?).unwrap_or_default();
    Ok(format!(
        "--- current ---\n{}\n--- snapshot ---\n{}",
        current.chars().take(4000).collect::<String>(),
        snapshot.chars().take(4000).collect::<String>()
    ))
}

pub fn restore_to(id: &str, project: &Path, only: Option<&[String]>) -> Result<u32, String> {
    require_same_project(id, project)?;
    let safety = create(project)?;
    let manifest = snapshot_dir(id)?.join("manifest.txt");
    let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
    let mut restored = 0u32;
    for line in text.lines() {
        let Some((hash, relative)) = line.split_once(' ') else {
            continue;
        };
        if let Some(filter) = only {
            if !filter.iter().any(|item| item == relative) {
                continue;
            }
        }
        let data = read_verified_blob(hash)?;
        let target = restore_target(project, relative)?;
        atomic_write(&target, &data)?;
        restored += 1;
    }
    let _ = safety;
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_and_restore_round_trip_on_d_drive_copy() {
        let root = crate::datadir::test_tmp("timemachine");
        let _ = fs::remove_dir_all(&root);
        let project = root.join("project");
        fs::create_dir_all(&project).expect("project");
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        fs::write(project.join("hello.txt"), "one").expect("write");
        fs::write(project.join(".gitignore"), "skip-me.txt\n").expect("ignore");
        fs::write(project.join("skip-me.txt"), "nope").expect("skip");
        let snap = create(&project).expect("snap");
        fs::write(project.join("hello.txt"), "two").expect("mutate");
        restore_to(&snap.id, &project, None).expect("restore");
        let text = fs::read_to_string(project.join("hello.txt")).expect("read");
        assert_eq!(text, "one");
        let preview = preview_restore(&snap.id, &project).expect("preview");
        assert!(preview.iter().any(|line| line.contains("hello.txt")));
        crate::datadir::set_test_data_dir(None);
    }

    #[test]
    fn rejects_path_escape_in_snapshot_id() {
        assert!(snapshot_dir("../secret").is_err());
        let project = crate::datadir::test_tmp("tm-escape");
        assert!(restore_target(&project, r"..\secret").is_err());
        assert!(restore_target(&project, r"C:\Windows\notepad.exe").is_err());
        assert!(restore_target(&project, "C:foo").is_err());
    }

    #[test]
    fn refuses_restore_into_a_different_project() {
        let root = crate::datadir::test_tmp("tm-bind");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("a")).expect("a");
        fs::create_dir_all(root.join("b")).expect("b");
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        fs::write(root.join("a").join("hello.txt"), "one").expect("write");
        let snap = create(&root.join("a")).expect("snap");
        assert!(restore_to(&snap.id, &root.join("b"), None).is_err());
        crate::datadir::set_test_data_dir(None);
    }
}
