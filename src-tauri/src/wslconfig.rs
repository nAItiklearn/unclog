use std::{fs, path::PathBuf};

fn config_path() -> Result<PathBuf, String> {
    crate::registry::env_path("USERPROFILE", ".wslconfig")
        .ok_or("USERPROFILE is not set.".to_string())
}

pub fn read() -> Result<String, String> {
    let path = config_path()?;
    if !path.exists() {
        return Ok("No .wslconfig file is present on this laptop.".to_string());
    }
    fs::read_to_string(&path).map_err(|e| format!("Could not read .wslconfig: {e}"))
}

fn set_key(existing: &str, section: &str, key: &str, value: &str) -> String {
    let header = format!("[{section}]");
    let mut lines: Vec<String> = if existing.trim().is_empty() {
        vec![header.clone()]
    } else {
        existing.lines().map(ToOwned::to_owned).collect()
    };
    let mut in_section = false;
    let mut found_section = false;
    let mut replaced = false;
    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed.eq_ignore_ascii_case(&header);
            if in_section {
                found_section = true;
            }
            continue;
        }
        if in_section {
            if let Some((name, _)) = trimmed.split_once('=') {
                if name.trim().eq_ignore_ascii_case(key) {
                    *line = format!("{key}={value}");
                    replaced = true;
                }
            }
        }
    }
    if !found_section {
        lines.push(header);
    }
    if !replaced {
        lines.push(format!("{key}={value}"));
    }
    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn preview(memory: &str, processors: &str) -> Result<String, String> {
    let current = read()?;
    let base = if current.starts_with("No .wslconfig") {
        String::new()
    } else {
        current
    };
    let next = set_key(
        &set_key(&base, "wsl2", "memory", memory),
        "wsl2",
        "processors",
        processors,
    );
    Ok(format!(
        "Would write .wslconfig after confirmation. Unknown keys stay in place.\n--- next ---\n{next}"
    ))
}

pub fn apply(memory: &str, processors: &str) -> Result<String, String> {
    let path = config_path()?;
    let current = if path.exists() {
        fs::read_to_string(&path).map_err(|e| e.to_string())?
    } else {
        String::new()
    };
    if path.exists() {
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
        let backup_dir = crate::datadir::backups_dir()?.join(stamp.to_string());
        fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
        fs::copy(&path, backup_dir.join(".wslconfig")).map_err(|e| e.to_string())?;
    }
    let next = set_key(
        &set_key(&current, "wsl2", "memory", memory),
        "wsl2",
        "processors",
        processors,
    );
    let tmp = path.with_extension("wslconfig.unclog.tmp");
    fs::write(&tmp, next).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok("Updated .wslconfig. Unknown keys were preserved.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_unknown_keys() {
        let existing = "[wsl2]\nmemory=4GB\nswap=2GB\n[experimental]\nfoo=bar\n";
        let next = set_key(existing, "wsl2", "memory", "8GB");
        assert!(next.contains("memory=8GB"));
        assert!(next.contains("swap=2GB"));
        assert!(next.contains("foo=bar"));
    }
}
