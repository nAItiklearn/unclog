use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub fn blocked(attributes: u32) -> bool {
    attributes & (0x400 | 0x1000 | 0x00400000 | 0x40000) != 0
}

pub fn extended(path: &Path) -> io::Result<PathBuf> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected absolute local drive path",
        )
    };
    let s = path.to_str().ok_or_else(invalid)?.replace('/', "\\");
    let local = s.strip_prefix(r"\\?\").unwrap_or(&s);
    if !local
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        || local.get(1..3) != Some(":\\")
        || local[3..].split('\\').any(|part| {
            part.ends_with(['.', ' ']) || part.contains([':', '\0', '*', '?', '"', '<', '>', '|'])
        })
    {
        return Err(invalid());
    }
    Ok(PathBuf::from(format!(r"\\?\{local}")))
}

pub fn checked(path: &Path) -> io::Result<PathBuf> {
    let path = extended(path)?;
    // Check parents before asking Windows to resolve any child.
    let parents: Vec<_> = path.ancestors().collect();
    for p in parents.into_iter().rev() {
        if blocked(fs::symlink_metadata(p)?.file_attributes()) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "cloud or reparse entry",
            ));
        }
    }
    fs::canonicalize(path)
}

pub fn within(root: &Path, path: &Path) -> io::Result<PathBuf> {
    let root = checked(root)?;
    let target = checked(path)?;
    if root.parent().is_none() || target == root || !target.starts_with(root) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "outside approved folder",
        ));
    }
    Ok(target)
}

/// Canonicalize when the path or its parent exists, then compare case-insensitively.
pub fn comparable_key(path: &Path) -> io::Result<String> {
    let extended = extended(path)?;
    let resolved = if extended.exists() {
        fs::canonicalize(&extended)?
    } else if let (Some(parent), Some(name)) = (extended.parent(), extended.file_name()) {
        if parent.exists() {
            fs::canonicalize(parent)?.join(name)
        } else {
            extended
        }
    } else {
        extended
    };
    Ok(resolved
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase())
}

pub fn same_path(left: &Path, right: &Path) -> bool {
    match (comparable_key(left), comparable_key(right)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_cloud_and_reparse_flags() {
        for flag in [0x400, 0x1000, 0x400000] {
            assert!(blocked(flag | 0x10));
        }
        assert!(!blocked(0x20));
    }

    #[test]
    fn extended_is_idempotent() {
        let path = extended(Path::new("D:/a/b")).unwrap();
        assert_eq!(path, Path::new(r"\\?\D:\a\b"));
        assert_eq!(extended(&path).unwrap(), path);
    }

    #[test]
    fn rejects_ambiguous_names() {
        for p in [
            r"D:abc",
            r"..\a",
            r"D:\a\..\b",
            r"\\server\share",
            r"\\.\PhysicalDrive0",
            r"D:\a:b",
            r"D:\a.",
        ] {
            assert!(extended(Path::new(p)).is_err(), "{p}");
        }
    }

    #[test]
    fn requires_strict_descendant() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(within(root, root).is_err());
        assert!(within(root, &root.join("src/safety/paths.rs")).is_ok());
        assert!(within(&root.join("src/safety"), root).is_err());
    }
}
