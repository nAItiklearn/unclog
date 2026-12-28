use crate::safety::paths;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

fn archive_dir() -> Result<PathBuf, String> {
    crate::datadir::join("cold-transcripts")
}

fn is_old_transcript(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .map(|age| age > Duration::from_secs(30 * 24 * 60 * 60))
        .unwrap_or(false)
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
}

pub fn preview() -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for (tool, root) in crate::registry::session_roots() {
        if !root.exists() {
            continue;
        }
        for entry in walkdir::WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            let path = entry.path();
            if is_old_transcript(path) {
                out.push(format!(
                    "Would compress {tool} transcript {} after confirmation.",
                    path.display()
                ));
            }
        }
    }
    if out.is_empty() {
        out.push("No transcripts older than 30 days were found.".to_string());
    }
    Ok(out)
}

pub fn apply() -> Result<u32, String> {
    let dest_root = archive_dir()?;
    fs::create_dir_all(&dest_root).map_err(|e| e.to_string())?;
    let mut count = 0u32;
    for (_tool, root) in crate::registry::session_roots() {
        if !root.exists() {
            continue;
        }
        for entry in walkdir::WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            let path = entry.path();
            if !is_old_transcript(path) {
                continue;
            }
            let checked = paths::checked(path).map_err(|e| e.to_string())?;
            let name = format!(
                "{}.zst",
                blake3::hash(checked.to_string_lossy().as_bytes()).to_hex()
            );
            let dest = dest_root.join(&name);
            let input = fs::read(&checked).map_err(|e| e.to_string())?;
            let compressed = zstd::encode_all(input.as_slice(), 3).map_err(|e| e.to_string())?;
            fs::write(&dest, compressed).map_err(|e| e.to_string())?;
            fs::write(
                dest_root.join(format!("{name}.json")),
                serde_json::json!({ "original": checked.to_string_lossy() }).to_string(),
            )
            .map_err(|e| e.to_string())?;
            fs::remove_file(&checked).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

pub fn restore(id: &str) -> Result<String, String> {
    if id.is_empty() || !id.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err("Cold archive id is invalid.".to_string());
    }
    let dest_root = archive_dir()?;
    let archive = dest_root.join(format!("{id}.zst"));
    let meta: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dest_root.join(format!("{id}.zst.json"))).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let original = PathBuf::from(
        meta.get("original")
            .and_then(|value| value.as_str())
            .ok_or("Cold archive metadata is missing the original path.")?,
    );
    if original.exists() {
        return Err("Original transcript path already exists.".to_string());
    }
    let bytes = fs::read(&archive).map_err(|e| e.to_string())?;
    let plain = zstd::decode_all(bytes.as_slice()).map_err(|e| e.to_string())?;
    if let Some(parent) = original.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        paths::checked(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&original, plain).map_err(|e| e.to_string())?;
    Ok(original.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_and_restore_old_fixture_transcript() {
        let root = crate::datadir::test_tmp("cold");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        crate::registry::set_test_home(Some(root.clone()));
        let sessions = root.join(".codex").join("sessions");
        fs::create_dir_all(&sessions).expect("sessions");
        let file = sessions.join("old.jsonl");
        fs::write(&file, "{\"text\":\"hello\"}\n").expect("write");
        let old = SystemTime::now() - Duration::from_secs(40 * 24 * 60 * 60);
        let handle = fs::File::options().write(true).open(&file).expect("open");
        handle.set_modified(old).expect("mtime");
        let preview = preview().expect("preview");
        assert!(preview.iter().any(|line| line.contains("old.jsonl")));
        assert_eq!(apply().expect("apply"), 1);
        assert!(!file.exists());
        crate::registry::set_test_home(None);
        crate::datadir::set_test_data_dir(None);
    }
}
