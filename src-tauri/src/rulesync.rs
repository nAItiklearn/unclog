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

fn merge_block(existing: &str, begin: &str, end: &str, managed: &str) -> String {
    if existing.contains(begin) && existing.contains(end) {
        let start = existing.find(begin).unwrap_or(0);
        let stop = existing.find(end).unwrap_or(existing.len()) + end.len();
        format!(
            "{}{}{}",
            &existing[..start],
            managed.trim_end(),
            &existing[stop..]
        )
    } else if existing.is_empty() {
        managed.to_string()
    } else {
        format!("{existing}\n{managed}")
    }
}

fn mdc_with_frontmatter(existing: &str, managed: &str) -> String {
    if let Some(stripped) = existing.strip_prefix("---") {
        if let Some(end) = stripped.find("\n---") {
            let split = end + 7;
            let front = &existing[..split];
            let rest = existing[split..].trim_start();
            let body = merge_block(rest, BEGIN, END, managed);
            return format!("{front}\n{body}");
        }
    }
    if existing.is_empty() {
        format!("---\nalwaysApply: true\n---\n{managed}")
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

fn next_contents(project: &Path, target: &str, master: &str) -> String {
    let path = project.join(target);
    let existing = fs::read_to_string(&path).unwrap_or_default();
    if target.ends_with("ignore") {
        merge_block(&existing, IGNORE_BEGIN, IGNORE_END, &managed_ignore())
    } else if target.ends_with(".mdc") {
        mdc_with_frontmatter(&existing, &managed_rules(master))
    } else {
        merge_block(&existing, BEGIN, END, &managed_rules(master))
    }
}

pub fn preview(project: &Path) -> Result<Vec<SyncPreview>, String> {
    let master = project.join("AGENTS.md");
    if !master.exists() {
        return Err("Master AGENTS.md is missing.".to_string());
    }
    let body = fs::read_to_string(&master).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for target in targets() {
        let path = project.join(target);
        let existing = fs::read_to_string(&path).unwrap_or_default();
        let next = next_contents(project, target, &body);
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
    let master = fs::read_to_string(project.join("AGENTS.md")).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    for target in targets() {
        let path = project.join(target);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if path.exists() {
            let backup = path.with_extension(format!(
                "{}.unclog.bak",
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("bak")
            ));
            fs::copy(&path, backup).map_err(|e| e.to_string())?;
        }
        fs::write(&path, next_contents(project, target, &master)).map_err(|e| e.to_string())?;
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
        let project = PathBuf::from(r"D:\unclog\.test-tmp\rulesync");
        let _ = fs::remove_dir_all(&project);
        fs::create_dir_all(project.join(".cursor").join("rules")).expect("dir");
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
    }
}
