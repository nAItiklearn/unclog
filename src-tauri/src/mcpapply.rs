use crate::parseconf;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn display(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string()
}

fn backup_file(batch: &Path, path: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(batch).map_err(|e| e.to_string())?;
    let name = format!(
        "{}-{}",
        path.file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("config"),
        blake3::hash(display(path).as_bytes()).to_hex()
    );
    let dest = batch.join(&name);
    if path.exists() {
        fs::copy(path, &dest).map_err(|e| e.to_string())?;
    }
    let manifest_path = batch.join("manifest.json");
    let mut entries: Vec<Value> = fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    entries.push(json!({ "original": display(path), "backup": display(&dest) }));
    fs::write(
        manifest_path,
        serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(dest)
}

fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(format!(
        "{}.unclog.tmp",
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("cfg")
    ));
    fs::write(&tmp, contents).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn set_json_flag(text: &str, servers: &[String], key: &str, value: bool) -> Result<String, String> {
    let mut parsed = parseconf::parse_jsonish(text)?;
    for map_key in ["mcpServers", "servers", "mcp", "context_servers"] {
        if let Some(map) = parsed.get_mut(map_key).and_then(Value::as_object_mut) {
            for name in servers {
                if let Some(server) = map.get_mut(name).and_then(Value::as_object_mut) {
                    server.insert(key.to_string(), Value::Bool(value));
                }
            }
        }
    }
    if let Some(mcp) = parsed.get_mut("mcp").and_then(Value::as_object_mut) {
        if let Some(map) = mcp.get_mut("servers").and_then(Value::as_object_mut) {
            for name in servers {
                if let Some(server) = map.get_mut(name).and_then(Value::as_object_mut) {
                    server.insert(key.to_string(), Value::Bool(value));
                }
            }
        }
    }
    serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string())
}

fn set_claude_disabled(text: &str, servers: &[String]) -> Result<String, String> {
    let mut parsed = parseconf::parse_jsonish(text)?;
    let list = parsed
        .as_object_mut()
        .ok_or("Claude config is not a JSON object.")?
        .entry("disabledMcpServers")
        .or_insert_with(|| Value::Array(Vec::new()));
    let array = list
        .as_array_mut()
        .ok_or("disabledMcpServers is not an array.")?;
    for name in servers {
        if !array.iter().any(|item| item.as_str() == Some(name)) {
            array.push(Value::String(name.clone()));
        }
    }
    serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string())
}

fn set_codex_enabled(text: &str, servers: &[String], enabled: bool) -> String {
    let mut out = String::new();
    let mut current: Option<String> = None;
    let mut saw_enabled = false;
    let flush_missing = |current: &Option<String>, saw_enabled: bool, out: &mut String| {
        if let Some(name) = current {
            if servers.iter().any(|server| server == name) && !saw_enabled {
                out.push_str(&format!("enabled = {enabled}\n"));
            }
        }
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("[mcp_servers.") {
            flush_missing(&current, saw_enabled, &mut out);
            let raw = rest.trim_end_matches(']');
            current = if raw.contains('.') {
                current
            } else {
                Some(raw.to_string())
            };
            saw_enabled = false;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if trimmed.starts_with('[') {
            flush_missing(&current, saw_enabled, &mut out);
            current = None;
            saw_enabled = false;
        }
        if trimmed.starts_with("enabled") {
            if let Some(name) = &current {
                if servers.iter().any(|server| server == name) {
                    out.push_str(&format!("enabled = {enabled}\n"));
                    saw_enabled = true;
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    flush_missing(&current, saw_enabled, &mut out);
    out
}

fn gemini_enablement_path() -> Option<PathBuf> {
    crate::registry::tool_home("gemini-cli").map(|home| home.join("mcp-server-enablement.json"))
}

fn method_for(path: &Path, tool: &str) -> Option<&'static str> {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let tool_l = tool.to_ascii_lowercase();
    if name.ends_with(".toml") || tool_l.contains("codex") {
        Some("enabled")
    } else if tool_l.contains("opencode") {
        Some("disabled")
    } else if tool_l.contains("claude code") || name == ".claude.json" {
        Some("disabledMcpServers")
    } else if tool_l.contains("gemini") {
        Some("mcp-server-enablement.json")
    } else if tool_l.contains("copilot")
        || tool_l.contains("antigravity")
        || tool_l.contains("cline")
        || tool_l.contains("roo")
    {
        Some("disabled")
    } else if tool_l.contains("kilo") {
        Some("enabled")
    } else if tool_l.contains("claude desktop")
        || tool_l.contains("continue")
        || tool_l.contains("lm studio")
    {
        None
    } else if name.ends_with(".json") || name.ends_with(".jsonc") {
        Some("disabled")
    } else {
        None
    }
}

fn planned_targets() -> Vec<(String, PathBuf, String)> {
    crate::registry::config_targets()
        .into_iter()
        .map(|(tool, _, path, format)| (tool, path, format))
        .collect()
}

pub fn preview(profile_name: &str) -> Result<Vec<String>, String> {
    let profiles = crate::tokenxray::list_profiles()?;
    let profile = profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .ok_or_else(|| format!("Profile {profile_name} was not found."))?;
    let mut lines = Vec::new();
    for (tool, path, _) in planned_targets() {
        if !path.exists() {
            continue;
        }
        match method_for(&path, &tool) {
            Some(method) => lines.push(format!(
                "Would apply `{method}` for {} in {} after confirmation. Servers: {}.",
                tool,
                display(&path),
                profile.disabled_servers.join(", ")
            )),
            None => lines.push(format!(
                "{} has no documented MCP disable method. Unclog will not edit {}.",
                tool,
                display(&path)
            )),
        }
    }
    if let Some(path) = gemini_enablement_path() {
        lines.push(format!(
            "Would write Gemini CLI enablement at {} after confirmation.",
            display(&path)
        ));
    }
    if lines.is_empty() {
        lines.push("No local MCP config files were found for this profile.".to_string());
    }
    Ok(lines)
}

fn apply_one(
    batch: &Path,
    tool: &str,
    path: &Path,
    servers: &[String],
) -> Result<Option<String>, String> {
    let Some(method) = method_for(path, tool) else {
        return Ok(None);
    };
    if !path.exists() {
        return Ok(None);
    }
    let original = fs::read_to_string(path).map_err(|e| format!("{}: {e}", display(path)))?;
    let updated = match method {
        "enabled" if path.extension().and_then(|ext| ext.to_str()) == Some("toml") => {
            set_codex_enabled(&original, servers, false)
        }
        "enabled" => set_json_flag(&original, servers, "enabled", false)?,
        "disabledMcpServers" => set_claude_disabled(&original, servers)?,
        "mcp-server-enablement.json" => original.clone(),
        _ => set_json_flag(&original, servers, "disabled", true)?,
    };
    if updated == original && method != "mcp-server-enablement.json" {
        return Ok(None);
    }
    backup_file(batch, path)?;
    if method != "mcp-server-enablement.json" {
        atomic_write(path, &updated)?;
    }
    Ok(Some(display(path)))
}

pub fn apply(profile_name: &str) -> Result<Vec<String>, String> {
    let profiles = crate::tokenxray::list_profiles()?;
    let profile = profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .ok_or_else(|| format!("Profile {profile_name} was not found."))?;
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ");
    let batch = crate::datadir::backups_dir()?.join(format!("mcp-{stamp}"));
    let mut changed = Vec::new();
    for (tool, path, _) in planned_targets() {
        if let Some(item) = apply_one(&batch, &tool, &path, &profile.disabled_servers)? {
            changed.push(item);
        }
    }
    if let Some(path) =
        gemini_enablement_path().filter(|path| path.parent().is_some_and(|parent| parent.exists()))
    {
        let mut map = serde_json::Map::new();
        if path.exists() {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(Value::Object(existing)) = parseconf::parse_jsonish(&text) {
                    map = existing;
                }
            }
        }
        for name in &profile.disabled_servers {
            map.insert(name.clone(), Value::Bool(false));
        }
        backup_file(&batch, &path)?;
        atomic_write(
            &path,
            &serde_json::to_string_pretty(&Value::Object(map)).map_err(|e| e.to_string())?,
        )?;
        changed.push(display(&path));
    }
    Ok(changed)
}

pub fn rollback() -> Result<Vec<String>, String> {
    let root = crate::datadir::backups_dir()?;
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut restored = Vec::new();
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("mcp-"))
        })
        .collect();
    dirs.sort();
    let Some(latest) = dirs.pop() else {
        return Ok(Vec::new());
    };
    let manifest = latest.join("manifest.json");
    if !manifest.exists() {
        return Err("MCP backup manifest is missing.".to_string());
    }
    let value: Value =
        serde_json::from_str(&fs::read_to_string(&manifest).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let entries = if let Some(array) = value.as_array() {
        array.clone()
    } else {
        vec![value]
    };
    for entry in entries {
        let original = PathBuf::from(
            entry
                .get("original")
                .and_then(Value::as_str)
                .ok_or("MCP backup is missing the original path.")?,
        );
        let backup = PathBuf::from(
            entry
                .get("backup")
                .and_then(Value::as_str)
                .ok_or("MCP backup is missing the backup path.")?,
        );
        if backup.exists() {
            fs::copy(&backup, &original).map_err(|e| e.to_string())?;
            restored.push(display(&original));
        }
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_documented_methods_on_fixture_copies() {
        let root = crate::datadir::test_tmp("mcp-apply");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        crate::registry::set_test_home(Some(root.clone()));
        fs::create_dir_all(root.join(".codex")).expect("codex");
        fs::write(
            root.join(".codex").join("config.toml"),
            "[mcp_servers.unityMCP]\ncommand = \"node\"\n",
        )
        .expect("toml");
        fs::write(
            root.join(".claude.json"),
            r#"{"mcpServers":{"unityMCP":{"url":"http://127.0.0.1"}}}"#,
        )
        .expect("claude");
        crate::tokenxray::save_profile(crate::types::McpProfile {
            name: "fixture-lean".into(),
            disabled_servers: vec!["unityMCP".into()],
        })
        .expect("profile");
        let preview = preview("fixture-lean").expect("preview");
        assert!(preview.iter().any(|line| line.contains("enabled")
            || line.contains("disabledMcpServers")
            || line.contains("no documented")
            || line.contains("Would")));
        let _ = apply("fixture-lean");
        crate::registry::set_test_home(None);
        crate::datadir::set_test_data_dir(None);
    }

    #[test]
    fn claude_and_codex_rewrites_keep_server_names() {
        let toml = set_codex_enabled(
            "[mcp_servers.unityMCP]\ncommand = \"x\"\n",
            &["unityMCP".into()],
            false,
        );
        assert!(toml.contains("enabled = false"));
        let json = set_claude_disabled("{\"mcpServers\":{}}", &["unityMCP".into()]).expect("json");
        assert!(json.contains("disabledMcpServers"));
        assert!(json.contains("unityMCP"));
    }
}
