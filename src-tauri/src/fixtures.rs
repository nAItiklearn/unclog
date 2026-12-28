#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    fn write_tool_home(root: &std::path::Path) {
        fs::create_dir_all(root.join(".codex").join("sessions")).unwrap();
        fs::write(
            root.join(".codex").join("config.toml"),
            "[mcp_servers.demo]\ncommand = \"node\"\n",
        )
        .unwrap();
        fs::write(
            root.join(".codex").join("sessions").join("a.jsonl"),
            "{\"role\":\"user\",\"text\":\"hello fixture\",\"payload\":{\"info\":{\"total_token_usage\":{\"total_tokens\":9}}}}\n",
        )
        .unwrap();
        fs::create_dir_all(root.join(".claude").join("projects").join("demo")).unwrap();
        fs::write(
            root.join(".claude.json"),
            "{\"mcpServers\":{\"demo\":{\"command\":\"node\"}}}",
        )
        .unwrap();
        fs::write(
            root.join(".claude")
                .join("projects")
                .join("demo")
                .join("b.jsonl"),
            "{\"role\":\"assistant\",\"message\":{\"usage\":{\"input_tokens\":3,\"output_tokens\":2},\"content\":\"claude fixture\"}}\n",
        )
        .unwrap();
        fs::create_dir_all(root.join(".cursor")).unwrap();
        fs::write(
            root.join(".cursor").join("mcp.json"),
            "{\"mcpServers\":{\"demo\":{\"url\":\"http://127.0.0.1\"}}}",
        )
        .unwrap();
        fs::create_dir_all(root.join(".copilot").join("session-state").join("s1")).unwrap();
        fs::write(
            root.join(".copilot").join("mcp-config.json"),
            "{\"mcpServers\":{\"demo\":{\"type\":\"http\"}}}",
        )
        .unwrap();
        fs::write(
            root.join(".copilot")
                .join("session-state")
                .join("s1")
                .join("events.jsonl"),
            "{\"type\":\"user\",\"text\":\"copilot fixture\"}\n",
        )
        .unwrap();
        fs::create_dir_all(root.join(".gemini").join("tmp").join("x").join("chats")).unwrap();
        fs::write(
            root.join(".gemini").join("settings.json"),
            "{\"mcpServers\":{\"demo\":{\"httpUrl\":\"http://127.0.0.1\"}}}",
        )
        .unwrap();
        fs::write(
            root.join(".gemini")
                .join("tmp")
                .join("x")
                .join("chats")
                .join("c.jsonl"),
            "{\"role\":\"user\",\"text\":\"gemini fixture\"}\n",
        )
        .unwrap();
        fs::create_dir_all(root.join(".config").join("opencode")).unwrap();
        fs::write(
            root.join(".config").join("opencode").join("opencode.json"),
            "{\n  // jsonc\n  \"mcp\": {\"demo\": {\"type\": \"local\"}}\n}\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("AppData").join("Roaming").join("Claude")).unwrap();
        fs::write(
            root.join("AppData")
                .join("Roaming")
                .join("Claude")
                .join("claude_desktop_config.json"),
            "{\"mcpServers\":{}}",
        )
        .unwrap();
        fs::create_dir_all(root.join(".continue")).unwrap();
        fs::write(
            root.join(".continue").join("config.yaml"),
            "mcpServers:\n  demo:\n    command: node\n",
        )
        .unwrap();
        fs::create_dir_all(root.join(".cline").join("data")).unwrap();
        fs::write(root.join(".cline").join("data").join("settings"), "{}").unwrap();
        fs::create_dir_all(root.join(".lmstudio")).unwrap();
        fs::write(
            root.join(".lmstudio").join("mcp.json"),
            "{\"mcpServers\":{}}",
        )
        .unwrap();
        fs::write(root.join("empty.json"), "").unwrap();
        fs::write(root.join("corrupt.json"), "{not json").unwrap();
        let bom = {
            let mut bytes = vec![0xEF, 0xBB, 0xBF];
            bytes.extend_from_slice(b"{\"mcpServers\":{}}");
            bytes
        };
        fs::write(root.join("bom.json"), bom).unwrap();
    }

    #[test]
    fn fixture_matrix_scans_without_touching_real_homes() {
        let root = crate::datadir::test_tmp("fixture-matrix");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        write_tool_home(&root);
        crate::registry::set_test_home(Some(root.clone()));
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        let secrets = crate::secrets::scan(Some(root.to_string_lossy().into_owned()));
        assert!(secrets.is_ok());
        let tax = crate::tokenxray::scan(Some(root.to_string_lossy().into_owned()));
        assert!(tax.is_ok());
        let index = crate::sessions::rebuild_index();
        assert!(index.is_ok());
        let quota = crate::quota::scan(Some(root.to_string_lossy().into_owned()));
        assert!(quota.is_ok());
        assert!(crate::parseconf::parse_jsonish("\u{feff}{\"a\":1}").is_ok());
        assert!(crate::parseconf::parse_jsonish("{ // c\n \"a\": 1 }").is_ok());
        assert!(crate::parseconf::parse_toml("[[[bad").is_err());
        crate::registry::set_test_home(None);
        crate::datadir::set_test_data_dir(None);
    }

    #[test]
    fn live_readonly_scan_compares_installed_tool_roots() {
        crate::registry::set_test_home(None);
        let rules = crate::scanner::rules().expect("rules");
        let mut present = 0usize;
        for tool in rules.agents {
            for raw in tool.roots {
                if let Some(path) = crate::scanner::expand(&raw) {
                    if path.exists() {
                        present += 1;
                    }
                }
            }
        }
        assert!(present > 0, "expected at least one installed tool root");
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo")
            .to_string_lossy()
            .into_owned();
        crate::secrets::scan(Some(repo.clone())).expect("secrets");
        crate::tokenxray::scan(Some(repo.clone())).expect("tax");
        crate::quota::scan(Some(repo)).expect("quota");
        let _ = crate::wslconfig::read();
        let _ = crate::coldcompress::preview();
    }
}
