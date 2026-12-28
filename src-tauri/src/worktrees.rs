use crate::types::WorktreeInfo;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn git(project: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    crate::procutil::hide_window(&mut command);
    let output = command
        .arg("-C")
        .arg(project)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn current_branch(path: &Path) -> String {
    git(path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn ahead_behind(path: &Path, base: &str) -> (u32, u32) {
    let spec = format!("{base}...HEAD");
    let text = git(path, &["rev-list", "--left-right", "--count", &spec]).unwrap_or_default();
    let mut parts = text.split_whitespace();
    let behind = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let ahead = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    (ahead, behind)
}

fn info_for(path: String, branch: String, base: &str) -> WorktreeInfo {
    let dirty = git(Path::new(&path), &["status", "--porcelain"])
        .map(|status| status.lines().filter(|line| !line.is_empty()).count() as u32)
        .unwrap_or(0);
    let (ahead, behind) = ahead_behind(Path::new(&path), base);
    WorktreeInfo {
        path,
        branch,
        dirty_files: dirty,
        ahead,
        behind,
    }
}

fn checked_project(project: &Path) -> Result<std::path::PathBuf, String> {
    crate::safety::paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))
}

fn valid_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || name.contains(['\\', '/', ':', ' '])
        || name.contains("..")
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err("Worktree name must be a simple folder name.".to_string());
    }
    Ok(())
}

fn valid_branch(name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || name.contains("..")
        || name.starts_with('-')
        || name.contains(['\\', ' ', ':', '~', '^', '?', '*', '['])
    {
        return Err("Base branch name is invalid.".to_string());
    }
    Ok(())
}

pub fn list(project: &Path) -> Result<Vec<WorktreeInfo>, String> {
    let project = checked_project(project)?;
    let base = current_branch(&project);
    let text = git(&project, &["worktree", "list", "--porcelain"])?;
    let mut out = Vec::new();
    let mut path = String::new();
    let mut branch = String::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("worktree ") {
            path = value.to_string();
        } else if let Some(value) = line.strip_prefix("branch ") {
            branch = value.trim_start_matches("refs/heads/").to_string();
        } else if line.is_empty() && !path.is_empty() {
            out.push(info_for(path.clone(), branch.clone(), &base));
            path.clear();
            branch.clear();
        }
    }
    if !path.is_empty() {
        out.push(info_for(path, branch, &base));
    }
    Ok(out)
}

fn dest_for(name: &str) -> Result<PathBuf, String> {
    valid_name(name)?;
    Ok(crate::datadir::worktrees_dir()?.join(name))
}

fn copy_list(project: &Path, files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|file| {
            let path = Path::new(file);
            path.components().count() == 1 && project.join(file).exists()
        })
        .cloned()
        .collect()
}

pub fn preview_create(
    project: &Path,
    name: &str,
    base_branch: &str,
    copy_files: &[String],
) -> Result<String, String> {
    let project = checked_project(project)?;
    let dest = dest_for(name)?;
    valid_branch(base_branch)?;
    let copies = copy_list(&project, copy_files);
    let env_note = if copies.is_empty() {
        "No selected local files were found to copy.".to_string()
    } else {
        format!(
            "Would copy {} into the new worktree after confirmation.",
            copies.join(", ")
        )
    };
    Ok(format!(
        "Would run git worktree add {} -b unclog/{} {} from {}. {env_note} No files were changed.",
        dest.display(),
        name,
        base_branch,
        project.display()
    ))
}

pub fn overlap_warning(project: &Path) -> String {
    let shown = checked_project(project)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "this project".to_string());
    let mut hits = Vec::new();
    if let Ok(sessions) = crate::sessions::recent_paths() {
        for (tool, path) in sessions {
            if path
                .to_ascii_lowercase()
                .contains(&shown.to_ascii_lowercase())
            {
                hits.push(format!("{tool} session in {path}"));
            }
        }
    }
    if hits.is_empty() {
        format!("No active local sessions currently name {shown}.")
    } else {
        format!(
            "Active sessions overlap {shown}: {}. Create a worktree before starting another agent.",
            hits.join("; ")
        )
    }
}

pub fn create(
    project: &Path,
    name: &str,
    base_branch: &str,
    copy_files: &[String],
) -> Result<WorktreeInfo, String> {
    let project = checked_project(project)?;
    let dest = dest_for(name)?;
    valid_branch(base_branch)?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    git(
        &project,
        &[
            "worktree",
            "add",
            dest.to_str().ok_or("invalid worktree path")?,
            "-b",
            &format!("unclog/{name}"),
            base_branch,
        ],
    )?;
    for file in copy_list(&project, copy_files) {
        fs::copy(project.join(&file), dest.join(&file)).map_err(|e| e.to_string())?;
    }
    Ok(info_for(
        dest.to_string_lossy().into_owned(),
        format!("unclog/{name}"),
        base_branch,
    ))
}

pub fn preview_merge(project: &Path, name: &str) -> Result<String, String> {
    let project = checked_project(project)?;
    valid_name(name)?;
    let branch = format!("unclog/{name}");
    let status = git(&project, &["status", "--porcelain"])?;
    if !status.trim().is_empty() {
        return Ok(format!(
            "Project has uncommitted files. Merge of {branch} will stop if Git reports a conflict. No files were changed."
        ));
    }
    Ok(format!(
        "Would merge {branch} into {}. If Git reports a conflict, Unclog aborts and leaves both worktrees untouched.",
        project.display()
    ))
}

pub fn merge_back(project: &Path, name: &str) -> Result<String, String> {
    let project = checked_project(project)?;
    valid_name(name)?;
    let branch = format!("unclog/{name}");
    match git(&project, &["merge", "--no-ff", "--no-edit", &branch]) {
        Ok(text) => Ok(text),
        Err(err) => {
            let _ = git(&project, &["merge", "--abort"]);
            Err(format!(
                "Merge stopped because of a conflict. Both worktrees were left untouched. {err}"
            ))
        }
    }
}

pub fn preview_discard(project: &Path, name: &str) -> Result<String, String> {
    let dest = dest_for(name)?;
    let _ = checked_project(project)?;
    Ok(format!(
        "Would remove worktree {} and delete branch unclog/{name} after confirmation.",
        dest.display()
    ))
}

pub fn discard(project: &Path, name: &str) -> Result<String, String> {
    let project = checked_project(project)?;
    let dest = dest_for(name)?;
    git(
        &project,
        &[
            "worktree",
            "remove",
            "--force",
            dest.to_str().ok_or("invalid worktree path")?,
        ],
    )?;
    let _ = git(&project, &["branch", "-D", &format!("unclog/{name}")]);
    Ok(format!("Removed worktree {name}."))
}

pub fn launch(path: &Path, tool: &str) -> Result<String, String> {
    let path = checked_project(path)?;
    let exe = match tool {
        "cursor" => "cursor",
        "codex" => "codex",
        "claude" => "claude",
        "opencode" => "opencode",
        _ => return Err("Choose Cursor, Codex, Claude, or OpenCode to launch.".to_string()),
    };
    let mut command = Command::new(exe);
    crate::procutil::hide_window(&mut command);
    command
        .current_dir(&path)
        .spawn()
        .map_err(|e| format!("Could not launch {exe}: {e}"))?;
    Ok(format!("Launched {exe} in {}.", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn init_repo(repo: &Path) {
        let _ = fs::remove_dir_all(repo);
        fs::create_dir_all(repo).expect("repo");
        git(repo, &["init"]).expect("init");
        git(repo, &["config", "user.email", "unclog@local"]).expect("email");
        git(repo, &["config", "user.name", "Unclog"]).expect("name");
        fs::write(repo.join("README.md"), "temp").expect("readme");
        fs::write(repo.join(".env"), "LOCAL_ONLY=1").expect("env");
        git(repo, &["add", "README.md"]).expect("add");
        git(repo, &["commit", "-m", "init"]).expect("commit");
    }

    #[test]
    fn creates_lists_merges_and_discards_worktree() {
        let repo = crate::datadir::test_tmp("worktree-repo");
        init_repo(&repo);
        crate::datadir::set_test_data_dir(Some(crate::datadir::test_tmp("worktree-data")));
        let preview = preview_create(&repo, "agent-a", "HEAD", &[".env".into()]).expect("preview");
        assert!(preview.contains("No files were changed") || preview.contains("Would copy"));
        let created = create(&repo, "agent-a", "HEAD", &[".env".into()]).expect("create");
        assert!(created.branch.contains("agent-a"));
        let listed = list(&repo).expect("list");
        assert!(listed.iter().any(|item| item.branch.contains("agent-a")));
        fs::write(Path::new(&created.path).join("README.md"), "from worktree").expect("edit");
        git(Path::new(&created.path), &["add", "README.md"]).expect("add");
        git(Path::new(&created.path), &["commit", "-m", "worktree"]).expect("commit");
        merge_back(&repo, "agent-a").expect("merge");
        discard(&repo, "agent-a").expect("discard");
        crate::datadir::set_test_data_dir(None);
    }

    #[test]
    fn merge_conflict_aborts_and_leaves_worktrees() {
        let repo = crate::datadir::test_tmp("worktree-conflict");
        init_repo(&repo);
        crate::datadir::set_test_data_dir(Some(crate::datadir::test_tmp("worktree-conflict-data")));
        let created = create(&repo, "agent-b", "HEAD", &[]).expect("create");
        fs::write(repo.join("README.md"), "main change").expect("main");
        git(&repo, &["add", "README.md"]).expect("add main");
        git(&repo, &["commit", "-m", "main"]).expect("commit main");
        fs::write(
            Path::new(&created.path).join("README.md"),
            "worktree change",
        )
        .expect("wt");
        git(Path::new(&created.path), &["add", "README.md"]).expect("add wt");
        git(Path::new(&created.path), &["commit", "-m", "wt"]).expect("commit wt");
        let err = merge_back(&repo, "agent-b").expect_err("conflict");
        assert!(
            err.contains("conflict") || err.contains("Conflict") || err.contains("Merge stopped")
        );
        assert_eq!(
            fs::read_to_string(repo.join("README.md")).expect("main file"),
            "main change"
        );
        discard(&repo, "agent-b").expect("discard");
        crate::datadir::set_test_data_dir(None);
    }
}
