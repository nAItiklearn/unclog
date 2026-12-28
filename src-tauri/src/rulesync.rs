use crate::types::SyncPreview;
use std::{
    fs,
    path::{Path, PathBuf},
};

const BEGIN: &str = "<!-- UNCLOG:BEGIN MANAGED RULES -->";
const END: &str = "<!-- UNCLOG:END MANAGED RULES -->";
const IGNORE_BEGIN: &str = "# UNCLOG:BEGIN MANAGED IGNORE";
const IGNORE_END: &str = "# UNCLOG:END MANAGED IGNORE";
const DEFAULT_IGNORE: &str = "target/\nnode_modules/\ndist/\n.next/\n*.lock\n";
const DENY_BEGIN: &str = "UNCLOG:BEGIN MANAGED DENY";
const DENY_END: &str = "UNCLOG:END MANAGED DENY";

#[derive(Clone)]
pub struct SyncOptions {
    pub master: String,
    pub ignore_master: Option<String>,
    pub git_exclude: bool,
    pub sync_skills: bool,
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self {
            master: "AGENTS.md".to_string(),
            ignore_master: None,
            git_exclude: false,
            sync_skills: true,
        }
    }
}

fn preview_text(existing: &str, next: &str) -> String {
    if existing.is_empty() {
        format!("create\n{next}")
    } else if existing == next {
        "unchanged".to_string()
    } else {
        format!("update\n--- current ---\n{existing}\n--- next ---\n{next}")
    }
}

fn managed_rules(body: &str) -> String {
    format!("{BEGIN}\n{body}\n{END}\n")
}

fn ignore_body(project: &Path, options: &SyncOptions) -> String {
    if let Some(master) = &options.ignore_master {
        let path = project.join(master);
        if let Ok(text) = fs::read_to_string(path) {
            return text;
        }
    }
    DEFAULT_IGNORE.to_string()
}

fn managed_ignore(body: &str) -> String {
    format!("{IGNORE_BEGIN}\n{body}{IGNORE_END}\n")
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

fn targets() -> Vec<&'static str> {
    vec![
        "CLAUDE.md",
        "GEMINI.md",
        ".windsurfrules",
        r".cursor\rules\unclog-managed.mdc",
        r".github\copilot-instructions.md",
        ".cursorignore",
        ".geminiignore",
        ".aiignore",
        ".aiderignore",
    ]
}

fn read_existing(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))
}

fn claude_deny_settings(existing: &str, ignore: &str) -> Result<String, String> {
    let mut value = if existing.trim().is_empty() {
        serde_json::json!({})
    } else {
        crate::parseconf::parse_jsonish(existing)?
    };
    let deny: Vec<String> = ignore
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| format!("Read({line})"))
        .collect();
    let permissions = value
        .as_object_mut()
        .ok_or("Claude settings must be a JSON object.")?
        .entry("permissions")
        .or_insert_with(|| serde_json::json!({}));
    let object = permissions
        .as_object_mut()
        .ok_or("Claude permissions must be a JSON object.")?;
    object.insert(
        "deny".to_string(),
        serde_json::Value::Array(deny.into_iter().map(serde_json::Value::String).collect()),
    );
    object.insert(
        "unclogManaged".to_string(),
        serde_json::json!({ "begin": DENY_BEGIN, "end": DENY_END }),
    );
    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}

fn next_contents(
    project: &Path,
    target: &str,
    master: &str,
    options: &SyncOptions,
) -> Result<String, String> {
    let path = project.join(target);
    let existing = read_existing(&path)?;
    if target.ends_with("ignore") || target.ends_with("exclude") {
        merge_block(
            &existing,
            IGNORE_BEGIN,
            IGNORE_END,
            &managed_ignore(&ignore_body(project, options)),
        )
    } else if target.ends_with(".mdc") {
        mdc_with_frontmatter(&existing, &managed_rules(master))
    } else if target.ends_with("settings.json") {
        claude_deny_settings(&existing, &ignore_body(project, options))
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
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ");
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("file");
    let dest_dir = crate::datadir::backups_dir()?.join(stamp.to_string());
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    fs::copy(path, dest_dir.join(name)).map_err(|e| e.to_string())?;
    Ok(())
}

fn skill_roots(project: &Path) -> Vec<PathBuf> {
    [
        project.join(".cursor").join("skills"),
        project.join(".claude").join("skills"),
        project.join(".codex").join("skills"),
        project.join(".agents").join("skills"),
        project.join(".gemini").join("skills"),
    ]
    .into_iter()
    .collect()
}

fn preview_skills(project: &Path) -> Result<Vec<SyncPreview>, String> {
    let mut out = Vec::new();
    let sources = skill_roots(project);
    let Some(master) = sources.iter().find(|path| path.exists()).cloned() else {
        out.push(SyncPreview {
            target: project
                .join(".cursor")
                .join("skills")
                .to_string_lossy()
                .into_owned(),
            action: "missing".to_string(),
            preview: "No project skill folder is present to sync.".to_string(),
        });
        return Ok(out);
    };
    for dest in sources {
        if dest == master {
            continue;
        }
        out.push(SyncPreview {
            target: dest.to_string_lossy().into_owned(),
            action: if dest.exists() { "update" } else { "create" }.to_string(),
            preview: format!(
                "Would copy skill folders from {} to {} after confirmation.",
                master.display(),
                dest.display()
            ),
        });
    }
    Ok(out)
}

fn copy_skills(project: &Path) -> Result<Vec<String>, String> {
    let sources = skill_roots(project);
    let Some(master) = sources.iter().find(|path| path.exists()).cloned() else {
        return Ok(Vec::new());
    };
    let mut written = Vec::new();
    for dest in sources {
        if dest == master {
            continue;
        }
        fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(&master).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let from = entry.path();
            if !from.is_dir() {
                continue;
            }
            let to = dest.join(entry.file_name());
            copy_dir(&from, &to)?;
            written.push(to.to_string_lossy().into_owned());
        }
    }
    Ok(written)
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in walkdir::WalkDir::new(from).follow_links(false) {
        let entry = entry.map_err(|e| e.to_string())?;
        let rel = entry.path().strip_prefix(from).map_err(|e| e.to_string())?;
        let dest = to.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(entry.path(), dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn preview_with(project: &Path, options: &SyncOptions) -> Result<Vec<SyncPreview>, String> {
    let project =
        crate::safety::paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))?;
    let master_path = project.join(&options.master);
    if !master_path.exists() {
        return Err(format!("Master {} is missing.", options.master));
    }
    let body = fs::read_to_string(&master_path).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut all_targets = targets();
    if options.git_exclude {
        all_targets.push(r".git\info\exclude");
    }
    all_targets.push(r".claude\settings.json");
    for target in all_targets {
        let path = project.join(target);
        let existing = read_existing(&path)?;
        let next = next_contents(&project, target, &body, options)?;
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
    if options.sync_skills {
        out.extend(preview_skills(&project)?);
    }
    Ok(out)
}

pub fn preview(project: &Path) -> Result<Vec<SyncPreview>, String> {
    preview_with(project, &SyncOptions::default())
}

pub fn apply_with(project: &Path, options: &SyncOptions) -> Result<Vec<String>, String> {
    let project =
        crate::safety::paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))?;
    let preview = preview_with(&project, options)?;
    let master = fs::read_to_string(project.join(&options.master)).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    for item in preview {
        if item.action == "keep" || item.action == "missing" || item.action == "unchanged" {
            continue;
        }
        if item.preview.starts_with("Would copy skill folders") {
            continue;
        }
        let path = Path::new(&item.target);
        let relative = path
            .strip_prefix(&project)
            .ok()
            .and_then(|value| value.to_str())
            .ok_or("Rules sync target escaped the project.")?;
        backup_existing(path)?;
        atomic_write(path, &next_contents(&project, relative, &master, options)?)?;
        written.push(path.to_string_lossy().into_owned());
    }
    if options.sync_skills {
        written.extend(copy_skills(&project)?);
    }
    Ok(written)
}

pub fn apply_to(project: &Path) -> Result<Vec<String>, String> {
    apply_with(project, &SyncOptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_and_apply_on_temp_project() {
        let project = crate::datadir::test_tmp("rulesync");
        let _ = fs::remove_dir_all(&project);
        fs::create_dir_all(project.join(".cursor").join("rules")).expect("dir");
        fs::create_dir_all(project.join(".cursor").join("skills").join("demo")).expect("skills");
        fs::write(
            project
                .join(".cursor")
                .join("skills")
                .join("demo")
                .join("SKILL.md"),
            "demo skill",
        )
        .expect("skill");
        crate::datadir::set_test_data_dir(Some(project.join("data")));
        fs::write(project.join("AGENTS.md"), "Keep tests green.").expect("master");
        fs::write(project.join(".cursorignore"), "target/\n").expect("ignore master");
        fs::write(
            project
                .join(".cursor")
                .join("rules")
                .join("unclog-managed.mdc"),
            "---\nglobs: \"**/*\"\nalwaysApply: true\n---\ncustom note\n",
        )
        .expect("mdc");
        let options = SyncOptions {
            master: "AGENTS.md".into(),
            ignore_master: Some(".cursorignore".into()),
            git_exclude: false,
            sync_skills: true,
        };
        let preview = preview_with(&project, &options).expect("preview");
        assert!(preview.len() >= 8);
        apply_with(&project, &options).expect("apply");
        let claude = fs::read_to_string(project.join("CLAUDE.md")).expect("claude");
        assert!(claude.contains("Keep tests green."));
        assert!(claude.contains(BEGIN));
        let copilot = fs::read_to_string(project.join(".github").join("copilot-instructions.md"))
            .expect("copilot");
        assert!(copilot.contains("Keep tests green."));
        let deny = fs::read_to_string(project.join(".claude").join("settings.json")).expect("deny");
        assert!(deny.contains("Read("));
        assert!(!project.join(".claudeignore").exists());
        assert!(project
            .join(".claude")
            .join("skills")
            .join("demo")
            .join("SKILL.md")
            .exists());
        crate::datadir::set_test_data_dir(None);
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
