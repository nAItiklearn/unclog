use std::{io, path::PathBuf};
pub fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !name.ends_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}
pub fn destination(name: &str, letter: char) -> io::Result<PathBuf> {
    if !valid_name(name) || !letter.is_ascii_uppercase() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let base = crate::datadir::data_dir().map_err(io::Error::other)?;
    let dest = base.join("WSL").join(name);
    let dest_letter = dest
        .to_string_lossy()
        .chars()
        .next()
        .map(|ch| ch.to_ascii_uppercase());
    if dest_letter != Some(letter) {
        return Err(io::Error::other(
            "configured Unclog data folder is not on the selected destination drive",
        ));
    }
    Ok(dest)
}
pub fn diskpart_input(path: &str) -> io::Result<String> {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    if !path.is_ascii()
        || path.contains('"')
        || path.chars().any(char::is_control)
        || !path.ends_with(r"\ext4.vhdx")
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(format!(
        "select vdisk file=\"{path}\"\r\ncompact vdisk\r\nexit\r\n"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_distro_and_diskpart_input() {
        assert!(valid_name("Ubuntu-24.04"));
        for bad in ["", "--shutdown", "..", r"a\b", "a\nb", "a\"b"] {
            assert!(!valid_name(bad))
        }
        assert!(diskpart_input("a\"\nclean").is_err());
        assert!(diskpart_input(r"\\?\D:\WSL Test\ext4.vhdx")
            .unwrap()
            .contains(r#""D:\WSL Test\ext4.vhdx""#));
    }
    #[test]
    fn planning_never_accepts_an_option_as_a_name() {
        assert!(destination("--help", 'D').is_err());
        assert!(destination("Debian", '/').is_err());
        let data = crate::datadir::data_dir().expect("data dir");
        let letter = data
            .to_string_lossy()
            .chars()
            .next()
            .unwrap_or('D')
            .to_ascii_uppercase();
        let dest = destination("Debian", letter).expect("destination");
        assert!(dest.ends_with(std::path::Path::new("WSL").join("Debian")));
        assert!(dest.starts_with(&data));
    }
}
