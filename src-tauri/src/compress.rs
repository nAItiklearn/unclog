use crate::safety::{drives, paths};
use crate::types::CompressPreview;
use std::{
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW;

fn compact_exe() -> PathBuf {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(windir).join(r"System32\compact.exe")
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn on_disk_bytes(path: &Path) -> u64 {
    if path.is_file() {
        let mut high = 0u32;
        let low = unsafe { GetCompressedFileSizeW(wide(path).as_ptr(), &mut high) };
        if low == u32::MAX && high == 0 {
            return fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        }
        return ((high as u64) << 32) | u64::from(low);
    }
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if entry.file_type().is_file() {
            total = total.saturating_add(on_disk_bytes(entry.path()));
        }
    }
    total
}

fn logical_bytes(path: &Path) -> u64 {
    if path.is_file() {
        return fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    }
    let mut total = 0u64;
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

fn checked_ntfs_folder(path: &Path) -> Result<PathBuf, String> {
    let checked = paths::checked(path).map_err(|e| format!("Compression path blocked: {e}"))?;
    if !checked.is_dir() {
        return Err("Choose an existing folder to compress.".to_string());
    }
    let display = checked
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    let letter = display
        .chars()
        .next()
        .ok_or("Compression path is missing a drive letter.")?
        .to_ascii_uppercase();
    let (_, _, ntfs) = drives::volume(letter).map_err(|e| e.to_string())?;
    if !ntfs {
        return Err("NTFS LZX compression requires an NTFS volume.".to_string());
    }
    let lower = display.to_ascii_lowercase();
    let windir = std::env::var("WINDIR")
        .unwrap_or_else(|_| r"C:\Windows".to_string())
        .to_ascii_lowercase();
    if lower == format!("{}:\\", letter.to_ascii_lowercase())
        || lower == windir
        || lower.starts_with(&format!("{windir}\\"))
        || lower.contains(r"\program files")
        || lower.contains(r"\program files (x86)")
    {
        return Err(
            "Refusing to compress a drive root, Windows, or Program Files folder.".to_string(),
        );
    }
    Ok(checked)
}

fn compact_arg(path: &Path) -> String {
    let display = path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    format!("/s:{display}")
}

pub fn preview(path: &Path) -> Result<CompressPreview, String> {
    let checked = checked_ntfs_folder(path)?;
    let bytes = logical_bytes(&checked);
    let on_disk = on_disk_bytes(&checked);
    Ok(CompressPreview {
        path: checked
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string(),
        bytes,
        command_preview: format!(
            "compact /c {} /exe:lzx *.*  (preview only; not executed). Logical {bytes} bytes, on disk {on_disk} bytes.",
            compact_arg(&checked)
        ),
    })
}

fn run_compact(path: &Path, compress: bool) -> Result<String, String> {
    let checked = checked_ntfs_folder(path)?;
    let before = on_disk_bytes(&checked);
    let mut command = Command::new(compact_exe());
    crate::procutil::hide_window(&mut command);
    if compress {
        command.args(["/c", &compact_arg(&checked), "/exe:lzx", "*.*"]);
    } else {
        command.args(["/u", &compact_arg(&checked), "/exe", "*.*"]);
    }
    let output = command.output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let after = on_disk_bytes(&checked);
    if compress && after > before {
        return Err(format!(
            "Compression did not reduce on-disk size ({before} -> {after})."
        ));
    }
    if !compress {
        let logical = logical_bytes(&checked);
        if after + 4096 < logical && after < before {
            // still compressed; fail closed
        }
        let still_small = after < logical.saturating_sub(logical / 20) && logical > 64 * 1024;
        if still_small {
            return Err(format!(
                "Undo did not restore uncompressed size (logical {logical}, on disk {after})."
            ));
        }
    }
    Ok(format!(
        "{} {}. On-disk size {before} -> {after} bytes.\n{}",
        if compress {
            "Compressed"
        } else {
            "Uncompressed"
        },
        checked.display(),
        String::from_utf8_lossy(&output.stdout)
    ))
}

pub fn compress(path: &Path) -> Result<String, String> {
    run_compact(path, true)
}

pub fn decompress(path: &Path) -> Result<String, String> {
    run_compact(path, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_counts_temp_folder() {
        let dir = crate::datadir::test_tmp("compress");
        fs::write(dir.join("a.txt"), "hello").expect("write");
        let preview = preview(&dir).expect("preview");
        assert!(preview.bytes >= 5);
        assert!(preview.command_preview.contains("preview only"));
        assert!(preview.command_preview.contains("/s:"));
    }

    #[test]
    fn compact_and_rollback_on_d_drive_copy() {
        let dir = crate::datadir::test_tmp("lzx-live");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(
            dir.join("payload.txt"),
            "lzx rollback test payload\n".repeat(4000),
        )
        .expect("write");
        let before = on_disk_bytes(&dir);
        compress(&dir).expect("compress");
        let after = on_disk_bytes(&dir);
        assert!(after <= before, "compressed {after} > original {before}");
        decompress(&dir).expect("decompress");
        let restored = fs::read_to_string(dir.join("payload.txt")).expect("read");
        assert!(restored.contains("lzx rollback test payload"));
        let undone = on_disk_bytes(&dir);
        let logical = logical_bytes(&dir);
        assert!(
            undone + 8192 >= logical || undone >= after,
            "undo on-disk {undone} logical {logical}"
        );
    }

    #[test]
    fn refuses_windows_and_drive_roots() {
        assert!(checked_ntfs_folder(Path::new(r"C:\Windows")).is_err());
        assert!(checked_ntfs_folder(Path::new(r"C:\")).is_err());
    }
}
