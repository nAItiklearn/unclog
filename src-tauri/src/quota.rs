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
    Some(PathBuf::from(std::env::var_os(key)?).join(relative))
}

fn estimate_tokens(text: &str) -> u32 {
    (text.chars().count() as u32).div_ceil(4)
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
            acc.add(tool, estimate_tokens(line));
            if let (Some(when), Some(signature)) = (stamp, error_signature(line)) {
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

fn scan_opencode(now: DateTime<Utc>, acc: &mut ScanAcc, warnings: &mut Vec<String>) {
    let Some(path) = env_path("USERPROFILE", r".local\share\opencode\opencode.db") else {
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
        acc.add("OpenCode", estimate_tokens(&row.1));
        if let Some(when) = DateTime::<Utc>::from_timestamp_millis(row.0) {
            if let Some(signature) = error_signature(&row.1) {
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
    };
    let mut warnings = Vec::new();

    if let Some(root) = env_path("USERPROFILE", r".codex\sessions") {
        if !root.exists() {
            warnings.push("Codex sessions folder missing".to_string());
        }
        scan_jsonl_dir("OpenAI Codex", &root, now, &mut acc);
    }
    if let Some(root) = env_path("USERPROFILE", r".claude\projects") {
        if !root.exists() {
            warnings.push("Claude Code projects folder missing".to_string());
        }
        scan_jsonl_dir("Claude Code", &root, now, &mut acc);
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

    let hottest_tool = acc
        .by_tool
        .into_iter()
        .max_by_key(|(_, value)| *value)
        .map(|(tool, _)| tool)
        .unwrap_or_else(|| "none".to_string());

    let project = project_path
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\unclog"));

    Ok(QuotaBurnReport {
        window_hours: 5,
        events: acc.events,
        estimated_tokens: acc.tokens,
        hottest_tool,
        loop_alerts: acc.loops,
        token_killers: token_killers(&project),
        warnings,
        scanned_at: now.to_rfc3339(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn detects_repeated_failing_lines_inside_three_minutes() {
        let dir = PathBuf::from(r"D:\unclog\.test-tmp\quota");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("loop.jsonl");
        let mut file = fs::File::create(&path).expect("create");
        let now = Utc::now();
        for offset in 0..4 {
            let stamp = (now - ChronoDuration::seconds(offset * 20))
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            writeln!(
                file,
                "{{\"timestamp\":\"{stamp}\",\"error\":\"cargo test failed\"}}"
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
        };
        scan_jsonl_dir("Test", &dir, now, &mut acc);
        assert_eq!(acc.events, 4);
        assert!(!acc.loops.is_empty());
    }

    #[test]
    fn ignores_failing_lines_outside_three_minutes() {
        let dir = PathBuf::from(r"D:\unclog\.test-tmp\quota-slow");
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
                "{{\"timestamp\":\"{stamp}\",\"error\":\"cargo test failed\"}}"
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
        };
        scan_jsonl_dir("Test", &dir, now, &mut acc);
        assert!(acc.loops.is_empty());
    }
}
