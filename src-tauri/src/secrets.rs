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
            ("OpenAI project key", r"\bsk-proj-[A-Za-z0-9_\-]{20,}"),
            ("OpenAI service key", r"\bsk-svcacct-[A-Za-z0-9_\-]{20,}"),
            ("OpenAI admin key", r"\bsk-admin-[A-Za-z0-9_\-]{20,}"),
            ("OpenAI secret key", r"\bsk-[A-Za-z0-9]{20,}"),
            ("Anthropic key", r"\bsk-ant-[A-Za-z0-9_\-]{20,}"),
            ("OpenRouter key", r"\bsk-or-v1-[A-Za-z0-9]{20,}"),
            ("GitHub PAT", r"\bghp_[A-Za-z0-9]{20,}"),
            ("GitHub OAuth token", r"\bgho_[A-Za-z0-9]{20,}"),
            ("GitHub user token", r"\bghu_[A-Za-z0-9]{20,}"),
            ("GitHub server token", r"\bghs_[A-Za-z0-9]{20,}"),
            ("GitHub refresh token", r"\bghr_[A-Za-z0-9]{20,}"),
            ("GitHub fine-grained PAT", r"\bgithub_pat_[A-Za-z0-9_]{20,}"),
            ("AWS access key", r"\bAKIA[0-9A-Z]{16}\b"),
            ("AWS temporary key", r"\bASIA[0-9A-Z]{16}\b"),
            ("Stripe live key", r"\bsk_live_[A-Za-z0-9]{16,}"),
            ("Resend key", r"\bre_[A-Za-z0-9]{8}_[A-Za-z0-9]{24}\b"),
            ("Supabase key", r"\bsbp_[A-Za-z0-9]{16,}"),
            ("Firecrawl key", r"\bfc-[A-Za-z0-9]{16,}"),
            ("Google API key", r"\bAIza[0-9A-Za-z_\-]{20,}"),
            ("Slack token", r"\bxox[baprs]-[A-Za-z0-9-]{10,}"),
            ("Hugging Face token", r"\bhf_[A-Za-z0-9]{20,}"),
            ("NVIDIA key", r"\bnvapi-[A-Za-z0-9_\-]{20,}"),
            ("Groq key", r"\bgsk_[A-Za-z0-9]{20,}"),
            ("xAI key", r"\bxai-[A-Za-z0-9]{20,}"),
            ("Bearer token", r"\bBearer\s+[A-Za-z0-9\-._~+/]+=*"),
            (
                "Private key block",
                r"-----BEGIN (?:RSA |OPENSSH |EC |DSA )?PRIVATE KEY-----[\s\S]*?-----END (?:RSA |OPENSSH |EC |DSA )?PRIVATE KEY-----",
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
    crate::registry::env_path(key, relative)
}

fn default_config_targets() -> Vec<(String, String, PathBuf)> {
    let mut targets = Vec::new();
    let mut push = |tool: &str, surface: &str, path: Option<PathBuf>| {
        if let Some(path) = path {
            targets.push((tool.to_string(), surface.to_string(), path));
        }
    };
    for (tool, surface, path, _) in crate::registry::config_targets() {
        push(&tool, &surface, Some(path));
    }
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
    scan_text_at(tool, surface, path, text, 1, findings);
}

fn scan_text_at(
    tool: &str,
    surface: &str,
    path: &Path,
    text: &str,
    start_line: u32,
    findings: &mut Vec<SecretFinding>,
) {
    for pattern in patterns() {
        if pattern.provider == "Private key block" {
            for matched in pattern.regex.find_iter(text) {
                let value = matched.as_str();
                let line = start_line
                    + text[..matched.start()]
                        .bytes()
                        .filter(|byte| *byte == b'\n')
                        .count() as u32;
                findings.push(SecretFinding {
                    id: format!(
                        "{}:{}:{}:{}",
                        surface,
                        display_path(path),
                        line,
                        findings.len()
                    ),
                    surface: surface.to_string(),
                    tool: tool.to_string(),
                    provider: pattern.provider.to_string(),
                    path: display_path(path),
                    line,
                    masked: mask(value),
                    remediation: remediation_for(tool),
                });
            }
            continue;
        }
        for (index, line) in text.lines().enumerate() {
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
                        start_line + index as u32,
                        findings.len()
                    ),
                    surface: surface.to_string(),
                    tool: tool.to_string(),
                    provider: pattern.provider.to_string(),
                    path: display_path(path),
                    line: start_line + index as u32,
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

fn supports_env_substitution(tool: &str) -> bool {
    matches!(
        tool,
        "OpenAI Codex CLI"
            | "OpenAI Codex"
            | "Claude Code"
            | "OpenCode"
            | "Gemini CLI / Antigravity"
    )
}

fn env_name_for(provider: &str) -> String {
    format!(
        "UNCLOG_{}",
        provider
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            })
            .collect::<String>()
    )
}

fn remediation_for(tool: &str) -> String {
    if supports_env_substitution(tool) {
        "Rotate the key. These tools can read environment variables; Unclog will rewrite the file only after you confirm a preview.".to_string()
    } else {
        "Rotate the key. This tool may pass MCP values as literal strings, so Unclog will not rewrite `${VAR}` placeholders automatically.".to_string()
    }
}

pub fn preview_remediation(project_path: Option<String>) -> Result<Vec<String>, String> {
    let report = scan(project_path)?;
    if report.findings.is_empty() {
        return Ok(vec![
            "No keys were found, so there is nothing to remediate.".to_string(),
        ]);
    }
    Ok(report
        .findings
        .into_iter()
        .map(|finding| {
            if supports_env_substitution(&finding.tool) {
                format!(
                    "Would replace the {} key in {}:{} with ${{{}}} after confirmation. The raw key is not shown.",
                    finding.provider,
                    finding.path,
                    finding.line,
                    env_name_for(&finding.provider)
                )
            } else {
                format!(
                    "{} does not have a verified environment-variable substitution path. Rotate the {} key at {}:{}.",
                    finding.tool, finding.provider, finding.path, finding.line
                )
            }
        })
        .collect())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct RemediationBackup {
    original: String,
    backup: String,
}

pub fn apply_remediation(project_path: Option<String>) -> Result<Vec<String>, String> {
    let preview = preview_remediation(project_path.clone())?;
    let report = scan(project_path)?;
    let backup_root = crate::datadir::join("backups")?
        .join(format!("secrets-{}", Utc::now().format("%Y%m%dT%H%M%SZ")));
    fs::create_dir_all(&backup_root).map_err(|e| e.to_string())?;
    let mut manifest = Vec::new();
    let mut changed = Vec::new();
    let mut rewritten = std::collections::BTreeSet::new();
    for finding in report.findings {
        if !supports_env_substitution(&finding.tool) {
            continue;
        }
        let path = paths::checked(Path::new(&finding.path)).map_err(|e| e.to_string())?;
        let key = display_path(&path);
        if !rewritten.insert(key.clone()) {
            continue;
        }
        let original = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let backup = backup_root.join(format!("{}.bak", rewritten.len()));
        fs::write(&backup, &original).map_err(|e| e.to_string())?;
        manifest.push(RemediationBackup {
            original: key,
            backup: display_path(&backup),
        });
        let mut next = original.clone();
        for pattern in patterns() {
            let replacement = format!("${{{}}}", env_name_for(pattern.provider));
            next = pattern
                .regex
                .replace_all(&next, regex::NoExpand(replacement.as_str()))
                .into_owned();
        }
        if next != original {
            let tmp = path.with_extension("unclog.tmp");
            fs::write(&tmp, next).map_err(|e| e.to_string())?;
            fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
            changed.push(format!(
                "Rewrote {} to use environment placeholders. Backup stored in the Unclog data folder.",
                finding.path
            ));
        }
    }
    fs::write(
        backup_root.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if changed.is_empty() {
        changed.push(
            "No files were rewritten. Tools without verified substitution were left unchanged."
                .to_string(),
        );
    }
    changed.insert(0, format!("Preview had {} line(s).", preview.len()));
    Ok(changed)
}

pub fn rollback_remediation() -> Result<String, String> {
    let root = crate::datadir::join("backups")?;
    let mut latest: Option<PathBuf> = None;
    if root.exists() {
        for entry in fs::read_dir(&root).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("secrets-"))
            {
                latest = Some(match latest {
                    Some(current) if current > path => current,
                    _ => path,
                });
            }
        }
    }
    let Some(dir) = latest else {
        return Err("No secret remediation backup is available.".to_string());
    };
    let manifest: Vec<RemediationBackup> =
        serde_json::from_slice(&fs::read(dir.join("manifest.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let mut restored = 0u32;
    for item in manifest {
        let original = paths::checked(Path::new(&item.original)).map_err(|e| e.to_string())?;
        let backup = paths::checked(Path::new(&item.backup)).map_err(|e| e.to_string())?;
        let bytes = fs::read(&backup).map_err(|e| e.to_string())?;
        fs::write(&original, bytes).map_err(|e| e.to_string())?;
        restored += 1;
    }
    Ok(format!(
        "Restored {restored} file(s) from the latest secret backup."
    ))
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
    let mut command = Command::new("git");
    crate::procutil::hide_window(&mut command);
    let output = command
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
        ["diff", "--no-color", "-U0", "--"].as_slice(),
        ["diff", "--cached", "--no-color", "-U0", "--"].as_slice(),
    ] {
        match git_output(project, args) {
            Ok(diff) => scan_added_diff(project, &diff, &mut state.findings),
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
    match git_output(project, &["ls-files", "--others", "--exclude-standard"]) {
        Ok(listed) => {
            for relative in listed.lines().filter(|line| !line.is_empty()) {
                let path = project.join(relative);
                scan_file(state, "Git", "untracked_file", &path, false);
            }
        }
        Err(warning) => state.warnings.push(warning),
    }
}

fn scan_added_diff(project: &Path, diff: &str, findings: &mut Vec<SecretFinding>) {
    let mut current = project.to_path_buf();
    let mut new_line = 1u32;
    for line in diff.lines() {
        if let Some(path) = line.strip_prefix("+++ b/") {
            current = project.join(path);
            continue;
        }
        if let Some(header) = line.strip_prefix("@@") {
            if let Some(plus) = header.split('+').nth(1) {
                new_line = plus
                    .split(|ch: char| !ch.is_ascii_digit())
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(1);
            }
            continue;
        }
        if let Some(added) = line.strip_prefix('+') {
            if added.starts_with("++") {
                continue;
            }
            scan_text_at("Git", "git_diff", &current, added, new_line, findings);
            new_line = new_line.saturating_add(1);
        } else if !line.starts_with('-') && !line.starts_with('\\') {
            new_line = new_line.saturating_add(1);
        }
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
        _ => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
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
        let dir = crate::datadir::test_tmp("secrets");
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
            Path::new("none.txt"),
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

    #[test]
    fn redacts_entire_private_key_block() {
        let text = "-----BEGIN PRIVATE KEY-----\nSECRETMATERIALHERE\n-----END PRIVATE KEY-----";
        let scrubbed = scrub(text);
        assert!(scrubbed.contains("[REDACTED_PRIVATE_KEY_BLOCK]"));
        assert!(!scrubbed.contains("SECRETMATERIALHERE"));
    }

    #[test]
    fn detects_resend_and_github_oauth_tokens() {
        let mut findings = Vec::new();
        scan_text(
            "Project",
            "project_file",
            Path::new("keys.env"),
            "RESEND=re_abcdefgh_abcdefghijklmnopqrstuvwx\nGH=gho_abcdefghijklmnopqrstuvwxyz1234\n",
            &mut findings,
        );
        assert!(findings.iter().any(|item| item.provider == "Resend key"));
        assert!(findings
            .iter()
            .any(|item| item.provider == "GitHub OAuth token"));
    }

    #[test]
    fn remediates_fixture_codex_config_and_rolls_back() {
        let root = crate::datadir::test_tmp("secrets-remediate");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".codex")).expect("codex");
        crate::registry::set_test_home(Some(root.clone()));
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        let config = root.join(".codex").join("config.toml");
        fs::write(
            &config,
            "api_key = \"sk-proj-abcdefghijklmnopqrstuvwxyz123456\"\n",
        )
        .expect("write");
        let preview =
            preview_remediation(Some(root.to_string_lossy().into_owned())).expect("preview");
        assert!(preview.iter().any(|line| line.contains("Would replace")));
        assert!(!preview
            .iter()
            .any(|line| line.contains("abcdefghijklmnopqrstuvwxyz")));
        apply_remediation(Some(root.to_string_lossy().into_owned())).expect("apply");
        let rewritten = fs::read_to_string(&config).expect("rewritten");
        assert!(rewritten.contains("${UNCLOG_OPENAI_PROJECT_KEY}"));
        assert!(!rewritten.contains("sk-proj-abcdefghijklmnopqrstuvwxyz123456"));
        rollback_remediation().expect("rollback");
        let restored = fs::read_to_string(&config).expect("restored");
        assert!(restored.contains("sk-proj-abcdefghijklmnopqrstuvwxyz123456"));
        crate::registry::set_test_home(None);
        crate::datadir::set_test_data_dir(None);
    }
}
