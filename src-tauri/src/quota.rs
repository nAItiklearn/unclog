use crate::types::QuotaBurnReport;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const WINDOW: Duration = Duration::from_secs(5 * 60 * 60);
const LOOP_WINDOW: ChronoDuration = ChronoDuration::minutes(3);

fn env_path(key: &str, relative: &str) -> Option<PathBuf> {
    crate::registry::env_path(key, relative)
}

fn estimate_tokens(text: &str) -> u32 {
    crate::tokenizer::count_tokens(text)
}

fn parse_time(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|value| value.with_timezone(&Utc))
        .or_else(|| raw.parse::<DateTime<Utc>>().ok())
}

fn in_window(when: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    now.signed_duration_since(when) <= ChronoDuration::hours(5)
        && when <= now + ChronoDuration::minutes(5)
}

fn recent_file(path: &Path, window: Duration) -> bool {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .map(|mtime| match SystemTime::now().duration_since(mtime) {
            Ok(age) => age <= window,
            Err(_) => true,
        })
        .unwrap_or(false)
}

fn usage_tokens(value: &Value) -> Option<u32> {
    let pointers = [
        "/payload/info/total_token_usage/total_tokens",
        "/payload/info/last_token_usage/total_tokens",
        "/token_count",
        "/message/usage/input_tokens",
        "/usage/input_tokens",
        "/tokens/input",
    ];
    for pointer in pointers {
        if let Some(number) = value.pointer(pointer).and_then(Value::as_u64) {
            let output = value
                .pointer("/message/usage/output_tokens")
                .or_else(|| value.pointer("/usage/output_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            return Some(number.saturating_add(output) as u32);
        }
    }
    None
}

fn failed_tool_event(value: &Value, line: &str) -> Option<String> {
    let kind = value
        .get("type")
        .or_else(|| value.get("event"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let failed = value
        .get("is_error")
        .or_else(|| value.get("isError"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || kind.contains("error")
        || kind.contains("fail")
        || value
            .pointer("/payload/type")
            .and_then(Value::as_str)
            .is_some_and(|text| text.to_ascii_lowercase().contains("error"));
    if !failed {
        return None;
    }
    error_signature(line)
}

fn error_signature(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    if !(lower.contains("error") || lower.contains("failed") || lower.contains("exception")) {
        return None;
    }
    if let Ok(value) = serde_json::from_str::<Value>(line) {
        if let Some(text) = value.get("error").and_then(Value::as_str) {
            return Some(text.chars().take(140).collect());
        }
        if let Some(text) = value
            .get("payload")
            .and_then(|payload| payload.get("message").or_else(|| payload.get("error")))
            .and_then(Value::as_str)
        {
            return Some(text.chars().take(140).collect());
        }
    }
    let stripped = line.replace(
        |ch: char| {
            ch.is_ascii_digit() || ch == '-' || ch == ':' || ch == '.' || ch == 'T' || ch == 'Z'
        },
        "",
    );
    Some(stripped.chars().take(140).collect())
}

fn record_loop(
    tool: &str,
    path: &Path,
    when: DateTime<Utc>,
    signature: String,
    hits: &mut HashMap<String, Vec<DateTime<Utc>>>,
    loops: &mut Vec<String>,
) {
    let key = format!("{tool}::{signature}");
    let stamps = hits.entry(key).or_default();
    stamps.push(when);
    stamps.retain(|stamp| {
        when.signed_duration_since(*stamp)
            .num_seconds()
            .unsigned_abs()
            <= LOOP_WINDOW.num_seconds().unsigned_abs()
    });
    if stamps.len() >= 4 {
        let alert = format!(
            "{tool} repeated a failing signature {} times within 3 minutes in {}",
            stamps.len(),
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("session")
        );
        if !loops.iter().any(|existing| existing == &alert) {
            loops.push(alert);
        }
    }
}

struct ScanAcc {
    events: u32,
    tokens: u32,
    by_tool: HashMap<String, u32>,
    loops: Vec<String>,
    loop_hits: HashMap<String, Vec<DateTime<Utc>>>,
    first_seen: Option<DateTime<Utc>>,
    last_seen: Option<DateTime<Utc>>,
}

impl ScanAcc {
    fn add(&mut self, tool: &str, tokens: u32) {
        self.events = self.events.saturating_add(1);
        self.tokens = self.tokens.saturating_add(tokens);
        *self.by_tool.entry(tool.to_string()).or_insert(0) += tokens;
    }
}

fn scan_jsonl_dir(tool: &str, root: &Path, now: DateTime<Utc>, acc: &mut ScanAcc) {
    if !root.exists() {
        return;
    }
    for entry in walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("jsonl") {
            continue;
        }
        if !recent_file(path, WINDOW) {
            continue;
        }
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parsed = serde_json::from_str::<Value>(line).ok();
            let stamp = parsed
                .as_ref()
                .and_then(|value| value.get("timestamp"))
                .and_then(Value::as_str)
                .and_then(parse_time);
            if let Some(when) = stamp {
                if !in_window(when, now) {
                    continue;
                }
            }
            let tokens = parsed
                .as_ref()
                .and_then(usage_tokens)
                .unwrap_or_else(|| estimate_tokens(line));
            acc.add(tool, tokens);
            if let Some(when) = stamp {
                acc.first_seen = Some(acc.first_seen.map(|old| old.min(when)).unwrap_or(when));
                acc.last_seen = Some(acc.last_seen.map(|old| old.max(when)).unwrap_or(when));
            }
            if let (Some(when), Some(value)) = (stamp, parsed.as_ref()) {
                if let Some(signature) = failed_tool_event(value, line) {
                    record_loop(
                        tool,
                        path,
                        when,
                        signature,
                        &mut acc.loop_hits,
                        &mut acc.loops,
                    );
                }
            }
        }
    }
}

fn scan_opencode(now: DateTime<Utc>, acc: &mut ScanAcc, warnings: &mut Vec<String>) {
    let Some(path) = crate::registry::opencode_db() else {
        warnings.push("USERPROFILE is not set; OpenCode quota scan skipped.".to_string());
        return;
    };
    if !path.exists() {
        warnings.push("OpenCode database missing".to_string());
        return;
    }
    let Ok(conn) = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        warnings.push("OpenCode database could not be opened read-only".to_string());
        return;
    };
    let cutoff_ms = (now - ChronoDuration::hours(5)).timestamp_millis();
    let mut stmt = match conn
        .prepare("SELECT time_created, data FROM session_message WHERE time_created >= ?1")
    {
        Ok(stmt) => stmt,
        Err(e) => {
            warnings.push(format!("OpenCode schema changed: {e}"));
            return;
        }
    };
    let rows = stmt.query_map([cutoff_ms], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    });
    let Ok(rows) = rows else {
        warnings.push("OpenCode session messages could not be read".to_string());
        return;
    };
    for row in rows.flatten() {
        let parsed = serde_json::from_str::<Value>(&row.1).ok();
        let tokens = parsed
            .as_ref()
            .and_then(usage_tokens)
            .unwrap_or_else(|| estimate_tokens(&row.1));
        acc.add("OpenCode", tokens);
        if let Some(when) = DateTime::<Utc>::from_timestamp_millis(row.0) {
            if let Some(value) = parsed.as_ref() {
                if let Some(signature) = failed_tool_event(value, &row.1) {
                    record_loop(
                        "OpenCode",
                        &path,
                        when,
                        signature,
                        &mut acc.loop_hits,
                        &mut acc.loops,
                    );
                }
            }
        }
    }
}

fn scan_sqlite_workspace(tool: &str, root: &Path, acc: &mut ScanAcc, warnings: &mut Vec<String>) {
    if !root.exists() {
        warnings.push(format!("{tool} workspaceStorage missing"));
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        warnings.push(format!("{tool} workspaceStorage unreadable"));
        return;
    };
    for entry in entries.flatten() {
        let db = entry.path().join("state.vscdb");
        if !db.exists() || !recent_file(&db, WINDOW) {
            continue;
        }
        let Ok(conn) = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
            continue;
        };
        for key in [
            "composer.composerData",
            "aiService.prompts",
            "aiService.generations",
            "interactive.sessions",
        ] {
            if let Ok(value) =
                conn.query_row("SELECT value FROM ItemTable WHERE key = ?1", [key], |row| {
                    row.get::<_, String>(0)
                })
            {
                acc.add(tool, estimate_tokens(&value));
            }
        }
    }
}

fn token_killers(project: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for ignore in [".cursorignore", ".claudeignore", ".geminiignore"] {
        if !project.join(ignore).exists() {
            out.push(format!(
                "Missing {ignore} in {}. Agents may index build output and caches.",
                project.display()
            ));
        }
    }
    for name in ["package-lock.json", "pnpm-lock.yaml", "Cargo.lock"] {
        let path = project.join(name);
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() > 200_000 {
                out.push(format!(
                    "{name} is {} bytes. Add it to ignore files so agents skip the lockfile.",
                    meta.len()
                ));
            }
        }
    }
    if let Ok(entries) = fs::read_dir(project) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("log") {
                if let Ok(meta) = fs::metadata(&path) {
                    if meta.len() > 1_000_000 {
                        out.push(format!(
                            "Giant log {} is {} bytes.",
                            path.display(),
                            meta.len()
                        ));
                    }
                }
            }
        }
    }
    out
}

pub fn scan(project_path: Option<String>) -> Result<QuotaBurnReport, String> {
    let now = Utc::now();
    let mut acc = ScanAcc {
        events: 0,
        tokens: 0,
        by_tool: HashMap::new(),
        loops: Vec::new(),
        loop_hits: HashMap::new(),
        first_seen: None,
        last_seen: None,
    };
    let mut warnings = Vec::new();

    if let Some(root) = crate::registry::tool_home("codex").map(|home| home.join("sessions")) {
        if !root.exists() {
            warnings.push("Codex sessions folder missing".to_string());
        }
        scan_jsonl_dir("OpenAI Codex", &root, now, &mut acc);
    }
    if let Some(root) = crate::registry::tool_home("claude-code").map(|home| home.join("projects"))
    {
        if !root.exists() {
            warnings.push("Claude Code projects folder missing".to_string());
        }
        scan_jsonl_dir("Claude Code", &root, now, &mut acc);
    }
    for (tool, root) in crate::registry::session_roots() {
        if tool.contains("Copilot") || tool.contains("Gemini") || tool.contains("Claude Desktop") {
            scan_jsonl_dir(&tool, &root, now, &mut acc);
        }
    }
    scan_opencode(now, &mut acc, &mut warnings);
    if let Some(root) = env_path("APPDATA", r"Cursor\User\workspaceStorage") {
        scan_sqlite_workspace("Cursor", &root, &mut acc, &mut warnings);
    }
    if let Some(root) = env_path("APPDATA", r"Code\User\workspaceStorage") {
        scan_sqlite_workspace("VS Code / Copilot", &root, &mut acc, &mut warnings);
    }
    if env_path("USERPROFILE", r".gemini\tmp")
        .map(|path| !path.exists())
        .unwrap_or(true)
    {
        warnings.push(
            "Gemini CLI tmp chats are missing; Antigravity summaries are not used for 5 hour burn."
                .to_string(),
        );
    }
    if env_path("APPDATA", r"Windsurf\User\workspaceStorage")
        .map(|path| {
            !path.exists()
                || fs::read_dir(&path)
                    .map(|entries| entries.count() == 0)
                    .unwrap_or(true)
        })
        .unwrap_or(true)
    {
        warnings.push("Windsurf workspaceStorage is missing or empty on this laptop.".to_string());
    }

    let by_tool: Vec<String> = acc
        .by_tool
        .iter()
        .map(|(tool, tokens)| format!("{tool}: {tokens} tokens"))
        .collect();
    let minutes = match (acc.first_seen, acc.last_seen) {
        (Some(first), Some(last)) => last.signed_duration_since(first).num_minutes().max(1) as u32,
        _ => 1,
    };
    let velocity = acc.tokens / minutes;
    let hottest_tool = acc
        .by_tool
        .into_iter()
        .max_by_key(|(_, value)| *value)
        .map(|(tool, _)| tool)
        .unwrap_or_else(|| "none".to_string());

    let project = project_path
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    Ok(QuotaBurnReport {
        window_hours: 5,
        events: acc.events,
        estimated_tokens: acc.tokens,
        hottest_tool,
        loop_alerts: acc.loops,
        token_killers: token_killers(&project),
        warnings,
        scanned_at: now.to_rfc3339(),
        by_tool,
        velocity_tokens_per_min: velocity,
    })
}

pub fn notify_loops(alerts: &[String]) {
    if alerts.is_empty() {
        return;
    }
    let stamp_path = crate::datadir::join("quota-alerts.json").ok();
    let mut seen: Vec<String> = stamp_path
        .as_ref()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    for alert in alerts {
        if seen.iter().any(|item| item == alert) {
            continue;
        }
        let _ = notify_rust_fallback(alert);
        seen.push(alert.clone());
    }
    if let Some(path) = stamp_path {
        let _ = fs::write(
            path,
            serde_json::to_string(&seen).unwrap_or_else(|_| "[]".into()),
        );
    }
}

fn notify_rust_fallback(alert: &str) -> Result<(), String> {
    // Native toast is sent from the Tauri command with the notification plugin.
    let _ = alert;
    Ok(())
}

pub fn preview_token_killer_fix(project: &Path, killer: &str) -> Result<String, String> {
    let project =
        crate::safety::paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))?;
    if killer.contains("Missing .cursorignore") {
        return Ok(format!(
            "Would create {}\\.cursorignore after confirmation.",
            project.display()
        ));
    }
    if killer.contains("lockfile")
        || killer.contains("Cargo.lock")
        || killer.contains("package-lock")
    {
        return Ok(format!(
            "Would add the lockfile to ignore files in {} after confirmation.",
            project.display()
        ));
    }
    Ok("No automatic fix is available for this token killer.".to_string())
}

pub fn apply_token_killer_fix(project: &Path, killer: &str) -> Result<String, String> {
    let project =
        crate::safety::paths::checked(project).map_err(|e| format!("Project path blocked: {e}"))?;
    if killer.contains("Missing .cursorignore") {
        let path = project.join(".cursorignore");
        if path.exists() {
            return Ok(".cursorignore already exists.".to_string());
        }
        fs::write(&path, "target/\nnode_modules/\ndist/\n").map_err(|e| e.to_string())?;
        return Ok(format!("Created {}", path.display()));
    }
    Err("This token killer has no one-click write action.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn detects_repeated_failing_lines_inside_three_minutes() {
        let dir = crate::datadir::test_tmp("quota");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("loop.jsonl");
        let mut file = fs::File::create(&path).expect("create");
        let now = Utc::now();
        for offset in 0..4 {
            let stamp = (now - ChronoDuration::seconds(offset * 20))
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            writeln!(
                file,
                "{{\"timestamp\":\"{stamp}\",\"type\":\"error\",\"is_error\":true,\"error\":\"cargo test failed\"}}"
            )
            .expect("write");
        }
        drop(file);
        let mut acc = ScanAcc {
            events: 0,
            tokens: 0,
            by_tool: HashMap::new(),
            loops: Vec::new(),
            loop_hits: HashMap::new(),
            first_seen: None,
            last_seen: None,
        };
        scan_jsonl_dir("Test", &dir, now, &mut acc);
        assert_eq!(acc.events, 4);
        assert!(!acc.loops.is_empty());
    }

    #[test]
    fn ignores_failing_lines_outside_three_minutes() {
        let dir = crate::datadir::test_tmp("quota-slow");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("slow.jsonl");
        let mut file = fs::File::create(&path).expect("create");
        let now = Utc::now();
        for offset in 0..4 {
            let stamp = (now - ChronoDuration::minutes(offset * 4))
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            writeln!(
                file,
                "{{\"timestamp\":\"{stamp}\",\"type\":\"error\",\"is_error\":true,\"error\":\"cargo test failed\"}}"
            )
            .expect("write");
        }
        drop(file);
        let mut acc = ScanAcc {
            events: 0,
            tokens: 0,
            by_tool: HashMap::new(),
            loops: Vec::new(),
            loop_hits: HashMap::new(),
            first_seen: None,
            last_seen: None,
        };
        scan_jsonl_dir("Test", &dir, now, &mut acc);
        assert!(acc.loops.is_empty());
    }

    #[test]
    fn reads_codex_and_claude_usage_fields() {
        let codex = serde_json::json!({
            "payload": { "info": { "total_token_usage": { "total_tokens": 42 } } }
        });
        assert_eq!(usage_tokens(&codex), Some(42));
        let claude = serde_json::json!({
            "message": { "usage": { "input_tokens": 10, "output_tokens": 5 } }
        });
        assert_eq!(usage_tokens(&claude), Some(15));
        let normal = serde_json::json!({ "type": "message", "text": "hello" });
        assert!(failed_tool_event(&normal, "{\"type\":\"message\"}").is_none());
    }

    #[test]
    fn notify_loops_records_one_alert_per_loop() {
        let root = crate::datadir::test_tmp("quota-notify");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("dir");
        crate::datadir::set_test_data_dir(Some(root.clone()));
        notify_loops(&["fixture loop".to_string()]);
        notify_loops(&["fixture loop".to_string()]);
        let stamp = fs::read_to_string(root.join("quota-alerts.json")).expect("stamp");
        assert_eq!(stamp.matches("fixture loop").count(), 1);
        crate::datadir::set_test_data_dir(None);
    }
}
