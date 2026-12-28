use crate::safety::paths;
use crate::types::{SecretFinding, SecretScanReport};
use chrono::Utc;
use regex::Regex;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

struct Pattern {
    provider: &'static str,
    regex: Regex,
}

fn patterns() -> &'static [Pattern] {
    static PATTERNS: OnceLock<Vec<Pattern>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let specs: &[(&str, &str)] = &[
            ("OpenAI project key", r"sk-proj-[A-Za-z0-9_\-]{20,}"),
            ("OpenAI secret key", r"sk-[A-Za-z0-9]{20,}"),
            ("Anthropic key", r"sk-ant-[A-Za-z0-9_\-]{20,}"),
            ("GitHub PAT", r"ghp_[A-Za-z0-9]{20,}"),
            ("GitHub fine-grained PAT", r"github_pat_[A-Za-z0-9_]{20,}"),
            ("AWS access key", r"AKIA[0-9A-Z]{16}"),
            ("Stripe live key", r"sk_live_[A-Za-z0-9]{16,}"),
            ("Resend key", r"\bre_[A-Za-z0-9]{16,}"),
            ("Supabase key", r"\bsbp_[A-Za-z0-9]{16,}"),
            ("Firecrawl key", r"\bfc-[A-Za-z0-9]{16,}"),
            ("Google API key", r"AIza[0-9A-Za-z_\-]{20,}"),
            (
                "Private key header",
                r"-----BEGIN (?:RSA |OPENSSH |EC |DSA )?PRIVATE KEY-----",
            ),
        ];
        specs
            .iter()
            .filter_map(|(provider, expr)| {
                Regex::new(expr)
                    .ok()
                    .map(|regex| Pattern { provider, regex })
            })
            .collect()
    })
}

fn mask(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 8 {
        return "*".repeat(chars.len().max(4));
    }
    let prefix: String = chars.iter().take(6).collect();
    let suffix: String = chars
        .iter()
        .rev()
        .take(4)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{prefix}…{suffix}")
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string()
}

fn env_path(key: &str, relative: &str) -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os(key)?);
    Some(base.join(relative))
}

fn default_config_targets() -> Vec<(String, String, PathBuf)> {
    let mut targets = Vec::new();
    let mut push = |tool: &str, surface: &str, path: Option<PathBuf>| {
        if let Some(path) = path {
            targets.push((tool.to_string(), surface.to_string(), path));
        }
    };
    push(
        "Cursor",
        "mcp_config",
        env_path("USERPROFILE", r".cursor\mcp.json"),
    );
    push(
        "OpenAI Codex",
        "mcp_config",
        env_path("USERPROFILE", r".codex\config.toml"),
    );
    push(
        "Claude Code",
        "mcp_config",
        env_path("USERPROFILE", ".claude.json"),
    );
    push(
        "Claude Code",
        "mcp_config",
        env_path("USERPROFILE", r".claude\.mcp.json"),
    );
    push(
        "Windsurf",
        "mcp_config",
        env_path("USERPROFILE", r".codeium\windsurf\mcp_config.json"),
    );
    push(
        "OpenCode",
        "mcp_config",
        env_path("USERPROFILE", r".config\opencode\opencode.json"),
    );
    push(
        "VS Code / Copilot",
        "mcp_config",
        env_path("APPDATA", r"Code\User\mcp.json"),
    );
    push(
        "Gemini CLI / Antigravity",
        "mcp_config",
        env_path("USERPROFILE", r".gemini\settings.json"),
    );
    targets
}

fn project_targets(project: &Path) -> Vec<(String, String, PathBuf)> {
    let names = [
        ("Cursor", "project_file", r".cursor\mcp.json"),
        ("Cursor", "project_file", r".cursorignore"),
        ("OpenAI Codex", "project_file", "AGENTS.md"),
        ("Claude Code", "project_file", "CLAUDE.md"),
        ("Claude Code", "project_file", ".mcp.json"),
        ("Claude Code", "project_file", ".claudeignore"),
        ("Windsurf", "project_file", ".windsurfrules"),
        ("OpenCode", "project_file", "opencode.json"),
        ("VS Code / Copilot", "project_file", r".vscode\mcp.json"),
        (
            "VS Code / Copilot",
            "project_file",
            r".github\copilot-instructions.md",
        ),
        ("Gemini CLI / Antigravity", "project_file", "GEMINI.md"),
        ("Gemini CLI / Antigravity", "project_file", ".geminiignore"),
        ("Project", "project_file", ".env"),
        ("Project", "project_file", ".env.local"),
    ];
    names
        .iter()
        .map(|(tool, surface, relative)| {
            (
                (*tool).to_string(),
                (*surface).to_string(),
                project.join(relative),
            )
        })
        .collect()
}

fn cursor_rule_files(project: &Path) -> Vec<PathBuf> {
    let dir = project.join(".cursor").join("rules");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("mdc"))
        .collect()
}

fn scan_text(
    tool: &str,
    surface: &str,
    path: &Path,
    text: &str,
    findings: &mut Vec<SecretFinding>,
) {
    for (index, line) in text.lines().enumerate() {
        for pattern in patterns() {
            for matched in pattern.regex.find_iter(line) {
                let value = matched.as_str();
                if looks_like_placeholder(value) {
                    continue;
                }
                findings.push(SecretFinding {
                    id: format!(
                        "{}:{}:{}:{}",
                        surface,
                        display_path(path),
                        index + 1,
                        findings.len()
                    ),
                    surface: surface.to_string(),
                    tool: tool.to_string(),
                    provider: pattern.provider.to_string(),
                    path: display_path(path),
                    line: (index + 1) as u32,
                    masked: mask(value),
                    remediation: remediation_for(tool),
                });
            }
        }
    }
}

fn looks_like_placeholder(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("your_")
        || lower.contains("example")
        || lower.contains("placeholder")
        || lower.contains("redacted")
        || lower.contains("xxxxx")
}

fn remediation_for(tool: &str) -> String {
    match tool {
        "OpenAI Codex" | "Claude Code" | "OpenCode" | "Gemini CLI / Antigravity" => {
            "Rotate the key. These tools can often read environment variables; Unclog will not rewrite the file until you confirm a preview.".to_string()
        }
        _ => "Rotate the key. This tool may pass MCP values as literal strings, so Unclog will not rewrite `${VAR}` placeholders automatically.".to_string(),
    }
}

fn read_scan_file(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let checked = paths::checked(path).map_err(|e| format!("{}: {e}", display_path(path)))?;
    let meta = fs::metadata(&checked).map_err(|e| format!("{}: {e}", display_path(path)))?;
    if !meta.is_file() {
        return Ok(None);
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{} is larger than 2 MB and was skipped",
            display_path(path)
        ));
    }
    let bytes = fs::read(&checked).map_err(|e| format!("{}: {e}", display_path(path)))?;
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

struct ScanState {
    findings: Vec<SecretFinding>,
    files_scanned: u32,
    files_missing: Vec<String>,
    warnings: Vec<String>,
}

fn scan_file(state: &mut ScanState, tool: &str, surface: &str, path: &Path, report_missing: bool) {
    match read_scan_file(path) {
        Ok(Some(text)) => {
            state.files_scanned += 1;
            scan_text(tool, surface, path, &text, &mut state.findings);
        }
        Ok(None) => {
            if report_missing {
                state.files_missing.push(display_path(path));
            }
        }
        Err(warning) => state.warnings.push(warning),
    }
}

fn git_output(project: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(project)
        .args(args)
        .output()
        .map_err(|e| format!("git failed to start: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {} failed: {stderr}", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn scan_git(project: &Path, state: &mut ScanState) {
    if !project.join(".git").exists()
        && git_output(project, &["rev-parse", "--is-inside-work-tree"]).is_err()
    {
        state.warnings.push(format!(
            "{} is not a Git work tree; skipped uncommitted diff scan",
            display_path(project)
        ));
        return;
    }
    for args in [
        ["diff", "--no-color", "--"].as_slice(),
        ["diff", "--cached", "--no-color", "--"].as_slice(),
    ] {
        match git_output(project, args) {
            Ok(diff) => scan_text("Git", "git_diff", project, &diff, &mut state.findings),
            Err(warning) => state.warnings.push(warning),
        }
    }
    match git_output(project, &["ls-files", "--", ".env", ".env.local", ".env.*"]) {
        Ok(listed) => {
            for relative in listed.lines().filter(|line| !line.is_empty()) {
                let path = project.join(relative);
                scan_file(state, "Git", "project_file", &path, false);
            }
        }
        Err(warning) => state.warnings.push(warning),
    }
}

pub fn scan(project_path: Option<String>) -> Result<SecretScanReport, String> {
    let mut state = ScanState {
        findings: Vec::new(),
        files_scanned: 0,
        files_missing: Vec::new(),
        warnings: Vec::new(),
    };

    for (tool, surface, path) in default_config_targets() {
        scan_file(&mut state, &tool, &surface, &path, true);
    }

    let project = match project_path {
        Some(raw) if !raw.trim().is_empty() => PathBuf::from(raw),
        _ => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(r"D:\unclog")),
    };
    if project.is_dir() {
        for (tool, surface, path) in project_targets(&project) {
            scan_file(&mut state, &tool, &surface, &path, false);
        }
        for path in cursor_rule_files(&project) {
            scan_file(&mut state, "Cursor", "project_file", &path, false);
        }
        scan_git(&project, &mut state);
    } else {
        state.warnings.push(format!(
            "Project path {} is missing; scanned installed tool configs only",
            display_path(&project)
        ));
    }

    state
        .findings
        .sort_by(|a, b| a.path.cmp(&b.path).then(a.line.cmp(&b.line)));
    state
        .findings
        .dedup_by(|a, b| a.path == b.path && a.line == b.line && a.masked == b.masked);

    Ok(SecretScanReport {
        findings: state.findings,
        files_scanned: state.files_scanned,
        files_missing: state.files_missing,
        warnings: state.warnings,
        scanned_at: Utc::now().to_rfc3339(),
    })
}

pub fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for pattern in patterns() {
        let replacement = format!(
            "[REDACTED_{}]",
            pattern.provider.replace(' ', "_").to_uppercase()
        );
        out = pattern
            .regex
            .replace_all(&out, replacement.as_str())
            .into_owned();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp_dir() -> PathBuf {
        let dir = PathBuf::from(r"D:\unclog\.test-tmp\secrets");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn detects_known_prefixes_and_masks_them() {
        let dir = tmp_dir();
        let path = dir.join("sample.env");
        let mut file = fs::File::create(&path).expect("create fixture");
        writeln!(
            file,
            "OPENAI_API_KEY=sk-proj-abcdefghijklmnopqrstuvwxyz123456"
        )
        .expect("write fixture");
        writeln!(file, "uuid=550e8400-e29b-41d4-a716-446655440000").expect("write uuid");
        writeln!(file, "sha=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").expect("write sha");
        drop(file);

        let text = fs::read_to_string(&path).expect("read fixture");
        let mut findings = Vec::new();
        scan_text("Project", "project_file", &path, &text, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].provider, "OpenAI project key");
        assert!(findings[0].masked.contains('…'));
        assert!(!findings[0].masked.contains("abcdefghijklmnopqrstuvwxyz"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn ignores_uuid_and_git_sha() {
        let mut findings = Vec::new();
        scan_text(
            "Project",
            "project_file",
            Path::new(r"D:\unclog\.test-tmp\secrets\none.txt"),
            "id=550e8400-e29b-41d4-a716-446655440000\ncommit=0123456789abcdef0123456789abcdef01234567\n",
            &mut findings,
        );
        assert!(findings.is_empty());
    }

    #[test]
    fn scrub_redacts_keys() {
        let scrubbed = scrub("token sk-ant-abcdefghijklmnopqrstuvwxyz1234");
        assert!(scrubbed.contains("[REDACTED_ANTHROPIC_KEY]"));
        assert!(!scrubbed.contains("abcdefghijklmnopqrstuvwxyz1234"));
    }
}
