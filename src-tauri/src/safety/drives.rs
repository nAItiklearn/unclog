use crate::types::{BitLockerStatus, DriveInfo};
use std::{io, path::PathBuf, process::Command, ptr::null_mut};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW,
};

pub fn enough_space(free: u64, bytes: u64) -> bool {
    u128::from(free) * 5 >= u128::from(bytes) * 6
}

/// Available bytes, total bytes, and whether this fixed volume uses NTFS.
pub fn volume(letter: char) -> io::Result<(u64, u64, bool)> {
    if !letter.is_ascii_uppercase() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let root = [letter as u16, 58, 92, 0];
    let (mut free, mut total) = (0, 0);
    let mut format = [0u16; 32];
    // SAFETY: terminated root, valid output buffers and null optional outputs.
    unsafe {
        if GetDriveTypeW(root.as_ptr()) != 3 {
            return Err(io::ErrorKind::Unsupported.into());
        }
        if GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, null_mut()) == 0 {
            return Err(io::Error::last_os_error());
        }
        if GetVolumeInformationW(
            root.as_ptr(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            format.as_mut_ptr(),
            format.len() as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok((free, total, format.starts_with(&[78, 84, 70, 83, 0])))
}

fn manage_bde_status() -> String {
    let mut command = Command::new(r"C:\Windows\System32\manage-bde.exe");
    crate::procutil::hide_window(&mut command);
    let Ok(output) = command.arg("-status").output() else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut current = None;
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(letter) = trimmed
            .strip_prefix("Volume ")
            .and_then(|rest| rest.chars().next())
            .filter(|ch| ch.is_ascii_alphabetic())
        {
            current = Some(letter.to_ascii_uppercase());
        }
        if trimmed.to_ascii_lowercase().contains("protection on") {
            if let Some(letter) = current {
                lines.push(format!("{letter}: 1"));
            }
        } else if trimmed.to_ascii_lowercase().contains("protection off") {
            if let Some(letter) = current {
                lines.push(format!("{letter}: 0"));
            }
        }
    }
    lines.join("\n")
}

fn protection(data: &str, letter: char) -> Option<bool> {
    let key = format!("{letter}:");
    data.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        if fields.next()? != key {
            return None;
        }
        match fields.next()? {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        }
    })
}

pub fn system_drive_letter() -> char {
    std::env::var("SystemDrive")
        .ok()
        .and_then(|value| value.chars().next())
        .map(|ch| ch.to_ascii_uppercase())
        .filter(|ch| ch.is_ascii_uppercase())
        .unwrap_or('C')
}

pub fn windows_dir() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

pub fn drive_info() -> io::Result<Vec<DriveInfo>> {
    let system = system_drive_letter();
    let mut cim = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
    crate::procutil::hide_window(&mut cim);
    let mut status = cim
        .args(["-NoProfile","-NonInteractive","-Command",r"Get-CimInstance -Namespace root\CIMV2\Security\MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -ErrorAction Stop | ForEach-Object { '{0} {1}' -f $_.DriveLetter,$_.ProtectionStatus }"])
        .output().ok().filter(|out|out.status.success()).map(|out|String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default();
    if status.trim().is_empty() {
        status = manage_bde_status();
    }
    let mut drives = Vec::new();
    for letter in 'A'..='Z' {
        match volume(letter) {
            Ok((free, total, ntfs)) => drives.push(DriveInfo {
                drive_letter: format!("{letter}:"),
                label: format!("Local Disk ({letter}:)"),
                free_bytes: free,
                total_bytes: total,
                is_fixed: true,
                is_ntfs: ntfs,
                is_system_drive: letter == system,
                bitlocker_status: match protection(&status, letter) {
                    Some(true) => BitLockerStatus::Encrypted,
                    Some(false) => BitLockerStatus::Unencrypted,
                    None => BitLockerStatus::Unknown,
                },
            }),
            Err(e) if e.kind() == io::ErrorKind::Unsupported => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(drives)
}

pub type FixedDrive = (char, u64, u64, bool, Option<bool>);
pub fn fixed_drives() -> io::Result<Vec<FixedDrive>> {
    drive_info()?
        .into_iter()
        .map(|d| {
            Ok((
                d.drive_letter
                    .chars()
                    .next()
                    .ok_or(io::ErrorKind::InvalidData)?,
                d.free_bytes,
                d.total_bytes,
                d.is_ntfs,
                match d.bitlocker_status {
                    BitLockerStatus::Encrypted => Some(true),
                    BitLockerStatus::Unencrypted => Some(false),
                    BitLockerStatus::Unknown => None,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encryption_is_tristate() {
        let data = "C: 1\r\nD: 0\r\nE: 2";
        assert_eq!(protection(data, 'C'), Some(true));
        assert_eq!(protection(data, 'D'), Some(false));
        assert_eq!(protection(data, 'E'), None);
        assert_eq!(protection("", 'C'), None);
        assert_eq!(protection("XC: 1", 'C'), None);
    }
    #[test]
    fn space_margin_rounds_up_without_wrap() {
        assert!(enough_space(6, 5));
        assert!(!enough_space(5, 5));
        assert!(!enough_space(1, 1));
        assert!(!enough_space(u64::MAX, u64::MAX));
    }
    #[test]
    fn reject_invalid_drive() {
        assert!(volume('/').is_err());
        assert!(volume(':').is_err());
    }
}
