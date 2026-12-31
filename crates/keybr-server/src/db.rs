use std::path::Path;
use std::sync::{Arc, Mutex};
use keybr_core::{LayoutId, ResultRecord, TextType, text_input::Sample};
use rusqlite::{params, Connection};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS profiles (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL DEFAULT 'Local Typist',
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                profile_id TEXT PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
                json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS results (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                layout TEXT NOT NULL,
                text_type TEXT NOT NULL,
                time_stamp_ms INTEGER NOT NULL,
                length INTEGER NOT NULL,
                time_ms INTEGER NOT NULL,
                errors INTEGER NOT NULL,
                histogram_json TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_results_profile_ts
                ON results(profile_id, time_stamp_ms);
            ",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn ensure_profile(&self, profile_id: &str, now_ms: u64) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO profiles (id, name, created_at) VALUES (?1, 'Local Typist', ?2)",
            params![profile_id, now_ms as i64],
        )?;
        Ok(())
    }

    pub fn get_settings(&self, profile_id: &str) -> Result<Option<Value>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT json FROM settings WHERE profile_id = ?1")?;
        let mut rows = stmt.query(params![profile_id])?;
        if let Some(row) = rows.next()? {
            let raw: String = row.get(0)?;
            Ok(Some(serde_json::from_str(&raw)?))
        } else {
            Ok(None)
        }
    }

    pub fn save_settings(&self, profile_id: &str, settings: &Value, now_ms: u64) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        let raw = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO settings (profile_id, json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(profile_id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
            params![profile_id, raw, now_ms as i64],
        )?;
        Ok(())
    }

    pub fn list_results(&self, profile_id: &str) -> Result<Vec<ResultRecord>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT layout, text_type, time_stamp_ms, length, time_ms, errors, histogram_json
             FROM results
             WHERE profile_id = ?1
             ORDER BY time_stamp_ms ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |row| {
            let layout_str: String = row.get(0)?;
            let text_type_str: String = row.get(1)?;
            let time_stamp_ms: i64 = row.get(2)?;
            let length: i64 = row.get(3)?;
            let time_ms: i64 = row.get(4)?;
            let errors: i64 = row.get(5)?;
            let hist_raw: String = row.get(6)?;
            Ok((
                layout_str,
                text_type_str,
                time_stamp_ms,
                length,
                time_ms,
                errors,
                hist_raw,
            ))
        })?;

        let mut out = Vec::new();
        for r in rows {
            let (layout_s, tt_s, ts, len, tm, err, hist_raw) = r?;
            let layout: LayoutId = serde_json::from_str(&format!("\"{}\"", layout_s))
                .unwrap_or(LayoutId::EnUs);
            let text_type: TextType = serde_json::from_str(&format!("\"{}\"", tt_s))
                .unwrap_or(TextType::Generated);
            let histogram: Vec<Sample> = serde_json::from_str(&hist_raw).unwrap_or_default();
            out.push(ResultRecord {
                layout,
                text_type,
                time_stamp_ms: ts.max(0) as u64,
                length: len.max(0) as usize,
                time_ms: tm.max(0) as u64,
                errors: err.max(0) as usize,
                histogram,
            });
        }
        Ok(out)
    }

    pub fn insert_results(&self, profile_id: &str, records: &[ResultRecord]) -> Result<usize, DbError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut inserted = 0usize;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO results (profile_id, layout, text_type, time_stamp_ms, length, time_ms, errors, histogram_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for rec in records {
                if !rec.validate() {
                    continue;
                }
                let layout_str = rec.layout.id_str();
                let tt_str = match rec.text_type {
                    TextType::Generated => "generated",
                    TextType::Natural => "natural",
                    TextType::Numbers => "numbers",
                };
                let hist_json = serde_json::to_string(&rec.histogram)?;
                stmt.execute(params![
                    profile_id,
                    layout_str,
                    tt_str,
                    rec.time_stamp_ms as i64,
                    rec.length as i64,
                    rec.time_ms as i64,
                    rec.errors as i64,
                    hist_json,
                ])?;
                inserted += 1;
            }
        }
        tx.commit()?;
        Ok(inserted)
    }

    pub fn clear_results(&self, profile_id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM results WHERE profile_id = ?1", params![profile_id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_persists_profiles_settings_and_results() {
        let tmp = std::env::temp_dir().join(format!("keybr_test_{}.db", uuid::Uuid::new_v4()));
        let db = Database::open(&tmp).unwrap();
        let pid = "test-profile-1";
        db.ensure_profile(pid, 1_700_000_000_000).unwrap();

        let cfg = serde_json::json!({ "target_speed_cpm": 225, "layout": "en-us" });
        db.save_settings(pid, &cfg, 1_700_000_000_100).unwrap();
        assert_eq!(db.get_settings(pid).unwrap(), Some(cfg));

        let valid = ResultRecord {
            layout: LayoutId::EnUs,
            text_type: TextType::Generated,
            time_stamp_ms: 1_700_000_001_000,
            length: 120,
            time_ms: 25_000,
            errors: 2,
            histogram: vec![
                Sample { code_point: 'e' as u32, hit_count: 20, miss_count: 0, time_to_type: 200 },
                Sample { code_point: 'n' as u32, hit_count: 15, miss_count: 1, time_to_type: 220 },
                Sample { code_point: 't' as u32, hit_count: 18, miss_count: 1, time_to_type: 210 },
            ],
        };
        assert_eq!(db.insert_results(pid, &[valid]).unwrap(), 1);
        let listed = db.list_results(pid).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].length, 120);

        db.clear_results(pid).unwrap();
        assert!(db.list_results(pid).unwrap().is_empty());

        drop(db);
        let _ = std::fs::remove_file(tmp);
    }
}
