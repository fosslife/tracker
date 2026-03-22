use std::path::Path;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::models::{ActiveTimer, Entry};

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS entries (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            task       TEXT NOT NULL,
            hours      REAL NOT NULL,
            rate       REAL NOT NULL,
            note       TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE TABLE IF NOT EXISTS active_timers (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            task       TEXT NOT NULL,
            rate       REAL NOT NULL,
            note       TEXT,
            started_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );",
    )?;
    Ok(conn)
}

pub fn add_entry(
    conn: &Connection,
    task: &str,
    hours: f64,
    rate: f64,
    note: Option<&str>,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO entries (task, hours, rate, note) VALUES (?1, ?2, ?3, ?4)",
        params![task, hours, rate, note],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list_entries(conn: &Connection, task_filter: Option<&str>) -> Result<Vec<Entry>> {
    let base = "SELECT id, task, hours, rate, note, created_at FROM entries";

    let (sql, filter_param);
    match task_filter {
        Some(task) => {
            sql = format!("{base} WHERE task LIKE ?1 ORDER BY created_at DESC");
            filter_param = Some(format!("%{task}%"));
        }
        None => {
            sql = format!("{base} ORDER BY created_at DESC");
            filter_param = None;
        }
    };

    let mut stmt = conn.prepare(&sql)?;

    let map_row = |row: &rusqlite::Row| -> rusqlite::Result<Entry> {
        Ok(Entry {
            id: row.get(0)?,
            task: row.get(1)?,
            hours: row.get(2)?,
            rate: row.get(3)?,
            note: row.get(4)?,
            created_at: row.get(5)?,
        })
    };

    let entries: Vec<Entry> = match &filter_param {
        Some(p) => stmt.query_map(params![p], map_row),
        None => stmt.query_map([], map_row),
    }?
    .filter_map(|r| r.ok())
    .collect();

    Ok(entries)
}

pub fn delete_entry(conn: &Connection, id: i64) -> Result<bool> {
    let affected = conn.execute("DELETE FROM entries WHERE id = ?1", [id])?;
    Ok(affected > 0)
}

pub struct TaskSummary {
    pub task: String,
    pub total_hours: f64,
    pub avg_rate: f64,
    pub total_earned: f64,
    pub entry_count: i64,
}

pub fn get_summary(conn: &Connection) -> Result<Vec<TaskSummary>> {
    let mut stmt = conn.prepare(
        "SELECT task, SUM(hours), AVG(rate), SUM(hours * rate), COUNT(*)
         FROM entries GROUP BY task ORDER BY SUM(hours * rate) DESC",
    )?;

    let summaries = stmt
        .query_map([], |row| {
            Ok(TaskSummary {
                task: row.get(0)?,
                total_hours: row.get(1)?,
                avg_rate: row.get(2)?,
                total_earned: row.get(3)?,
                entry_count: row.get(4)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(summaries)
}

pub fn start_timer(conn: &Connection, task: &str, rate: f64, note: Option<&str>) -> Result<i64> {
    conn.execute(
        "INSERT INTO active_timers (task, rate, note) VALUES (?1, ?2, ?3)",
        params![task, rate, note],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn get_active_timer(conn: &Connection) -> Result<Option<ActiveTimer>> {
    conn.query_row(
        "SELECT id, task, rate, note, started_at FROM active_timers ORDER BY started_at DESC LIMIT 1",
        [],
        |row| {
            Ok(ActiveTimer {
                id: row.get(0)?,
                task: row.get(1)?,
                rate: row.get(2)?,
                note: row.get(3)?,
                started_at: row.get(4)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

pub fn stop_timer(conn: &Connection, timer_id: i64) -> Result<Option<i64>> {
    let timer: Option<ActiveTimer> = conn
        .query_row(
            "SELECT id, task, rate, note, started_at FROM active_timers WHERE id = ?1",
            [timer_id],
            |row| {
                Ok(ActiveTimer {
                    id: row.get(0)?,
                    task: row.get(1)?,
                    rate: row.get(2)?,
                    note: row.get(3)?,
                    started_at: row.get(4)?,
                })
            },
        )
        .optional()?;

    let Some(t) = timer else {
        return Ok(None);
    };

    let start = chrono::NaiveDateTime::parse_from_str(&t.started_at, "%Y-%m-%d %H:%M:%S")?;
    let now = chrono::Local::now().naive_local();
    let hours = (now - start).num_seconds() as f64 / 3600.0;
    let hours = (hours * 100.0).round() / 100.0;

    let entry_id = add_entry(conn, &t.task, hours, t.rate, t.note.as_deref())?;
    conn.execute("DELETE FROM active_timers WHERE id = ?1", [timer_id])?;
    Ok(Some(entry_id))
}
