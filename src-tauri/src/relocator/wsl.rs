use super::plan::{destination, diskpart_input, valid_name};
use crate::safety::{drives, paths};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const WSL: &str = r"C:\Windows\System32\wsl.exe";

pub fn detect() -> io::Result<Vec<(String, PathBuf, u64)>> {
    let lxss = match RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lxss")
    {
        Ok(key) => key,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut disks = Vec::new();
    for id in lxss.enum_keys() {
        let key = lxss.open_subkey(id?)?;
        if key.get_value::<u32, _>("Version").ok() != Some(2) {
            continue;
        }
        let name: String = key.get_value("DistributionName")?;
        let base = PathBuf::from(key.get_value::<String, _>("BasePath")?);
        let Ok(path) = paths::within(&base, &base.join("ext4.vhdx")) else {
            continue;
        };
        if valid_name(&name) && path.is_file() {
            let size = fs::metadata(&path)?.len();
            disks.push((name, path, size));
        }
    }
    Ok(disks)
}

fn registered(name: &str) -> io::Result<(PathBuf, u64)> {
    let mut entries = detect()?.into_iter().filter(|(n, _, _)| n == name);
    let (_, path, size) = entries.next().ok_or(io::ErrorKind::NotFound)?;
    if entries.next().is_some() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((path, size))
}

fn run(command: &mut Command) -> io::Result<()> {
    crate::procutil::hide_window(command);
    let output = command.output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "command failed: {}",
            output.status
        )));
    }
    Ok(())
}

fn admin_hint() -> &'static str {
    "WSL compaction usually needs Administrator rights for Optimize-VHD or diskpart. Re-run Unclog as Administrator if Windows denies access."
}

/// None selects in-place compaction. Preview does not shut down WSL or create folders.
pub fn preview(name: &str, drive: Option<char>) -> io::Result<(PathBuf, u64, Option<PathBuf>)> {
    let (disk, size) = registered(name)?;
    let Some(letter) = drive else {
        return Ok((disk, size, None));
    };
    let target = destination(name, letter)?;
    let (free, _, ntfs) = drives::volume(letter)?;
    if !ntfs || disk.starts_with(format!(r"\\?\{letter}:\")) || !drives::enough_space(free, size) {
        return Err(io::Error::other(
            "requires a different fixed NTFS drive with sufficient space",
        ));
    }
    validate_parent(&target, false)?;
    Ok((disk, size, Some(target)))
}

fn validate_parent(target: &Path, create: bool) -> io::Result<()> {
    let mut current = PathBuf::new();
    for component in target
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .components()
    {
        current.push(component);
        if !current.is_absolute() {
            continue;
        }
        if !current.try_exists()? {
            if !create {
                return Ok(());
            }
            fs::create_dir(&current)?;
        }
        paths::checked(&current)?;
        if current
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("UnclogData"))
        {
            crate::safety::acl::ensure_private_dir(&current)?;
        }
    }
    if target.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(())
}

pub fn move_distro(name: &str, drive: char, allow_unprotected: bool) -> io::Result<()> {
    let (_, _, target) = preview(name, Some(drive))?;
    let target = target.ok_or(io::ErrorKind::InvalidInput)?;
    if !allow_unprotected
        && !drives::drive_info()?.iter().any(|d| {
            d.drive_letter == format!("{drive}:")
                && d.bitlocker_status == crate::types::BitLockerStatus::Encrypted
        })
    {
        return Err(io::Error::other("destination encryption unconfirmed"));
    }
    validate_parent(&target, true)?;
    run(Command::new(WSL)
        .args(["--manage", name, "--move"])
        .arg(&target))?;
    paths::within(&target, &registered(name)?.0)?;
    Ok(())
}

pub fn compact(name: &str) -> io::Result<()> {
    let (disk, _) = registered(name)?;
    run(Command::new(WSL).arg("--shutdown"))?;
    if registered(name)?.0 != disk {
        return Err(io::Error::other("disk changed"));
    }
    let mut ps = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
    crate::procutil::hide_window(&mut ps);
    ps.env("UNCLOG_DISK",&disk).args(["-NoProfile","-NonInteractive","-Command",
        "if (!(Get-Command Optimize-VHD -ErrorAction SilentlyContinue)) { exit 42 }; Optimize-VHD -Path $env:UNCLOG_DISK -Mode Full -ErrorAction Stop"]);
    let status = ps.output()?.status;
    if status.success() {
        return Ok(());
    }
    if status.code() != Some(42) {
        return Err(io::Error::other(format!(
            "Optimize-VHD failed. {}",
            admin_hint()
        )));
    }
    let script = diskpart_input(disk.to_str().ok_or(io::ErrorKind::InvalidInput)?)?;
    let mut child = Command::new(r"C:\Windows\System32\diskpart.exe");
    crate::procutil::hide_window(&mut child);
    let mut child = child.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    child
        .stdin
        .take()
        .ok_or(io::ErrorKind::BrokenPipe)?
        .write_all(script.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success()
        || !String::from_utf8_lossy(&output.stdout)
            .to_ascii_lowercase()
            .contains("successfully compacted")
    {
        return Err(io::Error::other(format!(
            "DiskPart compaction could not be confirmed. {}",
            admin_hint()
        )));
    }
    Ok(())
}

pub fn distros() -> io::Result<Vec<crate::types::WslDistroInfo>> {
    detect()?
        .into_iter()
        .map(|(name, path, current_size_bytes)| {
            let local = path
                .to_str()
                .ok_or(io::ErrorKind::InvalidData)?
                .trim_start_matches(r"\\?\");
            Ok(crate::types::WslDistroInfo {
                name,
                vhdx_path: local.to_owned(),
                current_size_bytes,
                reclaimable_estimate_bytes: 0,
                drive_letter: local[..2].to_owned(),
                version: 2,
                compact_note: admin_hint().to_string(),
            })
        })
        .collect()
}
