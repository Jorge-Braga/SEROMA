use rusqlite::{params, Connection, OptionalExtension};

use crate::shared::contracts::SessionState;
use crate::shared::error::AppResult;

const SESSION_KEY: &str = "ui_session_v1";

pub fn load_session(conn: &Connection) -> AppResult<SessionState> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM app_session WHERE key = ?1",
            params![SESSION_KEY],
            |row| row.get(0),
        )
        .optional()?;

    match raw {
        Some(json) => {
            let parsed: SessionState = serde_json::from_str(&json)?;
            Ok(parsed.sanitized())
        }
        None => Ok(SessionState::default()),
    }
}

pub fn save_session(conn: &Connection, state: &SessionState) -> AppResult<()> {
    let sanitized = state.clone().sanitized();
    let json = serde_json::to_string(&sanitized)?;
    conn.execute(
        "
        INSERT INTO app_session (key, value, updated_at)
        VALUES (?1, ?2, datetime('now'))
        ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at
        ",
        params![SESSION_KEY, json],
    )?;
    Ok(())
}
