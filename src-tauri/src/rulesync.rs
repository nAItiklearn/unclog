use crate::types::SyncPreview;
use std::{fs, path::Path};

const BEGIN: &str = "<!-- UNCLOG:BEGIN MANAGED RULES -->";
const END: &str = "<!-- UNCLOG:END MANAGED RULES -->";
const IGNORE_BEGIN: &str = "# UNCLOG:BEGIN MANAGED IGNORE";
const IGNORE_END: &str = "# UNCLOG:END MANAGED IGNORE";
const DEFAULT_IGNORE: &str = "target/\nnode_modules/\ndist/\n.next/\n*.lock\n";

fn preview_text(existing: &str, next: &str) -> String {
    if existing.is_empty() {
        format!("create\n{}", next.chars().take(400).collect::<String>())
    } else if existing == next {
        "unchanged".to_string()
    } else {
        format!(
            "update\n--- current ---\n{}\n--- next ---\n{}",
            existing.chars().take(200).collect::<String>(),
            next.chars().take(200).collect::<String>()
        )
    }
}

fn managed_rules(body: &str) -> String {
    format!("{BEGIN}\n{body}\n{END}\n")
}

fn managed_ignore() -> String {
    format!("{IGNORE_BEGIN}\n{DEFAULT_IGNORE}{IGNORE_END}\n")
}

fn merge_block(existing: &str, begin: &str, end: &str, managed: &str) -> Result<String, String> {
    let starts = existing.match_indices(begin).count();
    let ends = existing.match_indices(end).count();
    if starts == 0 && ends == 0 {
        return Ok(if existing.is_empty() {
            managed.to_string()
        } else {
            format!("{existing}\n{managed}")
        });
    }
    if starts != 1 || ends != 1 {
        return Err("Managed markers are malformed or duplicated.".to_string());
    }
    let start = existing
        .find(begin)
        .ok_or("Managed begin marker is missing.")?;
    let stop = existing.find(end).ok_or("Managed end marker is missing.")? + end.len();
    if stop < start {
        return Err("Managed markers are out of order.".to_string());
    }
    Ok(format!(
        "{}{}{}",
        &existing[..start],
        managed.trim_end(),
        &existing[stop..]
    ))
}

fn mdc_with_frontmatter(existing: &str, managed: &str) -> Result<String, String> {
    if let Some(stripped) = existing.strip_prefix("---") {
        if let Some(end) = stripped.find("\n---") {
            let split = end + 7;
            let front = &existing[..split];
            let rest = existing[split..].trim_start();
            let body = merge_block(rest, BEGIN, END, managed)?;
            return Ok(format!("{front}\n{body}"));
        }
    }
    if existing.is_empty() {
        Ok(format!("---\nalwaysApply: true\n---\n{managed}"))
    } else {
        merge_block(existing, BEGIN, END, managed)
    }
}

fn targets() -> [&'static str; 8] {
    [
        "CLAUDE.md",
        "GEMINI.md",
        ".windsurfrules",
        r".cursor\rules\unclog-managed.mdc",
        ".cursorignore",
        ".claudeignore",
        ".geminiignore",
        r".aiignore",
    ]
}

fn read_existing(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))
}

fn next_contents(project: &Path, target: &str, master: &str) -> Result<String, String> {
    let path = project.join(target);
    let existing = read_existing(&path)?;
    if target.ends_with("ignore") {
        merge_block(&existing, IGNORE_BEGIN, IGNORE_END, &managed_ignore())
    } else if target.ends_with(".mdc") {
        mdc_with_frontmatter(&existing, &managed_rules(master))
    } else {
        merge_block(&existing, BEGIN, END, &managed_rules(master))
    }
}

fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(format!(
        "{}.unclog.tmp",
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("txt")
    ));
    fs::write(&tmp, contents).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn backup_existing(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("file");
    let dest_dir = crate::datadir::backups_dir()?.join(stamp.to_string());
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    fs::copy(path, dest_dir.join(name)).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn preview(project: &Path) -> Result<Vec<SyncPreview>, String> {
    let project =
        crate::safety::paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))?;
    let master = project.join("AGENTS.md");
    if !master.exists() {
        return Err("Master AGENTS.md is missing.".to_string());
    }
    let body = fs::read_to_string(&master).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for target in targets() {
        let path = project.join(target);
        let existing = read_existing(&path)?;
        let next = next_contents(&project, target, &body)?;
        let action = if !path.exists() {
            "create"
        } else if existing == next {
            "unchanged"
        } else {
            "update"
        };
        out.push(SyncPreview {
            target: path.to_string_lossy().into_owned(),
            action: action.to_string(),
            preview: preview_text(&existing, &next),
        });
    }
    let skills = project.join(".cursor").join("skills");
    if skills.exists() {
        out.push(SyncPreview {
            target: skills.to_string_lossy().into_owned(),
            action: "keep".to_string(),
            preview: "Local Cursor skills stay in place. Unclog does not rewrite skill folders."
                .to_string(),
        });
    } else {
        out.push(SyncPreview {
            target: skills.to_string_lossy().into_owned(),
            action: "missing".to_string(),
            preview: "No project .cursor/skills folder is present.".to_string(),
        });
    }
    Ok(out)
}

pub fn apply_to(project: &Path) -> Result<Vec<String>, String> {
    let project =
        crate::safety::paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))?;
    let preview = preview(&project)?;
    let master = fs::read_to_string(project.join("AGENTS.md")).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    for item in preview {
        if item.action == "keep" || item.action == "missing" || item.action == "unchanged" {
            continue;
        }
        let path = Path::new(&item.target);
        let relative = path
            .strip_prefix(&project)
            .ok()
            .and_then(|value| value.to_str())
            .ok_or("Rules sync target escaped the project.")?;
        if !targets().contains(&relative)
            && !targets()
                .iter()
                .any(|target| target.replace('/', "\\") == relative.replace('/', "\\"))
        {
            continue;
        }
        backup_existing(path)?;
        atomic_write(path, &next_contents(&project, relative, &master)?)?;
        written.push(path.to_string_lossy().into_owned());
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn preview_and_apply_on_temp_project() {
        let project = crate::datadir::test_tmp("rulesync");
        let _ = fs::remove_dir_all(&project);
        fs::create_dir_all(project.join(".cursor").join("rules")).expect("dir");
        crate::datadir::set_test_data_dir(Some(project.join("data")));
        fs::write(project.join("AGENTS.md"), "Keep tests green.").expect("master");
        fs::write(
            project
                .join(".cursor")
                .join("rules")
                .join("unclog-managed.mdc"),
            "---\nglobs: \"**/*\"\nalwaysApply: true\n---\ncustom note\n",
        )
        .expect("mdc");
        let preview = preview(&project).expect("preview");
        assert!(preview.len() >= 8);
        apply_to(&project).expect("apply");
        let claude = fs::read_to_string(project.join("CLAUDE.md")).expect("claude");
        assert!(claude.contains("Keep tests green."));
        assert!(claude.contains(BEGIN));
        let mdc = fs::read_to_string(
            project
                .join(".cursor")
                .join("rules")
                .join("unclog-managed.mdc"),
        )
        .expect("mdc read");
        assert!(mdc.contains("globs:"));
        assert!(mdc.contains("Keep tests green."));
        let ignore = fs::read_to_string(project.join(".cursorignore")).expect("ignore");
        assert!(ignore.contains("target/"));
        crate::datadir::set_test_data_dir(None);
        let _ = PathBuf::from(&project);
    }

    #[test]
    fn unreadable_or_malformed_markers_fail_closed() {
        let project = crate::datadir::test_tmp("rulesync-bad");
        let _ = fs::remove_dir_all(&project);
        fs::create_dir_all(&project).expect("dir");
        fs::write(project.join("AGENTS.md"), "master").expect("master");
        fs::write(
            project.join("CLAUDE.md"),
            format!("{BEGIN}\npartial only\n"),
        )
        .expect("bad");
        assert!(preview(&project).is_err());
    }
}
