use crate::secrets;
use crate::types::{HandoffBrief, SessionHit, SessionIndexReport};
use chrono::Utc;
use rusqlite::{params, Connection};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string()
}

fn env_path(key: &str, relative: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os(key)?).join(relative))
}

fn open_db() -> Result<Connection, String> {
    let path = crate::datadir::sessions_db()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let conn = Connection::open(&path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sessions (
            id TEXT PRIMARY KEY,
            tool TEXT NOT NULL,
            path TEXT NOT NULL,
            title TEXT NOT NULL,
            body TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(
            id, tool, path, title, body
        );",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn mtime(path: &Path) -> String {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|| "0".to_string())
}

fn extract_json_text(value: &Value, out: &mut String) {
    match value {
        Value::String(text) => {
            if text.len() > 8 && !text.starts_with("data:") {
                out.push_str(text);
                out.push('\n');
            }
        }
        Value::Array(items) => {
            for item in items {
                extract_json_text(item, out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                if matches!(
                    key.as_str(),
                    "encrypted_content" | "signature" | "apiKey" | "authorization"
                ) {
                    continue;
                }
                extract_json_text(item, out);
            }
        }
        _ => {}
    }
}

fn read_jsonl(path: &Path) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return String::new();
    };
    let mut out = String::new();
    for line in text.lines().take(4000) {
        if let Ok(value) = serde_json::from_str::<Value>(line) {
            extract_json_text(&value, &mut out);
        }
        if out.len() > 200_000 {
            break;
        }
    }
    secrets::scrub(&out)
}

fn insert_session(
    conn: &Connection,
    id: &str,
    tool: &str,
    path: &str,
    title: &str,
    body: &str,
    updated_at: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO sessions (id, tool, path, title, body, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, tool, path, secrets::scrub(title), body, updated_at],
    )
    .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM sessions_fts WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO sessions_fts (id, tool, path, title, body) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, tool, path, secrets::scrub(title), body],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn index_jsonl_dir(
    conn: &Connection,
    tool: &str,
    root: &Path,
    indexed: &mut u32,
    warnings: &mut Vec<String>,
) {
    if !root.exists() {
        warnings.push(format!("{tool} sessions missing: {}", display_path(root)));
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
        let body = read_jsonl(path);
        if body.trim().is_empty() {
            continue;
        }
        let id = format!("{tool}::{}", display_path(path));
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("session")
            .to_string();
        if let Err(warning) = insert_session(
            conn,
            &id,
            tool,
            &display_path(path),
            &title,
            &body,
            &mtime(path),
        ) {
            warnings.push(warning);
        } else {
            *indexed += 1;
        }
    }
}

fn index_opencode(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(path) = env_path("USERPROFILE", r".local\share\opencode\opencode.db") else {
        return;
    };
    if !path.exists() {
        warnings.push("OpenCode database missing".to_string());
        return;
    }
    let Ok(src) = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        warnings.push("OpenCode database could not be opened read-only".to_string());
        return;
    };
    let mut stmt = match src.prepare(
        "SELECT s.id, COALESCE(s.title, s.slug, s.id), COALESCE(s.directory, ''), COALESCE(m.data, '')
         FROM session_v2 s
         LEFT JOIN session_message m ON m.session_id = s.id
         ORDER BY s.time_updated DESC",
    ) {
        Ok(stmt) => stmt,
        Err(e) => {
            warnings.push(format!("OpenCode schema changed: {e}"));
            return;
        }
    };
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    });
    let Ok(rows) = rows else {
        warnings.push("OpenCode session rows could not be read".to_string());
        return;
    };
    let mut bodies: std::collections::BTreeMap<String, (String, String, String)> =
        std::collections::BTreeMap::new();
    for row in rows.flatten() {
        let entry = bodies
            .entry(row.0.clone())
            .or_insert((row.1, row.2, String::new()));
        if let Ok(value) = serde_json::from_str::<Value>(&row.3) {
            extract_json_text(&value, &mut entry.2);
        } else {
            entry.2.push_str(&row.3);
            entry.2.push('\n');
        }
    }
    for (id, (title, directory, body)) in bodies {
        let scrubbed = secrets::scrub(&body);
        if insert_session(
            conn,
            &format!("OpenCode::{id}"),
            "OpenCode",
            &directory,
            &title,
            &scrubbed,
            "0",
        )
        .is_ok()
        {
            *indexed += 1;
        }
    }
}

fn index_cursor(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(root) = env_path("APPDATA", r"Cursor\User\workspaceStorage") else {
        return;
    };
    if !root.exists() {
        warnings.push("Cursor workspaceStorage missing".to_string());
        return;
    }
    for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
        let db = entry.path().join("state.vscdb");
        if !db.exists() {
            continue;
        }
        let Ok(src) = Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        else {
            continue;
        };
        let mut body = String::new();
        for key in [
            "composer.composerData",
            "aiService.prompts",
            "aiService.generations",
        ] {
            if let Ok(value) = src.query_row(
                "SELECT value FROM ItemTable WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            ) {
                if let Ok(json) = serde_json::from_str::<Value>(&value) {
                    extract_json_text(&json, &mut body);
                } else {
                    body.push_str(&value);
                }
            }
        }
        if body.trim().is_empty() {
            continue;
        }
        let id = format!("Cursor::{}", display_path(&db));
        if insert_session(
            conn,
            &id,
            "Cursor",
            &display_path(&db),
            "Cursor workspace session",
            &secrets::scrub(&body),
            &mtime(&db),
        )
        .is_ok()
        {
            *indexed += 1;
        }
    }
    if *indexed == 0 {
        warnings.push("Cursor session text was empty or unreadable".to_string());
    }
}

fn index_vscode(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(root) = env_path("APPDATA", r"Code\User\workspaceStorage") else {
        return;
    };
    if !root.exists() {
        warnings.push("VS Code workspaceStorage missing".to_string());
        return;
    }
    let before = *indexed;
    for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
        let db = entry.path().join("state.vscdb");
        if !db.exists() {
            continue;
        }
        let Ok(src) = Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        else {
            continue;
        };
        let mut body = String::new();
        for key in [
            "interactive.sessions",
            "memento/interactive-session",
            "workbench.panel.chat",
            "chat.ChatSessionStore.index",
        ] {
            if let Ok(value) = src.query_row(
                "SELECT value FROM ItemTable WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            ) {
                if let Ok(json) = serde_json::from_str::<Value>(&value) {
                    extract_json_text(&json, &mut body);
                } else {
                    body.push_str(&value);
                }
            }
        }
        if body.trim().is_empty() {
            continue;
        }
        let id = format!("VSCode::{}", display_path(&db));
        if insert_session(
            conn,
            &id,
            "VS Code / Copilot",
            &display_path(&db),
            "VS Code workspace session",
            &secrets::scrub(&body),
            &mtime(&db),
        )
        .is_ok()
        {
            *indexed += 1;
        }
    }
    if *indexed == before {
        warnings.push("VS Code session text was empty or unreadable".to_string());
    }
}

fn index_gemini(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(path) = env_path(
        "USERPROFILE",
        r".gemini\antigravity\conversation_summaries.db",
    ) else {
        return;
    };
    if !path.exists() {
        warnings
            .push("Gemini CLI tmp chats missing; Antigravity summaries also missing".to_string());
        return;
    }
    let Ok(src) = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        warnings.push("Antigravity summaries could not be opened".to_string());
        return;
    };
    let mut stmt = match src.prepare(
        "SELECT conversation_id, COALESCE(title, conversation_id), COALESCE(preview, ''), COALESCE(last_modified_time, '')
         FROM conversation_summaries",
    ) {
        Ok(stmt) => stmt,
        Err(e) => {
            warnings.push(format!("Antigravity summary schema changed: {e}"));
            return;
        }
    };
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    });
    if let Ok(rows) = rows {
        for row in rows.flatten() {
            if insert_session(
                conn,
                &format!("Gemini::{}", row.0),
                "Gemini CLI / Antigravity",
                &display_path(&path),
                &row.1,
                &secrets::scrub(&row.2),
                &row.3,
            )
            .is_ok()
            {
                *indexed += 1;
            }
        }
    }
}

pub fn rebuild_index() -> Result<SessionIndexReport, String> {
    let conn = open_db()?;
    conn.execute_batch("DELETE FROM sessions; DELETE FROM sessions_fts;")
        .map_err(|e| e.to_string())?;
    let mut indexed = 0u32;
    let mut warnings = Vec::new();
    if let Some(root) = env_path("USERPROFILE", r".codex\sessions") {
        index_jsonl_dir(&conn, "OpenAI Codex", &root, &mut indexed, &mut warnings);
    }
    if let Some(root) = env_path("USERPROFILE", r".claude\projects") {
        index_jsonl_dir(&conn, "Claude Code", &root, &mut indexed, &mut warnings);
    }
    index_opencode(&conn, &mut indexed, &mut warnings);
    index_cursor(&conn, &mut indexed, &mut warnings);
    index_vscode(&conn, &mut indexed, &mut warnings);
    index_gemini(&conn, &mut indexed, &mut warnings);
    if let Some(root) = env_path("APPDATA", r"Windsurf\User\workspaceStorage") {
        if !root.exists() || fs::read_dir(&root).map(|d| d.count()).unwrap_or(0) == 0 {
            warnings
                .push("Windsurf workspaceStorage is missing or empty on this laptop".to_string());
        }
    }
    Ok(SessionIndexReport {
        indexed,
        tools: vec![
            "OpenAI Codex".into(),
            "Claude Code".into(),
            "OpenCode".into(),
            "Cursor".into(),
            "VS Code / Copilot".into(),
            "Gemini CLI / Antigravity".into(),
        ],
        warnings,
        db_path: crate::datadir::sessions_db()?
            .to_string_lossy()
            .into_owned(),
        indexed_at: Utc::now().to_rfc3339(),
    })
}

pub fn search(query: &str) -> Result<Vec<SessionHit>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let conn = open_db()?;
    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.tool, s.path, s.title, substr(s.body, 1, 240), s.updated_at
             FROM sessions_fts f
             JOIN sessions s ON s.id = f.id
             WHERE sessions_fts MATCH ?1
             LIMIT 40",
        )
        .map_err(|e| e.to_string())?;
    let fts_query = format!("\"{}\"", query.replace('"', " "));
    let rows = stmt
        .query_map(params![fts_query], |row| {
            Ok(SessionHit {
                id: row.get(0)?,
                tool: row.get(1)?,
                path: row.get(2)?,
                title: row.get(3)?,
                snippet: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

fn latest_session() -> Result<(String, String, String), String> {
    let conn = open_db()?;
    conn.query_row(
        "SELECT tool, path, body FROM sessions ORDER BY updated_at DESC LIMIT 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .map_err(|_| "No indexed sessions yet. Rebuild the local session index first.".to_string())
}

fn git_text(project: &Path, args: &[&str]) -> String {
    Command::new("git")
        .arg("-C")
        .arg(project)
        .args(args)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

pub fn handoff(project_path: Option<String>) -> Result<HandoffBrief, String> {
    let (tool, path, body) = latest_session()?;
    let project = project_path
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let status = git_text(&project, &["status", "--short"]);
    let diff = git_text(&project, &["diff", "--stat"]);
    let excerpt: String = body.chars().take(3500).collect();
    let markdown = secrets::scrub(&format!(
        "# Handoff Brief\n\n## Goal\nContinue the latest local {tool} session.\n\n## Source\n- Tool: {tool}\n- Path: {path}\n\n## Completed Changes\n```\n{diff}\n```\n\n## Files Touched\n```\n{status}\n```\n\n## Latest Session Excerpt\n{excerpt}\n\n## Exact Next Step\nRead the excerpt, inspect the git status, and continue from the last unfinished change.\n"
    ));
    let estimated_tokens = (markdown.chars().count() as u32).div_ceil(4);
    Ok(HandoffBrief {
        source_tool: tool,
        source_path: path,
        markdown,
        estimated_tokens,
        generated_at: Utc::now().to_rfc3339(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_text_skips_encrypted_payloads() {
        let value = serde_json::json!({
            "payload": {
                "encrypted_content": "secret-bytes",
                "text": "fix the scanner lock"
            }
        });
        let mut out = String::new();
        extract_json_text(&value, &mut out);
        assert!(out.contains("fix the scanner lock"));
        assert!(!out.contains("secret-bytes"));
    }
}
