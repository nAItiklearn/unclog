use super::paths;
use std::{
    ffi::OsString,
    fs, io,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
    ptr::null,
};
use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};
use windows_sys::Win32::{Storage::FileSystem::MoveFileW, System::RestartManager::*};

pub fn snapshot() -> System {
    System::new_with_specifics(
        RefreshKind::nothing()
            .with_processes(ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always)),
    )
}

fn matches_process(name: &str, args: &[OsString], exe: &str, hints: &[&str]) -> bool {
    name.eq_ignore_ascii_case(exe)
        && ((!exe.eq_ignore_ascii_case("node.exe") && hints.is_empty())
            || args.iter().any(|arg| {
                let arg = arg
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .replace('\\', "/");
                hints
                    .iter()
                    .any(|h| !h.trim().is_empty() && arg.contains(&h.to_ascii_lowercase()))
            }))
}

pub fn blocker(system: &System, exe: &str, hints: &[&str]) -> Option<u32> {
    system.processes().iter().find_map(|(pid, p)| {
        matches_process(&p.name().to_string_lossy(), p.cmd(), exe, hints).then(|| pid.as_u32())
    })
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    // SAFETY: both buffers are terminated and live through the call. MoveFileW refuses replacement.
    if unsafe { MoveFileW(wide(from).as_ptr(), wide(to).as_ptr()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Only for an approved mutation after checking processes. Never run during a scan.
pub fn probe(root: &Path, target: &Path) -> io::Result<()> {
    let path = paths::within(root, target)?;
    let tmp = path.with_file_name(format!(".unclog_locktest_{}", std::process::id()));
    match rename_new(&path, &tmp) {
        Ok(()) => rename_new(&tmp, &path).map_err(|e| {
            io::Error::other(format!(
                "Restore failed, original remains at {}: {e}",
                tmp.display()
            ))
        }),
        Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
            let pids = owners(&path);
            Err(io::Error::new(
                e.kind(),
                format!("{e}, blocking PIDs {pids:?}"),
            ))
        }
        Err(e) => Err(e),
    }
}

fn owners(path: &Path) -> Vec<u32> {
    let files: Vec<_> = walkdir::WalkDir::new(path)
        .follow_links(false)
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|e| {
            fs::symlink_metadata(e.path()).is_ok_and(|m| !paths::blocked(m.file_attributes()))
        })
        .take(512)
        .flatten()
        .filter(|e| {
            e.file_type().is_file()
                && e.path().extension().is_some_and(|ext| {
                    ["sqlite", "vscdb", "lock"]
                        .iter()
                        .any(|x| ext.eq_ignore_ascii_case(x))
                })
        })
        .take(16)
        .map(|e| wide(e.path()))
        .collect();
    if files.is_empty() {
        return vec![];
    }
    let names: Vec<_> = files.iter().map(|f| f.as_ptr()).collect();
    let mut key = [0u16; 33];
    let mut handle = 0;
    let mut info = [RM_PROCESS_INFO::default(); 64];
    let mut count = info.len() as u32;
    // SAFETY: session key has CCH_RM_SESSION_KEY+1 units, all arrays outlive the
    // calls and counts match capacities. Failure to identify owners never clears a lock.
    unsafe {
        if RmStartSession(&mut handle, 0, key.as_mut_ptr()) != 0 {
            return vec![];
        }
        let ok = RmRegisterResources(
            handle,
            names.len() as u32,
            names.as_ptr(),
            0,
            null(),
            0,
            null(),
        ) == 0
            && RmGetList(handle, &mut 0, &mut count, info.as_mut_ptr(), &mut 0) == 0;
        RmEndSession(handle);
        if !ok {
            return vec![];
        }
    }
    info.iter()
        .take(count as usize)
        .map(|p| p.Process.dwProcessId)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generic_node_is_never_enough() {
        assert!(!matches_process("node.exe", &[], "node.exe", &[]));
        assert!(!matches_process(
            "node.exe",
            &["vite.js".into()],
            "node.exe",
            &["codex"]
        ));
        assert!(matches_process(
            "Node.EXE",
            &[r"C:\bin\@openai\codex\cli.js".into()],
            "node.exe",
            &["codex"]
        ));
        assert!(matches_process("Cursor.exe", &[], "cursor.exe", &[]));
        assert!(!matches_process(
            "other.exe",
            &["codex".into()],
            "node.exe",
            &["codex"]
        ));
    }
    #[test]
    fn probe_restores_original_and_never_replaces_sibling() -> io::Result<()> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join(".test-tmp");
        fs::create_dir_all(&base)?;
        let dir = base.join(format!("probe-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let file = dir.join("test.lock");
        fs::write(&file, b"original")?;
        let sibling = dir.join("occupied");
        fs::write(&sibling, b"other")?;
        assert!(rename_new(&file, &sibling).is_err());
        assert_eq!(fs::read(&sibling)?, b"other");
        probe(&base, &dir)?;
        assert_eq!(fs::read(&file)?, b"original");
        fs::remove_file(file)?;
        fs::remove_file(sibling)?;
        fs::remove_dir(dir)
    }
}
