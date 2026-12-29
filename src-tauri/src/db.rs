//! What the app remembers, in one SQLite file: settings, forms and their submissions (so work
//! goes on without internet), reports with their Excel templates, and the files made.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::kobo::form::FormSchema;
use crate::report::model::Design;

pub struct Db(Connection);

const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
    CREATE TABLE forms (
        uid TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        owner TEXT NOT NULL,
        submissions INTEGER NOT NULL,
        last_submission TEXT,
        active INTEGER NOT NULL,
        -- Gone from the account's list, but kept while a report uses it.
        listed INTEGER NOT NULL DEFAULT 1,
        schema TEXT,
        synced_at TEXT
    );
    CREATE TABLE submissions (
        form_uid TEXT NOT NULL REFERENCES forms (uid) ON DELETE CASCADE,
        id INTEGER NOT NULL,
        data TEXT NOT NULL,
        PRIMARY KEY (form_uid, id)
    ) WITHOUT ROWID;
    CREATE TABLE reports (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        form_uid TEXT NOT NULL REFERENCES forms (uid),
        template_name TEXT NOT NULL,
        template BLOB NOT NULL,
        design TEXT NOT NULL,
        schedule TEXT NOT NULL,
        created_at TEXT NOT NULL,
        -- When the schedule last had its turn, and what the data looked like in the last file.
        checked_at TEXT,
        data_mark TEXT
    );
    CREATE TABLE files (
        id INTEGER PRIMARY KEY,
        report_id INTEGER REFERENCES reports (id) ON DELETE SET NULL,
        report_name TEXT NOT NULL,
        path TEXT NOT NULL,
        submissions INTEGER NOT NULL,
        automatic INTEGER NOT NULL,
        created_at TEXT NOT NULL
    );
    CREATE INDEX files_by_report ON files (report_id, id DESC);
",
    "
    -- Answers corrected on this computer. Not tied to a submission's row, which every download
    -- replaces. A key of '' says that the whole submission is left out.
    CREATE TABLE corrections (
        form_uid TEXT NOT NULL REFERENCES forms (uid) ON DELETE CASCADE,
        submission INTEGER NOT NULL,
        key TEXT NOT NULL,
        value TEXT NOT NULL,
        -- What KoboToolbox had at the time.
        was TEXT NOT NULL,
        created_at TEXT NOT NULL,
        PRIMARY KEY (form_uid, submission, key)
    ) WITHOUT ROWID;
    -- Odd answers someone looked at and called fine (report/check.rs).
    CREATE TABLE accepted (
        form_uid TEXT NOT NULL REFERENCES forms (uid) ON DELETE CASCADE,
        mark TEXT NOT NULL,
        PRIMARY KEY (form_uid, mark)
    ) WITHOUT ROWID;
    CREATE TABLE photos (
        id TEXT PRIMARY KEY,
        form_uid TEXT NOT NULL REFERENCES forms (uid) ON DELETE CASCADE,
        data BLOB NOT NULL
    );
",
    "
    -- What the office knows about a submission, by the name of the blank it goes into. Written once
    -- for all documents about it.
    CREATE TABLE facts (
        form_uid TEXT NOT NULL REFERENCES forms (uid) ON DELETE CASCADE,
        submission INTEGER NOT NULL,
        name TEXT NOT NULL,
        value TEXT NOT NULL,
        written_at TEXT NOT NULL,
        PRIMARY KEY (form_uid, submission, name)
    ) WITHOUT ROWID;
    -- For a file about one submission: which one.
    ALTER TABLE files ADD COLUMN form_uid TEXT;
    ALTER TABLE files ADD COLUMN submission INTEGER;
    CREATE INDEX files_by_submission ON files (form_uid, submission);
",
];

/// The key of a correction that leaves its whole submission out.
pub const LEFT_OUT: &str = "";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Correction {
    pub submission: i64,
    pub key: String,
    /// As KoboToolbox would have it; empty for no answer.
    pub value: String,
    pub was: String,
    pub created_at: String,
}

/// Something the office wrote about a submission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub submission: i64,
    /// The id of the blank it goes into.
    pub name: String,
    pub value: String,
    pub written_at: String,
}

#[derive(Debug, Clone)]
pub struct FormRow {
    pub uid: String,
    pub name: String,
    pub owner: String,
    pub submissions: u32,
    pub last_submission: Option<String>,
    pub active: bool,
    pub synced_at: Option<String>,
}

pub struct ReportRow {
    pub id: i64,
    pub name: String,
    pub form_uid: String,
    pub form_name: String,
    pub template_name: String,
    pub design: Design,
    pub schedule: String,
    pub created_at: String,
    pub checked_at: Option<String>,
    pub data_mark: Option<String>,
    pub last_file_at: Option<String>,
}

pub struct FileRow {
    pub id: i64,
    pub report_id: Option<i64>,
    pub report_name: String,
    pub path: String,
    pub submissions: u32,
    pub automatic: bool,
    pub created_at: String,
    /// The one submission it is about.
    pub submission: Option<i64>,
}

const FILE: &str = "SELECT id, report_id, report_name, path, submissions, automatic, created_at, submission FROM files";

const REPORT: &str = "SELECT r.id, r.name, r.form_uid, f.name, r.template_name, r.design, r.schedule, r.created_at,
    r.checked_at, r.data_mark, (SELECT max(created_at) FROM files WHERE report_id = r.id)
    FROM reports r JOIN forms f ON f.uid = r.form_uid";

fn report_row(r: &rusqlite::Row) -> rusqlite::Result<ReportRow> {
    let design: String = r.get(5)?;
    Ok(ReportRow {
        id: r.get(0)?,
        name: r.get(1)?,
        form_uid: r.get(2)?,
        form_name: r.get(3)?,
        template_name: r.get(4)?,
        design: serde_json::from_str(&design)
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(e)))?,
        schedule: r.get(6)?,
        created_at: r.get(7)?,
        checked_at: r.get(8)?,
        data_mark: r.get(9)?,
        last_file_at: r.get(10)?,
    })
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        // Removed answers are personal data: do not leave them in the file's free space.
        conn.pragma_update(None, "secure_delete", true)?;
        let version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let version = version as usize;
        if version > MIGRATIONS.len() {
            return Err(Error::msg(
                "The saved data was made by a newer version of this app. Update the app to open it.",
            ));
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i as u32 + 1)?;
            tx.commit()?;
        }
        Ok(Self(conn))
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.0.query_row("SELECT value FROM settings WHERE key = ?", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.0.execute("INSERT OR REPLACE INTO settings VALUES (?, ?)", [key, v])?,
            None => self.0.execute("DELETE FROM settings WHERE key = ?", [key])?,
        };
        Ok(())
    }

    // ---- forms ----

    /// Replaces the list of forms; what is saved of each form stays.
    pub fn save_forms(&mut self, forms: &[FormRow]) -> Result<()> {
        let tx = self.0.transaction()?;
        tx.execute("UPDATE forms SET listed = 0", [])?;
        for f in forms {
            tx.execute(
                "INSERT INTO forms (uid, name, owner, submissions, last_submission, active) VALUES (?, ?, ?, ?, ?, ?)
                 ON CONFLICT (uid) DO UPDATE SET name = excluded.name, owner = excluded.owner, listed = 1,
                 submissions = excluded.submissions, last_submission = excluded.last_submission, active = excluded.active",
                params![f.uid, f.name, f.owner, f.submissions, f.last_submission, f.active],
            )?;
        }
        tx.execute(
            "DELETE FROM forms WHERE listed = 0 AND uid NOT IN (SELECT form_uid FROM reports)
             AND uid NOT IN (SELECT form_uid FROM corrections) AND uid NOT IN (SELECT form_uid FROM facts)",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn forms(&self) -> Result<Vec<FormRow>> {
        let mut q = self.0.prepare(
            "SELECT uid, name, owner, submissions, last_submission, active, synced_at FROM forms WHERE listed
             ORDER BY active DESC, coalesce(last_submission, '') DESC, name",
        )?;
        Ok(q.query_map([], form_row)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn form(&self, uid: &str) -> Result<Option<FormRow>> {
        Ok(self
            .0
            .query_row(
                "SELECT uid, name, owner, submissions, last_submission, active, synced_at FROM forms WHERE uid = ?",
                [uid],
                form_row,
            )
            .optional()?)
    }

    pub fn schema(&self, uid: &str) -> Result<Option<FormSchema>> {
        let text: Option<Option<String>> =
            self.0.query_row("SELECT schema FROM forms WHERE uid = ?", [uid], |r| r.get(0)).optional()?;
        Ok(text.flatten().map(|t| serde_json::from_str(&t)).transpose()?)
    }

    /// Saves a form with all of its submissions, in place of what was saved before.
    pub fn save_submissions(&mut self, form: &FormRow, schema: &FormSchema, rows: &[Value], at: &str) -> Result<()> {
        let tx = self.0.transaction()?;
        tx.execute(
            "INSERT INTO forms (uid, name, owner, submissions, last_submission, active, schema, synced_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (uid) DO UPDATE SET name = ?2, owner = ?3, submissions = ?4, last_submission = ?5, active = ?6,
             schema = ?7, synced_at = ?8",
            params![
                form.uid,
                form.name,
                form.owner,
                rows.len() as u32,
                form.last_submission,
                form.active,
                serde_json::to_string(schema)?,
                at
            ],
        )?;
        tx.execute("DELETE FROM submissions WHERE form_uid = ?", [&form.uid])?;
        {
            let mut insert = tx.prepare("INSERT OR REPLACE INTO submissions VALUES (?, ?, ?)")?;
            for (i, row) in rows.iter().enumerate() {
                insert.execute(params![form.uid, row["_id"].as_i64().unwrap_or(-(i as i64) - 1), row.to_string()])?;
            }
            // Photos of submissions that were deleted there go here as well.
            let ids: HashSet<&str> = rows
                .iter()
                .filter_map(|r| r["_attachments"].as_array())
                .flatten()
                .filter_map(|a| a["uid"].as_str())
                .collect();
            let mut kept = tx.prepare("SELECT id FROM photos WHERE form_uid = ?")?;
            let kept = kept.query_map([&form.uid], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
            for id in kept.iter().filter(|id| !ids.contains(id.as_str())) {
                tx.execute("DELETE FROM photos WHERE id = ?", [id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn submissions(&self, uid: &str) -> Result<Vec<Value>> {
        let mut q = self.0.prepare("SELECT data FROM submissions WHERE form_uid = ? ORDER BY id")?;
        let texts = q.query_map([uid], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        texts.iter().map(|t| Ok(serde_json::from_str(t)?)).collect()
    }

    // ---- corrections, checks and photos ----

    pub fn corrections(&self, uid: &str) -> Result<Vec<Correction>> {
        let mut q = self.0.prepare(
            "SELECT submission, key, value, was, created_at FROM corrections WHERE form_uid = ? ORDER BY submission, key",
        )?;
        let row = |r: &rusqlite::Row| {
            Ok(Correction {
                submission: r.get(0)?,
                key: r.get(1)?,
                value: r.get(2)?,
                was: r.get(3)?,
                created_at: r.get(4)?,
            })
        };
        Ok(q.query_map([uid], row)?.collect::<rusqlite::Result<_>>()?)
    }

    /// `replace`: over one that is there already.
    pub fn add_correction(&self, uid: &str, c: &Correction, replace: bool) -> Result<bool> {
        let sql = match replace {
            true => "INSERT OR REPLACE INTO corrections VALUES (?, ?, ?, ?, ?, ?)",
            false => "INSERT OR IGNORE INTO corrections VALUES (?, ?, ?, ?, ?, ?)",
        };
        Ok(self.0.execute(sql, params![uid, c.submission, c.key, c.value, c.was, c.created_at])? > 0)
    }

    pub fn remove_correction(&self, uid: &str, submission: i64, key: &str) -> Result<()> {
        self.0.execute(
            "DELETE FROM corrections WHERE form_uid = ? AND submission = ? AND key = ?",
            params![uid, submission, key],
        )?;
        Ok(())
    }

    // ---- what is known about people ----

    /// Of one submission, or of all in the form.
    pub fn facts(&self, uid: &str, submission: Option<i64>) -> Result<Vec<Fact>> {
        let mut q = self.0.prepare(
            "SELECT submission, name, value, written_at FROM facts WHERE form_uid = ?1 AND (?2 IS NULL OR submission = ?2)
             ORDER BY submission, name",
        )?;
        let row = |r: &rusqlite::Row| {
            Ok(Fact { submission: r.get(0)?, name: r.get(1)?, value: r.get(2)?, written_at: r.get(3)? })
        };
        Ok(q.query_map(params![uid, submission], row)?.collect::<rusqlite::Result<_>>()?)
    }

    /// `replace`: over one that is there already.
    pub fn add_fact(&self, uid: &str, f: &Fact, replace: bool) -> Result<bool> {
        let sql = match replace {
            true => "INSERT OR REPLACE INTO facts VALUES (?, ?, ?, ?, ?)",
            false => "INSERT OR IGNORE INTO facts VALUES (?, ?, ?, ?, ?)",
        };
        Ok(self.0.execute(sql, params![uid, f.submission, f.name, f.value, f.written_at])? > 0)
    }

    /// Forms with corrections, accepted findings or something known about people, with their names.
    pub fn forms_with_work(&self) -> Result<Vec<(String, String)>> {
        let mut q = self.0.prepare(
            "SELECT uid, name FROM forms WHERE uid IN
             (SELECT form_uid FROM corrections UNION SELECT form_uid FROM accepted UNION SELECT form_uid FROM reports
              UNION SELECT form_uid FROM facts)",
        )?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// A form known only by name until it is downloaded, for what a backup says about it.
    pub fn add_unseen_form(&self, uid: &str, name: &str) -> Result<()> {
        self.0.execute(
            "INSERT OR IGNORE INTO forms (uid, name, owner, submissions, active, listed) VALUES (?, ?, '', 0, 1, 0)",
            [uid, name],
        )?;
        Ok(())
    }

    pub fn accepted(&self, uid: &str) -> Result<HashSet<String>> {
        let mut q = self.0.prepare("SELECT mark FROM accepted WHERE form_uid = ?")?;
        Ok(q.query_map([uid], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_accepted(&self, uid: &str, mark: &str, on: bool) -> Result<()> {
        match on {
            true => self.0.execute("INSERT OR IGNORE INTO accepted VALUES (?, ?)", [uid, mark])?,
            false => self.0.execute("DELETE FROM accepted WHERE form_uid = ? AND mark = ?", [uid, mark])?,
        };
        Ok(())
    }

    pub fn photo(&self, id: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.0.query_row("SELECT data FROM photos WHERE id = ?", [id], |r| r.get(0)).optional()?)
    }

    pub fn has_photo(&self, id: &str) -> Result<bool> {
        Ok(self.0.query_row("SELECT 1 FROM photos WHERE id = ?", [id], |_| Ok(())).optional()?.is_some())
    }

    pub fn save_photo(&self, id: &str, form_uid: &str, data: &[u8]) -> Result<()> {
        self.0.execute("INSERT OR REPLACE INTO photos VALUES (?, ?, ?)", params![id, form_uid, data])?;
        Ok(())
    }

    /// Forgets everything downloaded from KoboToolbox, and what was corrected or written about it;
    /// reports stay.
    pub fn forget_answers(&mut self) -> Result<()> {
        let tx = self.0.transaction()?;
        for table in ["submissions", "photos", "corrections", "accepted", "facts"] {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        tx.execute("UPDATE forms SET synced_at = NULL", [])?;
        tx.commit()?;
        // Gives the room back, which photos can take a lot of. Only that, so it may fail.
        if let Err(e) = self.0.execute_batch("VACUUM") {
            log::warn!("the saved data was not made smaller: {e}");
        }
        // Pages still in the log would keep them readable.
        self.0.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    // ---- reports ----

    #[allow(clippy::too_many_arguments)]
    pub fn add_report(
        &self,
        name: &str,
        form_uid: &str,
        template_name: &str,
        template: &[u8],
        design: &Design,
        schedule: &str,
        at: &str,
    ) -> Result<i64> {
        self.0.execute(
            "INSERT INTO reports (name, form_uid, template_name, template, design, schedule, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![name, form_uid, template_name, template, serde_json::to_string(design)?, schedule, at],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn reports(&self) -> Result<Vec<ReportRow>> {
        let mut q = self.0.prepare(&format!("{REPORT} ORDER BY r.name COLLATE NOCASE, r.id"))?;
        Ok(q.query_map([], report_row)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn report(&self, id: i64) -> Result<ReportRow> {
        self.0
            .query_row(&format!("{REPORT} WHERE r.id = ?"), [id], report_row)
            .optional()?
            .ok_or_else(|| Error::msg("This report was deleted."))
    }

    pub fn template(&self, id: i64) -> Result<Vec<u8>> {
        Ok(self.0.query_row("SELECT template FROM reports WHERE id = ?", [id], |r| r.get(0))?)
    }

    pub fn update_report(&self, id: i64, column: Column, value: Option<&str>) -> Result<()> {
        let sql = match column {
            Column::Name => "UPDATE reports SET name = ? WHERE id = ?",
            Column::Design => "UPDATE reports SET design = ? WHERE id = ?",
            Column::Schedule => "UPDATE reports SET schedule = ? WHERE id = ?",
            Column::CheckedAt => "UPDATE reports SET checked_at = ? WHERE id = ?",
            Column::DataMark => "UPDATE reports SET data_mark = ? WHERE id = ?",
        };
        if self.0.execute(sql, params![value, id])? == 0 {
            return Err(Error::msg("This report was deleted."));
        }
        Ok(())
    }

    pub fn set_template(&self, id: i64, name: &str, data: &[u8]) -> Result<()> {
        self.0.execute("UPDATE reports SET template_name = ?, template = ? WHERE id = ?", params![name, data, id])?;
        Ok(())
    }

    pub fn delete_report(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM reports WHERE id = ?", [id])?;
        Ok(())
    }

    // ---- files ----

    /// `about`: the submission, when it is about only one.
    pub fn add_file(
        &self,
        report: &ReportRow,
        path: &str,
        submissions: u32,
        about: Option<i64>,
        automatic: bool,
        at: &str,
    ) -> Result<i64> {
        self.0.execute(
            "INSERT INTO files (report_id, report_name, path, submissions, automatic, created_at, form_uid, submission)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![report.id, report.name, path, submissions, automatic, at, report.form_uid, about],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    /// Several changes at once: all of them are saved, or none.
    pub fn together<T>(&self, change: impl FnOnce() -> Result<T>) -> Result<T> {
        let tx = self.0.unchecked_transaction()?;
        let done = change()?;
        tx.commit()?;
        Ok(done)
    }

    /// The newest files, of one report or of all.
    pub fn files(&self, report: Option<i64>) -> Result<Vec<FileRow>> {
        let mut q = self.0.prepare(&format!("{FILE} WHERE ?1 IS NULL OR report_id = ?1 ORDER BY id DESC LIMIT 500"))?;
        Ok(q.query_map([report], file_row)?.collect::<rusqlite::Result<_>>()?)
    }

    /// The files about one submission of a form, or about any single one, newest first.
    pub fn files_about(&self, uid: &str, submission: Option<i64>) -> Result<Vec<FileRow>> {
        let mut q = self.0.prepare(&format!(
            "{FILE} WHERE form_uid = ?1 AND submission IS NOT NULL AND (?2 IS NULL OR submission = ?2) ORDER BY id DESC"
        ))?;
        Ok(q.query_map(params![uid, submission], file_row)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn file(&self, id: i64) -> Result<FileRow> {
        Ok(self.0.query_row(&format!("{FILE} WHERE id = ?"), [id], file_row)?)
    }

    pub fn forget_file(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM files WHERE id = ?", [id])?;
        Ok(())
    }
}

pub enum Column {
    Name,
    Design,
    Schedule,
    CheckedAt,
    DataMark,
}

fn form_row(r: &rusqlite::Row) -> rusqlite::Result<FormRow> {
    Ok(FormRow {
        uid: r.get(0)?,
        name: r.get(1)?,
        owner: r.get(2)?,
        submissions: r.get(3)?,
        last_submission: r.get(4)?,
        active: r.get(5)?,
        synced_at: r.get(6)?,
    })
}

fn file_row(r: &rusqlite::Row) -> rusqlite::Result<FileRow> {
    Ok(FileRow {
        id: r.get(0)?,
        report_id: r.get(1)?,
        report_name: r.get(2)?,
        path: r.get(3)?,
        submissions: r.get(4)?,
        automatic: r.get(5)?,
        created_at: r.get(6)?,
        submission: r.get(7)?,
    })
}
