use crate::types::CompressPreview;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn compact_exe() -> PathBuf {
    PathBuf::from(r"C:\Windows\System32\compact.exe")
}

fn require_d_drive(path: &Path) -> Result<PathBuf, String> {
    let raw = path.to_string_lossy().replace('/', "\\");
    let local = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    if !local.to_ascii_uppercase().starts_with("D:\\") {
        return Err("LZX compression tests and execution stay on D:.".to_string());
    }
    Ok(PathBuf::from(local))
}

pub fn preview(path: &Path) -> Result<CompressPreview, String> {
    if !path.exists() {
        return Err(format!("{} is missing", path.display()));
    }
    let mut bytes = 0u64;
    if path.is_file() {
        bytes = fs::metadata(path).map_err(|e| e.to_string())?.len();
    } else {
        for entry in walkdir::WalkDir::new(path)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            if entry.path().is_file() {
                bytes += entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            }
        }
    }
    Ok(CompressPreview {
        path: path.to_string_lossy().into_owned(),
        bytes,
        command_preview: format!(
            "compact /c /s /exe:lzx \"{}\"  (preview only; not executed)",
            path.display()
        ),
    })
}

fn run_compact(path: &Path, args: &[&str]) -> Result<String, String> {
    let checked = require_d_drive(path)?;
    if !checked.exists() {
        return Err(format!("{} is missing", checked.display()));
    }
    let output = Command::new(compact_exe())
        .args(args)
        .arg(&checked)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn compress(path: &Path) -> Result<String, String> {
    run_compact(path, &["/c", "/s", "/exe:lzx"])
}

pub fn decompress(path: &Path) -> Result<String, String> {
    run_compact(path, &["/u", "/s"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_counts_temp_folder() {
        let dir = PathBuf::from(r"D:\unclog\.test-tmp\compress");
        let _ = fs::create_dir_all(&dir);
        fs::write(dir.join("a.txt"), "hello").expect("write");
        let preview = preview(&dir).expect("preview");
        assert!(preview.bytes >= 5);
        assert!(preview.command_preview.contains("preview only"));
    }

    #[test]
    fn compact_and_rollback_on_d_drive_copy() {
        let dir = PathBuf::from(r"D:\unclog\.test-tmp\lzx-live");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(
            dir.join("payload.txt"),
            "lzx rollback test payload\n".repeat(200),
        )
        .expect("write");
        compress(&dir).expect("compress");
        let listed = Command::new(compact_exe())
            .args(["/s"])
            .arg(&dir)
            .output()
            .expect("query");
        let text = String::from_utf8_lossy(&listed.stdout);
        assert!(
            text.to_ascii_lowercase().contains("lzx") || text.contains("Compressed"),
            "{text}"
        );
        decompress(&dir).expect("decompress");
        let restored = fs::read_to_string(dir.join("payload.txt")).expect("read");
        assert!(restored.contains("lzx rollback test payload"));
    }

    #[test]
    fn refuses_non_d_drive_paths() {
        assert!(require_d_drive(Path::new(r"C:\Windows")).is_err());
    }
}
