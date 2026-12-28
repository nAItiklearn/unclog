use super::paths;
use std::{
    fs, io,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
    ptr::{null_mut, NonNull},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree, HANDLE},
    Security::Authorization::{
        GetNamedSecurityInfoW, SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W,
        NO_MULTIPLE_TRUSTEE, SET_ACCESS, SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_USER,
        TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
    },
    Security::{
        AclSizeInformation, CreateWellKnownSid, EqualSid, GetAce, GetAclInformation,
        GetTokenInformation, TokenUser, WinLocalSystemSid, ACE_HEADER, ACL, ACL_SIZE_INFORMATION,
        DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, PSID, SUB_CONTAINERS_AND_OBJECTS_INHERIT, TOKEN_QUERY, TOKEN_USER,
    },
    Storage::FileSystem::FILE_ALL_ACCESS,
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const SID_MAX: usize = 68;

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn last_error() -> io::Error {
    io::Error::last_os_error()
}

struct TokenSid {
    _buf: Vec<u8>,
    sid: PSID,
}

fn current_user() -> io::Result<TokenSid> {
    let mut token: HANDLE = null_mut();
    // SAFETY: GetCurrentProcess is a pseudo-handle; token is written on success.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(last_error());
    }
    let mut needed = 0u32;
    // SAFETY: first call asks for the required buffer size.
    unsafe {
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed);
    }
    if needed == 0 {
        unsafe { CloseHandle(token) };
        return Err(io::Error::other("token user size missing"));
    }
    let mut buf = vec![0u8; needed as usize];
    // SAFETY: buf is large enough for TOKEN_USER and its SID.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    };
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return Err(last_error());
    }
    let user = buf.as_ptr().cast::<TOKEN_USER>();
    // SAFETY: GetTokenInformation filled a TOKEN_USER at the start of buf.
    let sid = unsafe { (*user).User.Sid };
    if sid.is_null() {
        return Err(io::Error::other("token user sid missing"));
    }
    Ok(TokenSid { _buf: buf, sid })
}

fn system_sid() -> io::Result<[u8; SID_MAX]> {
    let mut sid = [0u8; SID_MAX];
    let mut size = SID_MAX as u32;
    // SAFETY: sid buffer is SECURITY_MAX_SID_SIZE bytes.
    if unsafe {
        CreateWellKnownSid(
            WinLocalSystemSid,
            null_mut(),
            sid.as_mut_ptr().cast(),
            &mut size,
        )
    } == 0
    {
        return Err(last_error());
    }
    Ok(sid)
}

fn sid_eq(left: PSID, right: PSID) -> bool {
    if left.is_null() || right.is_null() {
        return false;
    }
    // SAFETY: both pointers come from Windows SID APIs or token buffers.
    unsafe { EqualSid(left, right) != 0 }
}

pub fn owned_by_current_user(path: &Path) -> io::Result<bool> {
    let user = current_user()?;
    let name = wide(path);
    let mut owner: PSID = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: name is NUL-terminated; owner and descriptor are out-params.
    let status = unsafe {
        GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let owned = sid_eq(owner, user.sid);
    if !descriptor.is_null() {
        unsafe { LocalFree(descriptor) };
    }
    Ok(owned)
}

fn trustee(sid: PSID, kind: i32) -> TRUSTEE_W {
    TRUSTEE_W {
        pMultipleTrustee: null_mut(),
        MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
        TrusteeForm: TRUSTEE_IS_SID,
        TrusteeType: kind,
        ptstrName: sid.cast(),
    }
}

fn apply_private_dacl(path: &Path, user: PSID, system: PSID) -> io::Result<()> {
    let entries = [
        EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_ALL_ACCESS,
            grfAccessMode: SET_ACCESS,
            grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            Trustee: trustee(user, TRUSTEE_IS_USER),
        },
        EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_ALL_ACCESS,
            grfAccessMode: SET_ACCESS,
            grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            Trustee: trustee(system, TRUSTEE_IS_WELL_KNOWN_GROUP),
        },
    ];
    let mut acl: *mut ACL = null_mut();
    // SAFETY: entries contain live SIDs for the duration of the call.
    let built = unsafe { SetEntriesInAclW(2, entries.as_ptr(), null_mut(), &mut acl) };
    if built != 0 {
        return Err(io::Error::from_raw_os_error(built as i32));
    }
    let Some(acl) = NonNull::new(acl) else {
        return Err(io::Error::other("private acl missing"));
    };
    let mut name = wide(path);
    // SAFETY: name is NUL-terminated; acl was allocated by SetEntriesInAclW.
    let status = unsafe {
        SetNamedSecurityInfoW(
            name.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            acl.as_ptr(),
            null_mut(),
        )
    };
    unsafe { LocalFree(acl.as_ptr().cast()) };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}

fn dacl_is_private(path: &Path, user: PSID, system: PSID) -> io::Result<bool> {
    let name = wide(path);
    let mut dacl: *mut ACL = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: name is NUL-terminated; dacl and descriptor are out-params.
    let status = unsafe {
        GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let result = (|| {
        if dacl.is_null() {
            return Ok(false);
        }
        let mut info = ACL_SIZE_INFORMATION::default();
        // SAFETY: dacl comes from GetNamedSecurityInfoW.
        if unsafe {
            GetAclInformation(
                dacl,
                (&mut info as *mut ACL_SIZE_INFORMATION).cast(),
                std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
                AclSizeInformation,
            )
        } == 0
        {
            return Err(last_error());
        }
        if info.AceCount == 0 {
            return Ok(false);
        }
        for index in 0..info.AceCount {
            let mut ace: *mut core::ffi::c_void = null_mut();
            // SAFETY: index is within AceCount.
            if unsafe { GetAce(dacl, index, &mut ace) } == 0 {
                return Err(last_error());
            }
            let header = ace.cast::<ACE_HEADER>();
            // SAFETY: GetAce returned a live ACE pointer.
            if unsafe { (*header).AceType } != ACCESS_ALLOWED_ACE_TYPE {
                return Ok(false);
            }
            let sid = unsafe { ace.cast::<u8>().add(8).cast::<core::ffi::c_void>() };
            if !sid_eq(sid, user) && !sid_eq(sid, system) {
                return Ok(false);
            }
        }
        Ok(true)
    })();
    if !descriptor.is_null() {
        unsafe { LocalFree(descriptor) };
    }
    result
}

fn lock_one(path: &Path, user: PSID, system: PSID) -> io::Result<()> {
    apply_private_dacl(path, user, system)?;
    if !dacl_is_private(path, user, system)? {
        return Err(io::Error::other("data folder is still shared"));
    }
    Ok(())
}

/// Require a real local folder owned by this user, then restrict it to the user and SYSTEM.
pub fn ensure_private_dir(path: &Path) -> io::Result<std::path::PathBuf> {
    if !path.try_exists()? {
        fs::create_dir_all(path)?;
    }
    let meta = fs::symlink_metadata(path)?;
    if paths::blocked(meta.file_attributes()) || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "data folder is a cloud, reparse, or non-directory entry",
        ));
    }
    let checked = paths::checked(path)?;
    if !owned_by_current_user(&checked)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "data folder is not owned by the current user",
        ));
    }
    let user = current_user()?;
    let system = system_sid()?;
    let system_ptr = system.as_ptr().cast_mut().cast();
    lock_one(&checked, user.sid, system_ptr)?;
    for entry in walkdir::WalkDir::new(&checked)
        .follow_links(false)
        .follow_root_links(false)
        .min_depth(1)
    {
        let entry = entry?;
        let child = entry.path();
        let meta = fs::symlink_metadata(child)?;
        if paths::blocked(meta.file_attributes()) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "data folder contains a cloud or reparse entry",
            ));
        }
        lock_one(child, user.sid, system_ptr)?;
    }
    Ok(checked)
}

pub fn is_private_dir(path: &Path) -> io::Result<bool> {
    let user = current_user()?;
    let system = system_sid()?;
    dacl_is_private(path, user.sid, system.as_ptr().cast_mut().cast())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn private_dir_drops_shared_aces() {
        let dir = crate::datadir::test_tmp("acl-private");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nested")).expect("dir");
        fs::write(dir.join("nested").join("note.txt"), "local").expect("file");
        ensure_private_dir(&dir).expect("lock");
        assert!(is_private_dir(&dir).expect("root acl"));
        assert!(is_private_dir(&dir.join("nested").join("note.txt")).expect("file acl"));
        assert!(owned_by_current_user(&dir).expect("owner"));
    }

    #[test]
    fn rejects_junction_data_folder() {
        let root = crate::datadir::test_tmp("acl-junction");
        let _ = fs::remove_dir_all(&root);
        let target = root.join("real");
        let link = root.join("link");
        fs::create_dir_all(&target).expect("target");
        let status = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .status()
            .expect("mklink");
        assert!(status.success(), "junction create");
        assert!(ensure_private_dir(&link).is_err());
        let _ = fs::remove_dir(&link);
    }
}
