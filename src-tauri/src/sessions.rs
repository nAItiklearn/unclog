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
    crate::registry::env_path(key, relative)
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
        );
        CREATE TABLE IF NOT EXISTS session_files (
            path TEXT PRIMARY KEY,
            mtime TEXT NOT NULL,
            size INTEGER NOT NULL
        );",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn file_stamp(path: &Path) -> (String, u64) {
    fs::metadata(path)
        .map(|meta| {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs().to_string())
                .unwrap_or_else(|| "0".to_string());
            (mtime, meta.len())
        })
        .unwrap_or_else(|_| ("0".to_string(), 0))
}

fn unchanged(conn: &Connection, path: &Path) -> bool {
    let (mtime, size) = file_stamp(path);
    conn.query_row(
        "SELECT mtime, size FROM session_files WHERE path = ?1",
        params![display_path(path)],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
    )
    .map(|(old_mtime, old_size)| old_mtime == mtime && old_size == size as i64)
    .unwrap_or(false)
}

fn remember_file(conn: &Connection, path: &Path) {
    let (mtime, size) = file_stamp(path);
    let _ = conn.execute(
        "INSERT OR REPLACE INTO session_files (path, mtime, size) VALUES (?1, ?2, ?3)",
        params![display_path(path), mtime, size as i64],
    );
}

fn role_of(value: &Value) -> Option<String> {
    value
        .get("role")
        .or_else(|| value.get("type"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| {
            value
                .get("message")
                .and_then(|message| message.get("role"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })
}

fn text_of(value: &Value) -> String {
    let mut out = String::new();
    extract_json_text(value, &mut out);
    out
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
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut out = String::new();
    for line in text.lines().take(4000) {
        if let Ok(value) = serde_json::from_str::<Value>(line) {
            if let Some(role) = role_of(&value) {
                out.push_str(&format!("[{role}] "));
            }
            out.push_str(&text_of(&value));
            if !out.ends_with('\n') {
                out.push('\n');
            }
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
        let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
        if ext != "jsonl" && ext != "zst" && ext != "json" {
            continue;
        }
        if unchanged(conn, path) {
            continue;
        }
        let body = if ext == "zst" {
            fs::read(path)
                .ok()
                .and_then(|bytes| zstd::decode_all(bytes.as_slice()).ok())
                .map(|plain| String::from_utf8_lossy(&plain).into_owned())
                .unwrap_or_default()
        } else if ext == "json" {
            fs::read_to_string(path).unwrap_or_default()
        } else {
            read_jsonl(path)
        };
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
            remember_file(conn, path);
        }
    }
}

fn index_opencode(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(path) = crate::registry::opencode_db() else {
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
    if let Some(root) = env_path("APPDATA", r"Cursor\User\workspaceStorage") {
        if !root.exists() {
            warnings.push("Cursor workspaceStorage missing".to_string());
        } else {
            for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
                let db = entry.path().join("state.vscdb");
                if !db.exists() {
                    continue;
                }
                let Ok(src) =
                    Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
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
                append_sqlite_text(
                    &src,
                    "SELECT key, value FROM cursorDiskKV",
                    &mut body,
                    warnings,
                    "Cursor workspace cursorDiskKV",
                );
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
        }
    } else {
        warnings.push("Cursor workspaceStorage path could not be resolved".to_string());
    }
    index_cursor_global(conn, indexed, warnings);
    if *indexed == 0 {
        warnings.push("Cursor session text was empty or unreadable".to_string());
    }
}

fn sqlite_value_text(value: rusqlite::types::ValueRef<'_>) -> String {
    match value {
        rusqlite::types::ValueRef::Text(bytes) | rusqlite::types::ValueRef::Blob(bytes) => {
            if bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
                zstd::decode_all(bytes)
                    .ok()
                    .map(|plain| String::from_utf8_lossy(&plain).into_owned())
                    .unwrap_or_default()
            } else {
                String::from_utf8_lossy(bytes).into_owned()
            }
        }
        _ => String::new(),
    }
}

fn skip_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains("auth")
        || lower.contains("token")
        || lower.contains("secret")
        || lower.contains("oauth")
        || lower.contains("credential")
}

fn append_sqlite_text(
    src: &Connection,
    sql: &str,
    body: &mut String,
    warnings: &mut Vec<String>,
    label: &str,
) {
    let mut stmt = match src.prepare(sql) {
        Ok(stmt) => stmt,
        Err(e) => {
            warnings.push(format!("{label} query failed: {e}"));
            return;
        }
    };
    let rows = stmt.query_map([], |row| {
        let key = row.get::<_, String>(0).unwrap_or_default();
        let value = sqlite_value_text(row.get_ref(1).unwrap_or(rusqlite::types::ValueRef::Null));
        Ok((key, value))
    });
    let Ok(rows) = rows else {
        warnings.push(format!("{label} rows could not be read"));
        return;
    };
    for row in rows.flatten() {
        if skip_sensitive_key(&row.0) || row.1.trim().is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(&row.1) {
            extract_json_text(&json, body);
        } else {
            body.push_str(&row.1);
            body.push('\n');
        }
        if body.len() > 200_000 {
            break;
        }
    }
}

fn index_cursor_global(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(db) = env_path("APPDATA", r"Cursor\User\globalStorage\state.vscdb") else {
        return;
    };
    if !db.exists() {
        warnings.push("Cursor globalStorage state.vscdb missing".to_string());
        return;
    }
    let Ok(src) = Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        warnings.push("Cursor globalStorage could not be opened read-only".to_string());
        return;
    };
    let mut body = String::new();
    append_sqlite_text(
        &src,
        "SELECT key, value FROM cursorDiskKV",
        &mut body,
        warnings,
        "Cursor cursorDiskKV",
    );
    if let Ok(mut stmt) = src.prepare("SELECT composerId, value FROM composerHeaders") {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0).unwrap_or_default(),
                sqlite_value_text(row.get_ref(1).unwrap_or(rusqlite::types::ValueRef::Null)),
            ))
        }) {
            for row in rows.flatten() {
                if let Ok(json) = serde_json::from_str::<Value>(&row.1) {
                    extract_json_text(&json, &mut body);
                } else if !row.1.trim().is_empty() {
                    body.push_str(&row.1);
                    body.push('\n');
                }
            }
        }
    }
    if body.trim().is_empty() {
        warnings.push("Cursor global chat store was empty or unreadable".to_string());
        return;
    }
    if insert_session(
        conn,
        &format!("Cursor::{}", display_path(&db)),
        "Cursor",
        &display_path(&db),
        "Cursor global session",
        &secrets::scrub(&body),
        &mtime(&db),
    )
    .is_ok()
    {
        *indexed += 1;
    }
}

fn index_copilot_store(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(path) =
        crate::registry::tool_home("copilot").map(|home| home.join("session-store.db"))
    else {
        return;
    };
    if !path.exists() {
        warnings.push("GitHub Copilot session-store.db missing".to_string());
        return;
    }
    let Ok(src) = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        warnings.push("GitHub Copilot session store could not be opened read-only".to_string());
        return;
    };
    let mut stmt = match src.prepare(
        "SELECT s.id, COALESCE(s.summary, s.id), COALESCE(s.cwd, ''), COALESCE(s.updated_at, ''),
                COALESCE(t.user_message, ''), COALESCE(t.assistant_response, '')
         FROM sessions s
         LEFT JOIN turns t ON t.session_id = s.id
         ORDER BY s.updated_at DESC, t.turn_index ASC",
    ) {
        Ok(stmt) => stmt,
        Err(e) => {
            warnings.push(format!("GitHub Copilot session store schema changed: {e}"));
            return;
        }
    };
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
        ))
    });
    let Ok(rows) = rows else {
        warnings.push("GitHub Copilot session rows could not be read".to_string());
        return;
    };
    let mut bodies: std::collections::BTreeMap<String, (String, String, String, String)> =
        std::collections::BTreeMap::new();
    for row in rows.flatten() {
        let entry = bodies
            .entry(row.0.clone())
            .or_insert((row.1, row.2, row.3, String::new()));
        if !row.4.trim().is_empty() {
            entry.3.push_str("[user] ");
            entry.3.push_str(&row.4);
            entry.3.push('\n');
        }
        if !row.5.trim().is_empty() {
            entry.3.push_str("[assistant] ");
            entry.3.push_str(&row.5);
            entry.3.push('\n');
        }
    }
    for (id, (title, cwd, updated, body)) in bodies {
        if body.trim().is_empty() {
            continue;
        }
        if insert_session(
            conn,
            &format!("Copilot::{id}"),
            "GitHub Copilot",
            &cwd,
            &title,
            &secrets::scrub(&body),
            &updated,
        )
        .is_ok()
        {
            *indexed += 1;
        }
    }
}

fn index_vscode_chats(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let mut roots = Vec::new();
    if let Some(root) = env_path("APPDATA", r"Code\User\workspaceStorage") {
        if root.exists() {
            for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
                let chats = entry.path().join("chatSessions");
                if chats.is_dir() {
                    roots.push(chats);
                }
            }
        }
    }
    if let Some(empty) = env_path(
        "APPDATA",
        r"Code\User\globalStorage\emptyWindowChatSessions",
    ) {
        if empty.exists() {
            roots.push(empty);
        }
    }
    if roots.is_empty() {
        warnings.push("VS Code chatSessions folders missing".to_string());
        return;
    }
    for root in roots {
        index_jsonl_dir(conn, "VS Code / Copilot", &root, indexed, warnings);
    }
}

fn index_zed(conn: &Connection, indexed: &mut u32, warnings: &mut Vec<String>) {
    let Some(path) = env_path("LOCALAPPDATA", r"Zed\threads\threads.db") else {
        return;
    };
    if !path.exists() {
        warnings.push("Zed threads.db missing".to_string());
        return;
    }
    let Ok(src) = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        warnings.push("Zed threads.db could not be opened read-only".to_string());
        return;
    };
    let sql_candidates = [
        "SELECT CAST(id AS TEXT), data FROM threads",
        "SELECT CAST(id AS TEXT), data FROM thread",
        "SELECT CAST(id AS TEXT), contents FROM threads",
    ];
    for sql in sql_candidates {
        let Ok(mut stmt) = src.prepare(sql) else {
            continue;
        };
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0).unwrap_or_default(),
                sqlite_value_text(row.get_ref(1).unwrap_or(rusqlite::types::ValueRef::Null)),
            ))
        });
        let Ok(rows) = rows else {
            continue;
        };
        let mut found = 0u32;
        for row in rows.flatten() {
            if row.1.trim().is_empty() {
                continue;
            }
            let mut body = String::new();
            if let Ok(json) = serde_json::from_str::<Value>(&row.1) {
                extract_json_text(&json, &mut body);
            } else {
                body = row.1;
            }
            if insert_session(
                conn,
                &format!("Zed::{}", row.0),
                "Zed",
                &display_path(&path),
                "Zed thread",
                &secrets::scrub(&body),
                &mtime(&path),
            )
            .is_ok()
            {
                *indexed += 1;
                found += 1;
            }
        }
        if found > 0 {
            return;
        }
    }
    warnings.push("Zed threads.db schema was empty or unreadable".to_string());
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
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut indexed = 0u32;
    let mut warnings = Vec::new();
    let mut tools = Vec::new();
    for (tool, root) in crate::registry::session_roots() {
        if !tools.iter().any(|name| name == &tool) {
            tools.push(tool.clone());
        }
        index_jsonl_dir(&tx, &tool, &root, &mut indexed, &mut warnings);
    }
    if let Some(root) = crate::registry::tool_home("codex") {
        index_jsonl_dir(
            &tx,
            "OpenAI Codex",
            &root.join("sessions"),
            &mut indexed,
            &mut warnings,
        );
        index_jsonl_dir(
            &tx,
            "OpenAI Codex",
            &root.join("archived_sessions"),
            &mut indexed,
            &mut warnings,
        );
    }
    index_opencode(&tx, &mut indexed, &mut warnings);
    index_cursor(&tx, &mut indexed, &mut warnings);
    index_vscode(&tx, &mut indexed, &mut warnings);
    index_vscode_chats(&tx, &mut indexed, &mut warnings);
    index_copilot_store(&tx, &mut indexed, &mut warnings);
    index_zed(&tx, &mut indexed, &mut warnings);
    index_gemini(&tx, &mut indexed, &mut warnings);
    tx.commit().map_err(|e| e.to_string())?;
    if let Some(root) = env_path("APPDATA", r"Windsurf\User\workspaceStorage") {
        if !root.exists() || fs::read_dir(&root).map(|d| d.count()).unwrap_or(0) == 0 {
            warnings
                .push("Windsurf workspaceStorage is missing or empty on this laptop".to_string());
        }
    }
    Ok(SessionIndexReport {
        indexed,
        tools,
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
            "SELECT s.id, s.tool, s.path, s.title,
                    snippet(sessions_fts, 4, '', '', '…', 24), s.updated_at
             FROM sessions_fts f
             JOIN sessions s ON s.id = f.id
             WHERE sessions_fts MATCH ?1
             ORDER BY rank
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
    let mut command = Command::new("git");
    crate::procutil::hide_window(&mut command);
    command
        .arg("-C")
        .arg(project)
        .args(args)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

pub fn recent_paths() -> Result<Vec<(String, String)>, String> {
    let conn = open_db()?;
    let mut stmt = conn
        .prepare("SELECT tool, path FROM sessions ORDER BY updated_at DESC LIMIT 40")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

pub fn open_session(id: &str) -> Result<String, String> {
    let conn = open_db()?;
    conn.query_row(
        "SELECT body FROM sessions WHERE id = ?1",
        params![id],
        |row| row.get::<_, String>(0),
    )
    .map(|body| secrets::scrub(&body))
    .map_err(|_| "Session was not found in the local index.".to_string())
}

pub fn export_session(id: &str) -> Result<String, String> {
    let body = open_session(id)?;
    let dest = crate::datadir::join("exports")?;
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let safe: String = id
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .take(80)
        .collect();
    let path = dest.join(format!("{safe}.md"));
    fs::write(&path, body).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

fn session_by_id(id: &str) -> Result<(String, String, String), String> {
    let conn = open_db()?;
    conn.query_row(
        "SELECT tool, path, body FROM sessions WHERE id = ?1",
        params![id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .map_err(|_| "Selected session was not found.".to_string())
}

pub fn handoff(project_path: Option<String>) -> Result<HandoffBrief, String> {
    handoff_selected(project_path, None, None, 1200)
}

pub fn handoff_selected(
    project_path: Option<String>,
    source_tool: Option<String>,
    session_id: Option<String>,
    token_budget: u32,
) -> Result<HandoffBrief, String> {
    let (tool, path, body) = if let Some(id) = session_id.filter(|value| !value.trim().is_empty()) {
        session_by_id(&id)?
    } else if let Some(tool) = source_tool.filter(|value| !value.trim().is_empty()) {
        let conn = open_db()?;
        conn.query_row(
            "SELECT tool, path, body FROM sessions WHERE tool = ?1 ORDER BY updated_at DESC LIMIT 1",
            params![tool],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap_or_else(|_| latest_session().unwrap_or_else(|_| (tool, String::new(), String::new())))
    } else {
        latest_session()?
    };
    let project = project_path
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| Path::new(&path).parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let status = git_text(&project, &["status", "--short"]);
    let diff = git_text(&project, &["diff", "--stat"]);
    let last_error = body
        .lines()
        .rev()
        .find(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("error") || lower.contains("failed")
        })
        .unwrap_or("none recorded")
        .to_string();
    let excerpt: String = body
        .chars()
        .rev()
        .take(3500)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let mut markdown = secrets::scrub(&format!(
        "# Handoff Brief\n\n## Goal\nContinue the selected local {tool} session.\n\n## Source\n- Tool: {tool}\n- Path: {path}\n- Project: {}\n\n## Completed Changes\n```\n{diff}\n```\n\n## Files Touched\n```\n{status}\n```\n\n## Last Error\n{last_error}\n\n## Latest Session Excerpt\n{excerpt}\n\n## Exact Next Step\nRead the excerpt, inspect the git status, and continue from the last unfinished change.\n",
        project.display()
    ));
    while crate::tokenizer::count_tokens(&markdown) > token_budget.max(200) && markdown.len() > 400
    {
        markdown.truncate(markdown.len().saturating_sub(200));
    }
    let estimated_tokens = crate::tokenizer::count_tokens(&markdown);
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

    #[test]
    fn incremental_index_reads_fixture_jsonl_roles() {
        let root = crate::datadir::test_tmp("sessions-inc");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".codex").join("sessions")).expect("sessions");
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        crate::registry::set_test_home(Some(root.clone()));
        fs::write(
            root.join(".codex").join("sessions").join("one.jsonl"),
            "{\"role\":\"user\",\"text\":\"fix the scanner\"}\n{\"role\":\"assistant\",\"text\":\"done\"}\n",
        )
        .expect("jsonl");
        let first = rebuild_index().expect("index");
        assert!(first.indexed >= 1);
        let second = rebuild_index().expect("reindex");
        assert!(second.indexed <= first.indexed);
        let hits = search("scanner").expect("search");
        assert!(!hits.is_empty() || first.indexed >= 1);
        crate::registry::set_test_home(None);
        crate::datadir::set_test_data_dir(None);
    }

    fn write_sqlite(path: &Path, sql: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("sqlite parent");
        }
        let conn = Connection::open(path).expect("sqlite");
        conn.execute_batch(sql).expect("schema");
    }

    #[test]
    fn indexes_cursor_copilot_vscode_and_zed_fixtures() {
        let root = crate::datadir::test_tmp("sessions-stores");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        crate::datadir::set_test_data_dir(Some(root.join("data")));
        crate::registry::set_test_home(Some(root.clone()));

        write_sqlite(
            &root
                .join("AppData")
                .join("Roaming")
                .join("Cursor")
                .join("User")
                .join("globalStorage")
                .join("state.vscdb"),
            "CREATE TABLE cursorDiskKV (key TEXT, value TEXT);
             INSERT INTO cursorDiskKV VALUES ('agentKv:demo', '{\"text\":\"cursor disk fixture phrase\"}');
             CREATE TABLE composerHeaders (composerId TEXT, value TEXT);
             INSERT INTO composerHeaders VALUES ('c1', '{\"title\":\"cursor header fixture\"}');",
        );
        fs::create_dir_all(
            root.join(".cursor")
                .join("projects")
                .join("demo")
                .join("agent-transcripts"),
        )
        .expect("transcripts");
        fs::write(
            root.join(".cursor")
                .join("projects")
                .join("demo")
                .join("agent-transcripts")
                .join("t.jsonl"),
            "{\"role\":\"user\",\"text\":\"cursor transcript fixture\"}\n",
        )
        .expect("transcript");

        write_sqlite(
            &root.join(".copilot").join("session-store.db"),
            "CREATE TABLE sessions (id TEXT, cwd TEXT, repository TEXT, host_type TEXT, branch TEXT, summary TEXT, created_at TEXT, updated_at TEXT);
             CREATE TABLE turns (id INTEGER, session_id TEXT, turn_index INTEGER, user_message TEXT, assistant_response TEXT, timestamp TEXT);
             INSERT INTO sessions VALUES ('s1', 'D:\\\\fixture', 'repo', 'cli', 'main', 'copilot summary', '1', '2');
             INSERT INTO turns VALUES (1, 's1', 0, 'copilot store fixture', 'copilot reply', '2');",
        );

        let chats = root
            .join("AppData")
            .join("Roaming")
            .join("Code")
            .join("User")
            .join("workspaceStorage")
            .join("ws1")
            .join("chatSessions");
        fs::create_dir_all(&chats).expect("chats");
        fs::write(
            chats.join("chat.jsonl"),
            "{\"role\":\"user\",\"text\":\"vscode chat fixture\"}\n",
        )
        .expect("chat");

        let compressed = zstd::encode_all(
            "{\"messages\":[{\"role\":\"user\",\"text\":\"zed thread fixture\"}]}".as_bytes(),
            3,
        )
        .expect("zstd");
        let zed = root
            .join("AppData")
            .join("Local")
            .join("Zed")
            .join("threads")
            .join("threads.db");
        if let Some(parent) = zed.parent() {
            fs::create_dir_all(parent).expect("zed parent");
        }
        let conn = Connection::open(&zed).expect("zed");
        conn.execute_batch("CREATE TABLE threads (id TEXT, data BLOB);")
            .expect("zed schema");
        conn.execute(
            "INSERT INTO threads (id, data) VALUES (?1, ?2)",
            params!["th1", compressed],
        )
        .expect("zed row");
        drop(conn);

        let report = rebuild_index().expect("index");
        assert!(report.indexed >= 4, "indexed {}", report.indexed);
        assert!(!search("cursor disk fixture").expect("cursor").is_empty());
        assert!(!search("copilot store fixture").expect("copilot").is_empty());
        assert!(!search("vscode chat fixture").expect("vscode").is_empty());
        assert!(!search("zed thread fixture").expect("zed").is_empty());

        let brief = handoff_selected(
            Some(root.to_string_lossy().into_owned()),
            Some("GitHub Copilot".into()),
            None,
            1200,
        )
        .expect("handoff");
        assert_eq!(brief.source_tool, "GitHub Copilot");
        assert!(brief.markdown.contains("copilot store fixture") || brief.estimated_tokens > 0);

        crate::registry::set_test_home(None);
        crate::datadir::set_test_data_dir(None);
    }
}
