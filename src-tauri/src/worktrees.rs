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

fn ahead_behind(path: &Path) -> (u32, u32) {
    let text = git(
        path,
        &["rev-list", "--left-right", "--count", "@{upstream}...HEAD"],
    )
    .unwrap_or_default();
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

fn info_for(path: String, branch: String) -> WorktreeInfo {
    let dirty = git(Path::new(&path), &["status", "--porcelain"])
        .map(|status| status.lines().filter(|line| !line.is_empty()).count() as u32)
        .unwrap_or(0);
    let (ahead, behind) = ahead_behind(Path::new(&path));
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

pub fn list(project: &Path) -> Result<Vec<WorktreeInfo>, String> {
    let project = checked_project(project)?;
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
            out.push(info_for(path.clone(), branch.clone()));
            path.clear();
            branch.clear();
        }
    }
    if !path.is_empty() {
        out.push(info_for(path, branch));
    }
    Ok(out)
}

fn dest_for(name: &str) -> Result<PathBuf, String> {
    if name.trim().is_empty()
        || name.contains(['\\', '/', ':', ' '])
        || name.contains("..")
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err("Worktree name must be a simple folder name.".to_string());
    }
    Ok(crate::datadir::worktrees_dir()?.join(name))
}

pub fn preview_create(project: &Path, name: &str) -> Result<String, String> {
    let project = checked_project(project)?;
    let dest = dest_for(name)?;
    let env_files: Vec<String> = [".env", ".env.local"]
        .into_iter()
        .filter(|file| project.join(file).exists())
        .map(|file| file.to_string())
        .collect();
    let env_note = if env_files.is_empty() {
        "No .env files were found to copy.".to_string()
    } else {
        format!(
            "Would copy {} into the new worktree after confirmation.",
            env_files.join(", ")
        )
    };
    Ok(format!(
        "Would run git worktree add {} -b unclog/{} from {}. {env_note} No files were changed.",
        dest.display(),
        name,
        project.display()
    ))
}

pub fn overlap_warning(project: &Path) -> String {
    let shown = checked_project(project)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "this project".to_string());
    format!(
        "If Cursor and Codex are both editing {shown}, create a worktree before starting the second agent."
    )
}

pub fn create(project: &Path, name: &str) -> Result<WorktreeInfo, String> {
    let project = checked_project(project)?;
    let dest = dest_for(name)?;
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
        ],
    )?;
    for file in [".env", ".env.local"] {
        let source = project.join(file);
        if source.exists() {
            fs::copy(&source, dest.join(file)).map_err(|e| e.to_string())?;
        }
    }
    Ok(info_for(
        dest.to_string_lossy().into_owned(),
        format!("unclog/{name}"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_lists_worktree_in_temp_repo() {
        let repo = crate::datadir::test_tmp("worktree-repo");
        let _ = fs::remove_dir_all(&repo);
        fs::create_dir_all(&repo).expect("repo");
        git(&repo, &["init"]).expect("init");
        git(&repo, &["config", "user.email", "unclog@local"]).expect("email");
        git(&repo, &["config", "user.name", "Unclog"]).expect("name");
        fs::write(repo.join("README.md"), "temp").expect("readme");
        fs::write(repo.join(".env"), "LOCAL_ONLY=1").expect("env");
        git(&repo, &["add", "README.md"]).expect("add");
        git(&repo, &["commit", "-m", "init"]).expect("commit");
        let dest_root = crate::datadir::test_tmp("worktrees");
        let _ = fs::remove_dir_all(&dest_root);
        fs::create_dir_all(&dest_root).expect("dest");
        let dest = dest_root.join("agent-a");
        git(
            &repo,
            &[
                "worktree",
                "add",
                dest.to_str().expect("dest path"),
                "-b",
                "unclog/agent-a",
            ],
        )
        .expect("worktree");
        fs::copy(repo.join(".env"), dest.join(".env")).expect("copy env");
        let listed = list(&repo).expect("list");
        assert!(listed
            .iter()
            .any(|item| item.branch.contains("agent-a") || item.path.contains("agent-a")));
        assert_eq!(
            fs::read_to_string(dest.join(".env")).expect("env copy"),
            "LOCAL_ONLY=1"
        );
        let preview = preview_create(&repo, "agent-b").expect("preview");
        assert!(preview.contains("No files were changed"));
        let _ = git(
            &repo,
            &[
                "worktree",
                "remove",
                "--force",
                dest.to_str().expect("dest path"),
            ],
        );
    }
}
