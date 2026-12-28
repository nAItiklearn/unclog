use crate::types::{McpProfile, TokenTaxItem, TokenTaxReport};
use chrono::Utc;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

const CONTEXT_WINDOW: u32 = 200_000;

fn estimate_tokens(text: &str) -> u32 {
    crate::tokenizer::count_tokens(text)
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string()
}

fn env_path(key: &str, relative: &str) -> Option<PathBuf> {
    crate::registry::env_path(key, relative)
}

fn profiles_path() -> PathBuf {
    crate::datadir::profiles_path().unwrap_or_else(|_| PathBuf::from("mcp-profiles.json"))
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let meta = fs::metadata(path).map_err(|e| format!("{}: {e}", display_path(path)))?;
    if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
        return Ok(None);
    }
    fs::read_to_string(path)
        .map(Some)
        .map_err(|e| format!("{}: {e}", display_path(path)))
}

fn json_servers(text: &str) -> Vec<(String, bool, String)> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for key in ["mcpServers", "servers", "mcp"] {
        if let Some(map) = value.get(key).and_then(Value::as_object) {
            for (name, server) in map {
                let enabled = server
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(true)
                    && !server
                        .get("disabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                out.push((name.clone(), enabled, server.to_string()));
            }
        }
    }
    out
}

fn toml_servers(text: &str) -> Vec<(String, bool, String)> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let mut body = String::new();
    let mut enabled = true;
    let flush = |current: &mut Option<String>,
                 body: &mut String,
                 enabled: &mut bool,
                 out: &mut Vec<(String, bool, String)>| {
        if let Some(name) = current.take() {
            out.push((name, *enabled, body.clone()));
        }
        body.clear();
        *enabled = true;
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("[mcp_servers.") {
            let raw = rest.trim_end_matches(']');
            if raw.contains('.') {
                continue;
            }
            flush(&mut current, &mut body, &mut enabled, &mut out);
            current = Some(raw.to_string());
            continue;
        }
        if trimmed.starts_with('[') {
            flush(&mut current, &mut body, &mut enabled, &mut out);
            continue;
        }
        if current.is_some() {
            body.push_str(line);
            body.push('\n');
            if trimmed == "enabled = false" {
                enabled = false;
            }
        }
    }
    flush(&mut current, &mut body, &mut enabled, &mut out);
    out
}

fn push_file_item(
    items: &mut Vec<TokenTaxItem>,
    tool: &str,
    kind: &str,
    name: &str,
    path: &Path,
    warnings: &mut Vec<String>,
) {
    match read_text(path) {
        Ok(Some(text)) => items.push(TokenTaxItem {
            tool: tool.to_string(),
            kind: kind.to_string(),
            name: name.to_string(),
            path: display_path(path),
            enabled: true,
            estimated_tokens: estimate_tokens(&text),
        }),
        Ok(None) => {}
        Err(warning) => warnings.push(warning),
    }
}

pub fn scan(project_path: Option<String>) -> Result<TokenTaxReport, String> {
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    let configs = [
        (
            "Cursor",
            env_path("USERPROFILE", r".cursor\mcp.json"),
            false,
        ),
        (
            "OpenAI Codex",
            env_path("USERPROFILE", r".codex\config.toml"),
            true,
        ),
        (
            "Claude Code",
            env_path("USERPROFILE", ".claude.json"),
            false,
        ),
        (
            "OpenCode",
            env_path("USERPROFILE", r".config\opencode\opencode.json"),
            false,
        ),
        (
            "VS Code / Copilot",
            env_path("APPDATA", r"Code\User\mcp.json"),
            false,
        ),
        (
            "Gemini CLI / Antigravity",
            env_path("USERPROFILE", r".gemini\settings.json"),
            false,
        ),
        (
            "Windsurf",
            env_path("USERPROFILE", r".codeium\windsurf\mcp_config.json"),
            false,
        ),
    ];

    let mut configs: Vec<(String, Option<PathBuf>, bool)> = configs
        .into_iter()
        .map(|(tool, path, toml)| (tool.to_string(), path, toml))
        .collect();
    for (tool, _surface, path, format) in crate::registry::config_targets() {
        if !configs
            .iter()
            .any(|(_, existing, _)| existing.as_ref() == Some(&path))
        {
            configs.push((tool, Some(path), format == "toml"));
        }
    }

    for (tool, path, toml) in configs {
        let Some(path) = path else { continue };
        let tool = tool.as_str();
        match read_text(&path) {
            Ok(Some(text)) => {
                let servers = if toml {
                    toml_servers(&text)
                } else {
                    json_servers(&text)
                };
                if servers.is_empty() {
                    items.push(TokenTaxItem {
                        tool: tool.to_string(),
                        kind: "mcp_config".to_string(),
                        name: "no enabled MCP servers".to_string(),
                        path: display_path(&path),
                        enabled: false,
                        estimated_tokens: 0,
                    });
                }
                for (name, enabled, body) in servers {
                    items.push(TokenTaxItem {
                        tool: tool.to_string(),
                        kind: "mcp_server".to_string(),
                        name,
                        path: display_path(&path),
                        enabled,
                        estimated_tokens: if enabled { estimate_tokens(&body) } else { 0 },
                    });
                }
            }
            Ok(None) => warnings.push(format!("{} config missing: {}", tool, display_path(&path))),
            Err(warning) => warnings.push(warning),
        }
    }

    let project = project_path
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let rule_files = [
        ("OpenAI Codex", "AGENTS.md"),
        ("Claude Code", "CLAUDE.md"),
        ("Gemini CLI / Antigravity", "GEMINI.md"),
        ("Windsurf", ".windsurfrules"),
        ("VS Code / Copilot", r".github\copilot-instructions.md"),
        ("Cursor", r".cursor\rules"),
        ("Aider", ".aider.conf.yml"),
    ];
    for (tool, relative) in rule_files {
        push_file_item(
            &mut items,
            tool,
            "rules",
            relative,
            &project.join(relative),
            &mut warnings,
        );
    }
    if let Ok(entries) = fs::read_dir(project.join(".cursor").join("rules")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("mdc") {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("rule.mdc")
                    .to_string();
                if name != "codex-workflow.mdc" {
                    push_file_item(&mut items, "Cursor", "rules", &name, &path, &mut warnings);
                }
            }
        }
    }

    let mut missing_ignores = Vec::new();
    for ignore in [".cursorignore", ".geminiignore", ".aiderignore"] {
        if !project.join(ignore).exists() {
            missing_ignores.push(format!("{}\\{ignore}", display_path(&project)));
        }
    }

    let total_tokens = items
        .iter()
        .filter(|item| item.enabled)
        .map(|item| item.estimated_tokens)
        .sum();
    Ok(TokenTaxReport {
        items,
        total_tokens,
        context_percent_200k: ((u64::from(total_tokens) * 100) / u64::from(CONTEXT_WINDOW)) as u32,
        missing_ignores,
        warnings,
        scanned_at: Utc::now().to_rfc3339(),
    })
}

pub fn list_profiles() -> Result<Vec<McpProfile>, String> {
    let path = profiles_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn save_profile(profile: McpProfile) -> Result<Vec<McpProfile>, String> {
    if profile.name.trim().is_empty() {
        return Err("Profile name is required.".to_string());
    }
    let mut profiles = list_profiles()?;
    profiles.retain(|existing| existing.name != profile.name);
    profiles.push(profile);
    let path = profiles_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&profiles).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(profiles)
}

fn disable_json_servers(text: &str, disabled: &[String]) -> Result<String, String> {
    let mut value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    for key in ["mcpServers", "servers", "mcp"] {
        if let Some(map) = value.get_mut(key).and_then(Value::as_object_mut) {
            for name in disabled {
                if let Some(server) = map.get_mut(name).and_then(Value::as_object_mut) {
                    server.insert("enabled".to_string(), Value::Bool(false));
                }
            }
        }
    }
    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}

fn disable_toml_servers(text: &str, disabled: &[String]) -> String {
    let mut out = String::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("[mcp_servers.") {
            let raw = rest.trim_end_matches(']');
            current = if raw.contains('.') {
                current
            } else {
                Some(raw.to_string())
            };
        } else if trimmed.starts_with('[') {
            current = None;
        }
        if trimmed.starts_with("enabled") {
            if let Some(name) = &current {
                if disabled.iter().any(|server| server == name) {
                    out.push_str("enabled = false\n");
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    for name in disabled {
        let header = format!("[mcp_servers.{name}]");
        if out.contains(&header) && !out.contains(&format!("{header}\nenabled = false")) {
            out = out.replace(&header, &format!("{header}\nenabled = false"));
        }
    }
    out
}

pub fn apply_profile_to_paths(
    profile_name: &str,
    paths: &[(PathBuf, bool)],
) -> Result<Vec<String>, String> {
    let profiles = list_profiles()?;
    let profile = profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .ok_or_else(|| format!("Profile {profile_name} was not found."))?;
    let mut changed = Vec::new();
    for (path, toml) in paths {
        if !path.exists() {
            continue;
        }
        let original = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let backup = path.with_extension(format!(
            "{}.unclog.bak",
            path.extension().and_then(|e| e.to_str()).unwrap_or("cfg")
        ));
        fs::write(&backup, &original).map_err(|e| e.to_string())?;
        let updated = if *toml {
            disable_toml_servers(&original, &profile.disabled_servers)
        } else {
            disable_json_servers(&original, &profile.disabled_servers)?
        };
        fs::write(path, updated).map_err(|e| e.to_string())?;
        changed.push(display_path(path));
    }
    Ok(changed)
}

pub fn rollback_profile_paths(paths: &[(PathBuf, bool)]) -> Result<Vec<String>, String> {
    let mut restored = Vec::new();
    for (path, _) in paths {
        let backup = path.with_extension(format!(
            "{}.unclog.bak",
            path.extension().and_then(|e| e.to_str()).unwrap_or("cfg")
        ));
        if backup.exists() {
            fs::copy(&backup, path).map_err(|e| e.to_string())?;
            restored.push(display_path(path));
        }
    }
    Ok(restored)
}

pub fn preview_profile(profile_name: &str) -> Result<Vec<String>, String> {
    let profiles = list_profiles()?;
    let profile = profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .ok_or_else(|| format!("Profile {profile_name} was not found."))?;
    Ok(profile
        .disabled_servers
        .iter()
        .map(|server| {
            format!(
                "Would disable MCP server `{server}` in local tool configs after confirmation. No files were changed."
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_tokens_from_text() {
        assert_eq!(estimate_tokens(""), 0);
        assert!(estimate_tokens("abcd") >= 1);
        assert!(estimate_tokens("hello world") >= 2);
    }

    #[test]
    fn parses_json_and_toml_mcp_servers() {
        let json =
            r#"{"mcpServers":{"unityMCP":{"url":"http://127.0.0.1:8080/mcp","enabled":true}}}"#;
        let servers = json_servers(json);
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].0, "unityMCP");
        let toml = "[mcp_servers.node_repl]\ncommand = \"node\"\n[mcp_servers.cua_repl]\nenabled = false\n";
        let parsed = toml_servers(toml);
        assert_eq!(parsed.len(), 2);
        assert!(parsed.iter().any(|s| s.0 == "cua_repl" && !s.1));
    }

    #[test]
    fn live_scan_finds_real_project_rules() {
        let report = scan(Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("repo")
                .to_string_lossy()
                .into_owned(),
        ))
        .expect("scan");
        assert!(report.items.iter().any(|item| item.name == "AGENTS.md"));
        assert!(report
            .missing_ignores
            .iter()
            .any(|path| path.ends_with(".cursorignore")));
    }

    #[test]
    fn profile_apply_and_rollback_on_disposable_copy() {
        let dir = crate::datadir::test_tmp("mcp-profile");
        crate::datadir::set_test_data_dir(Some(dir.join("data")));
        let path = dir.join("mcp.json");
        fs::write(
            &path,
            r#"{"mcpServers":{"unityMCP":{"url":"http://127.0.0.1:8080/mcp"}}}"#,
        )
        .expect("write copy");
        save_profile(McpProfile {
            name: "test-lean".to_string(),
            disabled_servers: vec!["unityMCP".to_string()],
        })
        .expect("save");
        apply_profile_to_paths("test-lean", &[(path.clone(), false)]).expect("apply");
        let applied = fs::read_to_string(&path).expect("read applied");
        assert!(applied.contains("\"enabled\": false"));
        rollback_profile_paths(&[(path.clone(), false)]).expect("rollback");
        let restored = fs::read_to_string(&path).expect("read restored");
        assert!(!restored.contains("\"enabled\": false"));
        crate::datadir::set_test_data_dir(None);
    }
}
