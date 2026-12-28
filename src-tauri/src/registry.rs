use crate::scanner;
use crate::types::RuleDefinition;
use std::path::PathBuf;

#[cfg(test)]
thread_local! {
    static TEST_HOME: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub fn home_var(key: &str) -> Option<PathBuf> {
    #[cfg(test)]
    if matches!(key, "USERPROFILE" | "APPDATA" | "LOCALAPPDATA") {
        if let Some(path) = TEST_HOME.with(|slot| slot.borrow().clone()) {
            return Some(match key {
                "APPDATA" => path.join("AppData").join("Roaming"),
                "LOCALAPPDATA" => path.join("AppData").join("Local"),
                _ => path,
            });
        }
    }
    let override_key = match key {
        "USERPROFILE" => Some("UNCLOG_HOME"),
        "APPDATA" => Some("UNCLOG_APPDATA"),
        "LOCALAPPDATA" => Some("UNCLOG_LOCALAPPDATA"),
        _ => None,
    };
    if let Some(name) = override_key {
        if let Some(value) = std::env::var_os(name) {
            return Some(PathBuf::from(value));
        }
    }
    std::env::var_os(key).map(PathBuf::from)
}

#[cfg(test)]
pub fn set_test_home(path: Option<PathBuf>) {
    TEST_HOME.with(|slot| *slot.borrow_mut() = path);
}

pub fn env_path(key: &str, relative: &str) -> Option<PathBuf> {
    Some(home_var(key)?.join(relative))
}

pub fn override_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn tool_home(tool_id: &str) -> Option<PathBuf> {
    #[cfg(test)]
    if TEST_HOME.with(|slot| slot.borrow().is_some()) {
        return match tool_id {
            "codex" => env_path("USERPROFILE", ".codex"),
            "claude-code" => env_path("USERPROFILE", ".claude"),
            "copilot" => env_path("USERPROFILE", ".copilot"),
            "gemini-cli" | "antigravity" => env_path("USERPROFILE", ".gemini"),
            "opencode" => env_path("USERPROFILE", r".local\share\opencode"),
            "ollama" => env_path("USERPROFILE", ".ollama"),
            "huggingface" => env_path("USERPROFILE", r".cache\huggingface"),
            "cargo" => env_path("USERPROFILE", ".cargo"),
            "continue" => env_path("USERPROFILE", ".continue"),
            "cline" => env_path("USERPROFILE", ".cline"),
            "llama" => env_path("LOCALAPPDATA", "llama.cpp"),
            "kilo" => env_path("USERPROFILE", r".config\kilo"),
            "cursor" => env_path("USERPROFILE", ".cursor"),
            "claude-desktop" => env_path("APPDATA", "Claude"),
            "lmstudio" => env_path("USERPROFILE", ".lmstudio"),
            "jan" => env_path("APPDATA", r"Jan\data"),
            "zed" => env_path("APPDATA", "Zed"),
            "windsurf" | "devin" => env_path("APPDATA", "devin"),
            "goose" => env_path("USERPROFILE", ".config\\goose"),
            "qwen" => env_path("USERPROFILE", ".qwen"),
            "kiro" => env_path("USERPROFILE", ".kiro"),
            "kimi" => env_path("USERPROFILE", ".kimi"),
            "grok-build" => env_path("USERPROFILE", ".grok"),
            _ => None,
        };
    }
    match tool_id {
        "codex" => override_dir("CODEX_HOME").or_else(|| env_path("USERPROFILE", ".codex")),
        "claude-code" => {
            override_dir("CLAUDE_CONFIG_DIR").or_else(|| env_path("USERPROFILE", ".claude"))
        }
        "copilot" => override_dir("COPILOT_HOME").or_else(|| env_path("USERPROFILE", ".copilot")),
        "gemini-cli" | "antigravity" => {
            override_dir("GEMINI_CLI_HOME").or_else(|| env_path("USERPROFILE", ".gemini"))
        }
        "opencode" => override_dir("XDG_DATA_HOME")
            .map(|root| root.join("opencode"))
            .or_else(|| env_path("USERPROFILE", r".local\share\opencode")),
        "ollama" => override_dir("OLLAMA_MODELS")
            .and_then(|path| path.parent().map(PathBuf::from))
            .or_else(|| env_path("USERPROFILE", ".ollama")),
        "huggingface" => override_dir("HF_HOME")
            .or_else(|| {
                override_dir("HF_HUB_CACHE").and_then(|path| path.parent().map(PathBuf::from))
            })
            .or_else(|| env_path("USERPROFILE", r".cache\huggingface")),
        "cargo" => override_dir("CARGO_HOME").or_else(|| env_path("USERPROFILE", ".cargo")),
        "continue" => {
            override_dir("CONTINUE_GLOBAL_DIR").or_else(|| env_path("USERPROFILE", ".continue"))
        }
        "cline" => override_dir("CLINE_DIR").or_else(|| env_path("USERPROFILE", ".cline")),
        "llama" => override_dir("LLAMA_HOME")
            .or_else(|| override_dir("LLAMA_CACHE"))
            .or_else(|| env_path("LOCALAPPDATA", "llama.cpp")),
        "kilo" => override_dir("XDG_CONFIG_HOME")
            .map(|root| root.join("kilo"))
            .or_else(|| env_path("USERPROFILE", r".config\kilo")),
        "cursor" => env_path("USERPROFILE", ".cursor"),
        "claude-desktop" => env_path("APPDATA", "Claude"),
        "lmstudio" => env_path("USERPROFILE", ".lmstudio"),
        "jan" => env_path("APPDATA", r"Jan\data"),
        "zed" => env_path("APPDATA", "Zed"),
        "windsurf" | "devin" => env_path("APPDATA", "devin"),
        "goose" => env_path("USERPROFILE", ".config\\goose"),
        "qwen" => env_path("USERPROFILE", ".qwen"),
        "kiro" => env_path("USERPROFILE", ".kiro"),
        "kimi" => env_path("USERPROFILE", ".kimi"),
        "grok-build" => env_path("USERPROFILE", ".grok"),
        _ => None,
    }
}

pub fn opencode_db() -> Option<PathBuf> {
    #[cfg(test)]
    if TEST_HOME.with(|slot| slot.borrow().is_some()) {
        return tool_home("opencode").map(|root| root.join("opencode.db"));
    }
    override_dir("OPENCODE_DB")
        .or_else(|| tool_home("opencode").map(|root| root.join("opencode.db")))
}

pub fn cline_mcp_settings() -> Option<PathBuf> {
    override_dir("CLINE_MCP_SETTINGS_PATH").or_else(|| {
        env_path(
            "APPDATA",
            r"Code\User\globalStorage\saoudrizwan.claude-dev\settings\cline_mcp_settings.json",
        )
    })
}

pub fn expand_root(raw: &str) -> Option<PathBuf> {
    if let Some(rest) = raw.strip_prefix("~/") {
        return env_path("USERPROFILE", rest);
    }
    let (key, relative) = raw.strip_prefix('%')?.split_once("%\\")?;
    let base = home_var(key)?;
    Some(base.join(relative))
}

pub fn tools() -> Result<Vec<RuleDefinition>, String> {
    scanner::rules()
        .map(|bundle| bundle.agents)
        .map_err(|e| e.to_string())
}

fn resolve_config(raw: &str) -> Option<PathBuf> {
    if raw.starts_with('%') || raw.starts_with("~/") {
        expand_root(raw)
    } else {
        Some(PathBuf::from(raw))
    }
}

pub fn config_targets() -> Vec<(String, String, PathBuf, String)> {
    let mut out = Vec::new();
    let Ok(tools) = tools() else {
        return out;
    };
    for tool in tools {
        let format = tool
            .config_format
            .clone()
            .unwrap_or_else(|| "json".to_string());
        for config in tool.config_files {
            if let Some(mut path) = resolve_config(&config) {
                if tool.id == "codex" {
                    if let Some(home) = tool_home("codex") {
                        path = home.join("config.toml");
                    }
                } else if tool.id == "claude-code" && config.contains(".mcp.json") {
                    if let Some(home) = tool_home("claude-code") {
                        path = home.join(".mcp.json");
                    }
                } else if tool.id == "copilot" {
                    if let Some(home) = tool_home("copilot") {
                        path = home.join("mcp-config.json");
                    }
                } else if tool.id == "gemini-cli" {
                    if let Some(home) = tool_home("gemini-cli") {
                        path = home.join("settings.json");
                    }
                } else if tool.id == "continue" {
                    if let Some(home) = tool_home("continue") {
                        path = home.join("config.yaml");
                    }
                } else if tool.id == "cline" && config.contains("settings") {
                    if let Some(home) = tool_home("cline") {
                        path = home.join("data").join("settings");
                    }
                }
                out.push((
                    tool.name.clone(),
                    "mcp_config".to_string(),
                    path,
                    format.clone(),
                ));
            }
        }
    }
    if let Some(path) = cline_mcp_settings() {
        out.push((
            "Cline".to_string(),
            "mcp_config".to_string(),
            path,
            "json".to_string(),
        ));
    }
    out
}

pub fn session_roots() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    if let Ok(tools) = tools() {
        for tool in tools {
            for raw in tool.session_roots {
                if let Some(path) = resolve_config(&raw) {
                    let resolved = match tool.id.as_str() {
                        "codex" => tool_home("codex")
                            .map(|home| home.join("sessions"))
                            .unwrap_or(path),
                        "claude-code" => tool_home("claude-code")
                            .map(|home| home.join("projects"))
                            .unwrap_or(path),
                        "copilot" => tool_home("copilot")
                            .map(|home| home.join("session-state"))
                            .unwrap_or(path),
                        "gemini-cli" => tool_home("gemini-cli")
                            .map(|home| home.join("tmp"))
                            .unwrap_or(path),
                        _ => path,
                    };
                    out.push((tool.name.clone(), resolved));
                }
            }
        }
    }
    if let Some(root) = tool_home("codex") {
        let archived = root.join("archived_sessions");
        if !out.iter().any(|(_, path)| path == &archived) {
            out.push(("OpenAI Codex CLI".into(), archived));
        }
    }
    out
}

pub fn mcp_disable_method(tool_name: &str) -> Option<String> {
    tools().ok()?.into_iter().find_map(|tool| {
        if tool.name == tool_name || tool.id == tool_name {
            tool.mcp_disable
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn honors_unclog_home_override() {
        let fixture = crate::datadir::test_tmp("registry-home");
        set_test_home(Some(fixture.clone()));
        let path = env_path("USERPROFILE", ".codex").expect("path");
        assert!(path.starts_with(&fixture));
        set_test_home(None);
    }

    #[test]
    fn honors_codex_home_override() {
        let fixture = crate::datadir::test_tmp("codex-home");
        std::env::set_var("CODEX_HOME", &fixture);
        assert_eq!(tool_home("codex").as_deref(), Some(fixture.as_path()));
        std::env::remove_var("CODEX_HOME");
    }

    #[test]
    fn registry_lists_extra_tools() {
        let tools = tools().expect("rules");
        for id in [
            "copilot",
            "claude-desktop",
            "antigravity",
            "cline",
            "continue",
            "lmstudio",
            "roo",
            "kilo",
            "aider",
            "llama",
            "jan",
            "goose",
            "qwen",
            "kiro",
            "amp",
            "crush",
            "pi",
            "junie",
            "kimi",
            "grok-build",
        ] {
            assert!(
                tools.iter().any(|tool| tool.id == id),
                "missing registry tool {id}"
            );
        }
    }
}
