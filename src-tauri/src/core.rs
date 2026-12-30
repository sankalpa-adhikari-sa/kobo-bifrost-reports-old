//! Everything the app can do, apart from how the page asks for it (commands.rs).

mod help;
mod people;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, Local, SecondsFormat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::ai::Claude;
use crate::backup::{Backup, SavedCorrection, SavedFact, SavedReport};
use crate::db::{Column, Correction, Db, FileRow, FormRow, LEFT_OUT, ReportRow};
use crate::docx::Template;
use crate::docx::view::{WordView, view_file, view_template};
use crate::error::{Error, Result};
use crate::kobo::client::{Kobo, server_url};
use crate::kobo::form::{Field, FieldKind, FormSchema};
use crate::photo::{Photo, extension, fitted, prepare};
use crate::report::blanks;
use crate::report::build::{Built, Outcome, Source, build, photos_in, safe_file_name};
use crate::report::check::{Finding, FindingKind, Names, check, label, mark};
use crate::report::columns;
use crate::report::model::{Auto, DateStyle, Design, Format, Part, SheetDesign, Split};
use crate::report::suggest::{Layout, find_layouts, format_for, suggest_across, suggest_list, suggest_sheet};
use crate::report::suggest_word::{one_person, suggest_word};
use crate::report::values::{Record, correct, find_photo, parse_date, records, write_answer};
use crate::report::word::{Ask, AskFile, asks};
use crate::schedule::{Every, Schedule};
use crate::secrets::Secrets;
use crate::share::Shared;
use crate::xlsx::Package;
use crate::xlsx::view::{SheetView, Viewer};

pub use help::*;
pub use people::*;

pub struct Core {
    db: Arc<Mutex<Db>>,
    secrets: Arc<Secrets>,
    client: Mutex<Option<Kobo>>,
    claude: Mutex<Option<Claude>>,
    /// Another server than Anthropic's, for tests.
    claude_server: Option<String>,
    default_folder: PathBuf,
    /// One download or run at a time: a second click waits instead of doubling the work.
    working: tokio::sync::Mutex<()>,
    /// Someone asked to stop the run that is going on.
    stopped: Arc<AtomicBool>,
    /// Photos that are downloaded to be looked at.
    looking: tokio::sync::Semaphore,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Status {
    pub connection: Option<Connection>,
    pub output_folder: String,
    /// Goes on working by the clock when its window is closed.
    pub background: bool,
    /// Whether Nepali dates, amounts and units are offered and used.
    pub nepal: bool,
    /// None while help from Claude is off.
    pub claude: Option<ClaudeKey>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Connection {
    pub server: String,
    pub username: String,
    /// Kept in the system's password store rather than in a file.
    pub in_password_store: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FormInfo {
    pub uid: String,
    pub name: String,
    pub owner: String,
    pub submissions: u32,
    pub last_submission: Option<String>,
    pub active: bool,
    /// When its submissions were last downloaded.
    pub synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FormDetail {
    pub info: FormInfo,
    pub schema: FormSchema,
    /// A recent answer to each question, as it would be written.
    pub samples: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Answers {
    /// Keys of the questions, one per column.
    pub columns: Vec<String>,
    /// Newest first.
    pub rows: Vec<Vec<String>>,
    /// The submission of each row.
    #[ts(type = "number[]")]
    pub ids: Vec<i64>,
    /// Row and column of the answers that were corrected in the app.
    pub corrected: Vec<(u32, u32)>,
    /// Rows that are left out of every report.
    pub left_out: Vec<u32>,
}

/// One submission with everything that can be corrected.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Submission {
    #[ts(type = "number")]
    pub id: i64,
    pub who: String,
    pub submitted: String,
    pub left_out: bool,
    pub answers: Vec<OneAnswer>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OneAnswer {
    pub key: String,
    /// As it is read, and as the form keeps it.
    pub text: String,
    pub raw: String,
    /// What KoboToolbox has, when it was corrected here.
    pub before: Option<String>,
}

/// What to look at before a report's files are made.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Checked {
    pub findings: Vec<Finding>,
    /// Submissions the report uses, and how many findings someone called fine before.
    pub submissions: u32,
    pub accepted: u32,
}

/// What a backup holds, or what was added from it.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BackupInfo {
    pub saved_at: String,
    pub reports: Vec<String>,
    pub corrections: u32,
    /// Things written about people.
    pub facts: u32,
}

/// A report someone shared, before it is added.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedReport {
    pub name: String,
    pub template_name: String,
    /// Cells or blanks that are filled.
    pub cells: u32,
    pub word: bool,
    /// The forms it uses, its own first.
    pub forms: Vec<SharedForm>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedForm {
    pub uid: String,
    pub name: String,
    /// The form of this account to use: the same one, or the only one with the same name.
    pub here: Option<String>,
}

/// An Excel or Word file the person chose or dropped on the window.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum TemplateSource {
    Path {
        path: String,
    },
    /// Contents in base64.
    Data {
        name: String,
        data: String,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportInfo {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub form_uid: String,
    pub form_name: String,
    pub template_name: String,
    pub schedule: Schedule,
    pub created_at: String,
    pub last_file_at: Option<String>,
    /// It makes Word files, not Excel files.
    pub word: bool,
    /// Cells or blanks that are filled by themselves.
    pub cells: u32,
    /// Files can be made. In a Word file people can write everything themselves.
    pub ready: bool,
    /// Every submission gets its own file: it is one of a person's documents.
    pub per_person: bool,
    /// People write something into its files themselves, so they are asked before one is made.
    pub asks: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Report {
    pub info: ReportInfo,
    pub design: Design,
    pub sheets: Vec<SheetView>,
    /// The tables each sheet seems to have, in the order of `sheets`.
    pub layouts: Vec<Vec<Layout>>,
    /// The template, when it is a Word file.
    pub word: Option<WordView>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Sheets {
    pub sheets: Vec<SheetView>,
    /// The tables each seems to have, in the same order.
    pub layouts: Vec<Vec<Layout>>,
}

/// What only a person can write into a Word report.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Asked {
    pub asks: Vec<Ask>,
    /// The files there can be, when it is not one for all.
    pub files: Vec<AskFile>,
    /// Submissions the report uses, and all there are.
    pub used: u32,
    pub total: u32,
    /// The answers are the ones downloaded before: there is no connection.
    pub offline: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileInfo {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number | null")]
    pub report_id: Option<i64>,
    pub report_name: String,
    pub name: String,
    pub folder: String,
    pub submissions: u32,
    pub automatic: bool,
    pub created_at: String,
    /// Moved or deleted since.
    pub missing: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunResult {
    pub files: Vec<FileInfo>,
    pub outcome: Outcome,
    /// Findings nobody looked at yet. When there are any, no file was made.
    pub to_check: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Preview {
    pub sheets: Vec<SheetView>,
    pub word: Option<WordView>,
    pub file_name: String,
    /// More files than the one shown would be made.
    pub more_files: bool,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Progress {
    /// Files are being written; before that, submissions and then photos are downloaded.
    pub writing: bool,
    pub photos: bool,
    pub form_name: String,
    pub done: usize,
    pub total: usize,
}

fn now() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

impl From<FormRow> for FormInfo {
    fn from(f: FormRow) -> Self {
        Self {
            uid: f.uid,
            name: f.name,
            owner: f.owner,
            submissions: f.submissions,
            last_submission: f.last_submission,
            active: f.active,
            synced_at: f.synced_at,
        }
    }
}

impl From<&ReportRow> for ReportInfo {
    fn from(r: &ReportRow) -> Self {
        Self {
            id: r.id,
            name: r.name.clone(),
            form_uid: r.form_uid.clone(),
            form_name: r.form_name.clone(),
            template_name: r.template_name.clone(),
            schedule: serde_json::from_str(&r.schedule).unwrap_or_default(),
            created_at: r.created_at.clone(),
            last_file_at: r.last_file_at.clone(),
            word: r.design.word.is_some(),
            cells: r.design.filled() as u32,
            ready: r.design.word.is_some() || r.design.filled() > 0,
            per_person: r.design.split == Split::PerSubmission,
            asks: r.design.word.is_some() || !r.design.blank_names().is_empty(),
        }
    }
}

impl From<FileRow> for FileInfo {
    fn from(f: FileRow) -> Self {
        let path = Path::new(&f.path);
        let text = |p: Option<&std::ffi::OsStr>| p.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Self {
            id: f.id,
            report_id: f.report_id,
            report_name: f.report_name,
            name: text(path.file_name()),
            folder: text(path.parent().map(Path::as_os_str)),
            submissions: f.submissions,
            automatic: f.automatic,
            created_at: f.created_at,
            missing: !path.exists(),
        }
    }
}

/// What Kobo says about a form, in its list and on its own.
fn form_of(asset: &Value) -> Option<FormRow> {
    Some(FormRow {
        uid: asset["uid"].as_str()?.to_owned(),
        name: asset["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Untitled form").to_owned(),
        owner: asset["owner__username"].as_str().unwrap_or_default().to_owned(),
        submissions: asset["deployment__submission_count"].as_u64().unwrap_or(0) as u32,
        last_submission: asset["deployment__last_submission_time"].as_str().map(str::to_owned),
        active: asset["deployment__active"].as_bool().unwrap_or(true),
        synced_at: None,
    })
}

impl Core {
    pub fn new(db: Db, secrets: Secrets, default_folder: PathBuf) -> Self {
        Self {
            db: Arc::new(Mutex::new(db)),
            secrets: Arc::new(secrets),
            client: Mutex::new(None),
            claude: Mutex::new(None),
            claude_server: None,
            default_folder,
            working: tokio::sync::Mutex::new(()),
            stopped: Arc::default(),
            looking: tokio::sync::Semaphore::new(4),
        }
    }

    pub fn with_claude_at(self, server: String) -> Self {
        Self { claude_server: Some(server), ..self }
    }

    fn db(&self) -> MutexGuard<'_, Db> {
        // A panic elsewhere leaves SQLite itself in order: its transactions roll back.
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---- connection and settings ----

    fn connection(&self) -> Result<Option<Connection>> {
        Ok(self.db().setting("connection")?.and_then(|t| serde_json::from_str(&t).ok()))
    }

    pub fn status(&self) -> Result<Status> {
        Ok(Status {
            connection: self.connection()?,
            output_folder: self.output_folder()?.to_string_lossy().into_owned(),
            background: self.background(),
            nepal: self.nepal(),
            claude: self.claude_key()?,
        })
    }

    pub fn nepal(&self) -> bool {
        is_nepal(&self.db()).unwrap_or(false)
    }

    pub fn set_nepal(&self, on: bool) -> Result<()> {
        self.db().set_setting("nepal", Some(if on { "yes" } else { "no" }))
    }

    pub fn background(&self) -> bool {
        self.db().setting("background").ok().flatten().is_some()
    }

    pub fn set_background(&self, on: bool) -> Result<()> {
        self.db().set_setting("background", on.then_some("on"))
    }

    /// Whether this version runs for the first time, as after an update.
    pub fn first_start_of(&self, version: &str) -> Result<bool> {
        let db = self.db();
        let first = db.setting("version")?.as_deref() != Some(version);
        db.set_setting("version", Some(version))?;
        Ok(first)
    }

    /// Checks the token with the server before keeping it.
    pub async fn connect(&self, server: &str, token: &str) -> Result<Connection> {
        let kobo = Kobo::new(server, token)?;
        let username = kobo.username().await?;
        let server = kobo.server().as_str().trim_end_matches('/').to_owned();
        let before = self.connection()?;
        let secrets = self.secrets.clone();
        let (account, token) = (server.clone(), token.trim().trim_start_matches("Token ").trim().to_owned());
        let old = before.as_ref().map(|c| c.server.clone()).filter(|s| *s != server);
        let in_password_store = tokio::task::spawn_blocking(move || {
            if let Some(old) = old {
                secrets.forget(&old)?;
            }
            secrets.save(&account, &token)
        })
        .await
        .map_err(Error::other)??;
        let connection = Connection { server, username, in_password_store };
        let same = before.is_some_and(|b| b.server == connection.server && b.username == connection.username);
        {
            let mut db = self.db();
            if !same {
                // Another account must not see this one's answers.
                db.forget_answers()?;
                db.save_forms(&[])?;
            }
            db.set_setting("connection", Some(&serde_json::to_string(&connection)?))?;
        }
        *self.client.lock().unwrap_or_else(|e| e.into_inner()) = Some(kobo);
        Ok(connection)
    }

    /// Forgets the token and everything downloaded with it. Reports and files stay.
    pub async fn disconnect(&self) -> Result<()> {
        if let Some(c) = self.connection()? {
            let secrets = self.secrets.clone();
            tokio::task::spawn_blocking(move || secrets.forget(&c.server)).await.map_err(Error::other)??;
        }
        *self.client.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let mut db = self.db();
        db.set_setting("connection", None)?;
        db.forget_answers()
    }

    async fn kobo(&self) -> Result<Kobo> {
        if let Some(k) = self.client.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Ok(k);
        }
        let connection = self.connection()?.ok_or(Error::NotConnected)?;
        let secrets = self.secrets.clone();
        let server = connection.server.clone();
        let token = tokio::task::spawn_blocking(move || secrets.load(&server)).await.map_err(Error::other)??;
        let kobo = Kobo::new(&connection.server, &token.ok_or(Error::NotConnected)?)?;
        *self.client.lock().unwrap_or_else(|e| e.into_inner()) = Some(kobo.clone());
        Ok(kobo)
    }

    /// The page of a server where people find their token.
    pub fn token_page(server: &str) -> Result<String> {
        Ok(format!("{}#/account/security", server_url(server)?))
    }

    pub fn output_folder(&self) -> Result<PathBuf> {
        Ok(self.db().setting("output_folder")?.map_or_else(|| self.default_folder.clone(), PathBuf::from))
    }

    pub fn set_output_folder(&self, folder: &str) -> Result<()> {
        let path = Path::new(folder);
        if !path.is_absolute() || !path.is_dir() {
            return Err(Error::msg("Choose a folder that exists on this computer."));
        }
        self.db().set_setting("output_folder", Some(folder))
    }

    // ---- forms ----

    pub fn saved_forms(&self) -> Result<Vec<FormInfo>> {
        Ok(self.db().forms()?.into_iter().map(FormInfo::from).collect())
    }

    pub async fn refresh_forms(&self) -> Result<Vec<FormInfo>> {
        let assets = self.kobo().await?.forms().await?;
        let forms: Vec<FormRow> = assets.iter().filter_map(form_of).collect();
        self.db().save_forms(&forms)?;
        self.saved_forms()
    }

    /// A form with its questions, downloading it when that never happened or `refresh` is set.
    pub async fn form(&self, uid: &str, refresh: bool, progress: impl FnMut(Progress)) -> Result<FormDetail> {
        if refresh || self.synced_at(uid)?.is_none() {
            let _one = self.working.lock().await;
            self.sync(uid, progress).await?;
        }
        let db = self.db();
        let gone = || Error::msg("This form is not in your account any more.");
        let info = db.form(uid)?.ok_or_else(gone)?.into();
        db.schema(uid)?.ok_or_else(gone)?;
        let (schema, rows) = load(&db, uid)?;
        drop(db);
        let mut recent = records(&schema, &rows[rows.len().saturating_sub(30)..]);
        recent.reverse();
        let samples = schema
            .fields
            .iter()
            .filter_map(|f| {
                let records: Vec<Record> = match &f.repeat {
                    None => vec![],
                    Some(repeat) => recent.iter().flat_map(|r| first_entry(r, repeat)).collect(),
                };
                let from = if f.repeat.is_some() { &records } else { &recent };
                let record = from.iter().find(|r| r.get(&f.key).is_some())?;
                let text = write_answer(record, &f.key, Some(f), &Format::default(), 0).into_text(Default::default());
                (!text.is_empty()).then(|| (f.key.clone(), shorten(&text)))
            })
            .collect();
        Ok(FormDetail { info, schema, samples })
    }

    fn synced_at(&self, uid: &str) -> Result<Option<String>> {
        Ok(self.db().form(uid)?.and_then(|f| f.synced_at))
    }

    /// Downloads a form and all of its submissions.
    async fn sync(&self, uid: &str, mut progress: impl FnMut(Progress)) -> Result<()> {
        let kobo = self.kobo().await?;
        let asset = kobo.form(uid).await?;
        let mut form = form_of(&asset).ok_or_else(|| Error::msg("KoboToolbox sent something that is not a form."))?;
        let mut schema = FormSchema::from_content(&asset["content"]);
        let name = form.name.clone();
        progress(Progress {
            writing: false,
            photos: false,
            form_name: name.clone(),
            done: 0,
            total: form.submissions as usize,
        });
        let rows = kobo
            .submissions(uid, |done, total| {
                progress(Progress { writing: false, photos: false, form_name: name.clone(), done, total })
            })
            .await?;

        let wanted: Vec<String> = schema.fields.iter().filter_map(|f| f.choice_file.clone()).collect();
        if !wanted.is_empty() {
            // Without them choices show as their codes, which is no reason to stop.
            match kobo.form_files(uid).await {
                Ok(files) => {
                    for (file, address) in files.iter().filter(|(n, _)| wanted.contains(n) && n.ends_with(".csv")) {
                        match kobo.file_text(address).await {
                            Ok(text) => schema.add_choice_file(file, &text),
                            Err(e) => log::warn!("{file}: {e}"),
                        }
                    }
                }
                Err(e) => log::warn!("form files: {e}"),
            }
        }
        schema.resolve_labels(rows.last());
        form.last_submission = rows.last().and_then(|r| r["_submission_time"].as_str()).map(str::to_owned);
        self.db().save_submissions(&form, &schema, &rows, &now())
    }

    /// A form's submissions as a table to look through.
    pub fn answers(&self, uid: &str, language: usize) -> Result<Answers> {
        let db = self.db();
        let (schema, submissions) = load(&db, uid)?;
        let corrections = db.corrections(uid)?;
        drop(db);
        let fields: Vec<_> = schema.fields.iter().filter(|f| f.repeat.is_none()).collect();
        let mut records = records(&schema, &submissions);
        records.reverse();
        let ids: Vec<i64> = records.iter().map(id_of).collect();
        let row = |c: &Correction| ids.iter().position(|id| *id == c.submission).map(|i| i as u32);
        let column = |key: &str| fields.iter().position(|f| f.key == key).map(|i| i as u32);
        Ok(Answers {
            columns: fields.iter().map(|f| f.key.clone()).collect(),
            rows: records.iter().map(|r| fields.iter().map(|f| read(r, f, language)).collect()).collect(),
            corrected: corrections.iter().filter_map(|c| Some((row(c)?, column(&c.key)?))).collect(),
            left_out: corrections.iter().filter(|c| c.key == LEFT_OUT).filter_map(row).collect(),
            ids,
        })
    }

    // ---- correcting answers ----

    pub fn submission(&self, uid: &str, id: i64, language: usize) -> Result<Submission> {
        let db = self.db();
        let (schema, corrected) = load(&db, uid)?;
        let before = db.submissions(uid)?;
        let corrections = db.corrections(uid)?;
        drop(db);
        let all = records(&schema, &corrected);
        let gone = || Error::msg("This submission is not in KoboToolbox any more.");
        let record = all.iter().find(|r| id_of(r) == id).ok_or_else(gone)?;
        let before = records(&schema, &before).into_iter().find(|r| id_of(r) == id).ok_or_else(gone)?;
        let mine = |key: &str| corrections.iter().any(|c| c.submission == id && c.key == key);
        let answers = schema
            .fields
            .iter()
            .filter(|f| f.repeat.is_none() && !f.name.starts_with('_'))
            .map(|f| OneAnswer {
                key: f.key.clone(),
                text: read(record, f, language),
                raw: record.text(&f.key).unwrap_or_default(),
                before: mine(&f.key).then(|| read(&before, f, language)),
            })
            .collect();
        Ok(Submission {
            id,
            who: Names::new(&schema, &[], &all.iter().collect::<Vec<_>>(), language).of(record),
            submitted: record.submitted.clone(),
            left_out: mine(LEFT_OUT),
            answers,
        })
    }

    /// Writes an answer anew for every report; KoboToolbox is not told. None takes that back.
    pub fn correct_answer(&self, uid: &str, id: i64, key: &str, value: Option<&str>) -> Result<()> {
        let db = self.db();
        let schema = db.schema(uid)?.unwrap_or_default();
        let field = schema.field(key).ok_or_else(|| Error::msg("This question is not in the form any more."))?;
        let Some(value) = value.map(str::trim) else { return db.remove_correction(uid, id, key) };
        let value = checked_answer(field, value)?;
        let was = raw_answer(&schema, &db.submissions(uid)?, id, key)
            .ok_or_else(|| Error::msg("This submission is not in KoboToolbox any more."))?;
        if was == value {
            return db.remove_correction(uid, id, key);
        }
        let correction = Correction { submission: id, key: key.into(), value, was, created_at: now() };
        db.add_correction(uid, &correction, true).map(|_| ())
    }

    /// Leaves a whole submission out of every report, or takes it in again.
    pub fn leave_out(&self, uid: &str, id: i64, on: bool) -> Result<()> {
        if !on {
            return self.db().remove_correction(uid, id, LEFT_OUT);
        }
        let (value, was) = ("left out".into(), String::new());
        let correction = Correction { submission: id, key: LEFT_OUT.into(), value, was, created_at: now() };
        self.db().add_correction(uid, &correction, true).map(|_| ())
    }

    // ---- checking answers ----

    /// Looks through the answers of a report that were downloaded last.
    pub async fn check(&self, id: i64, progress: impl FnMut(Progress)) -> Result<Checked> {
        let row = self.db().report(id)?;
        let gathered = {
            let _one = self.working.lock().await;
            self.gather(&row, false, progress).await?
        };
        self.look(Arc::new(row), Arc::new(gathered)).await
    }

    async fn look(&self, row: Arc<ReportRow>, gathered: Arc<Gathered>) -> Result<Checked> {
        let (accepted, corrections, before) = {
            let db = self.db();
            (db.accepted(&row.form_uid)?, db.corrections(&row.form_uid)?, db.submissions(&row.form_uid)?)
        };
        tokio::task::spawn_blocking(move || {
            let source = gathered.source(&row, &|_| None);
            let mut findings = check(&source);
            findings.extend(changed_since(&row, &gathered.main, &before, &corrections));
            let all = findings.len();
            findings.retain(|f| !accepted.contains(&f.mark));
            Ok(Checked {
                submissions: crate::report::build::used(&source).len() as u32,
                accepted: (all - findings.len()) as u32,
                findings,
            })
        })
        .await
        .map_err(Error::other)?
    }

    /// Calls findings fine, so they are not shown again while the answer stays as it is.
    pub fn accept(&self, id: i64, marks: &[String], on: bool) -> Result<()> {
        let db = self.db();
        let uid = db.report(id)?.form_uid;
        db.together(|| marks.iter().try_for_each(|m| db.set_accepted(&uid, m, on)))
    }

    // ---- backup ----

    pub fn save_backup(&self, path: &Path) -> Result<BackupInfo> {
        let backup = {
            let db = self.db();
            let saved = |r: ReportRow| -> Result<SavedReport> {
                Ok(SavedReport {
                    template: db.template(r.id)?,
                    schedule: serde_json::from_str(&r.schedule).unwrap_or_default(),
                    name: r.name,
                    form_uid: r.form_uid,
                    template_name: r.template_name,
                    design: r.design,
                })
            };
            let reports = db.reports()?.into_iter().map(saved).collect::<Result<Vec<_>>>()?;
            let forms = db.forms_with_work()?;
            let (mut corrections, mut accepted, mut facts) = (Vec::new(), Vec::new(), Vec::new());
            for (uid, _) in &forms {
                let mine = db.corrections(uid)?.into_iter();
                corrections.extend(mine.map(|correction| SavedCorrection { form_uid: uid.clone(), correction }));
                accepted.extend(db.accepted(uid)?.into_iter().map(|mark| (uid.clone(), mark)));
                let known = db.facts(uid, None)?.into_iter();
                facts.extend(known.map(|fact| SavedFact { form_uid: uid.clone(), fact }));
            }
            Backup::new(now(), forms, reports, corrections, accepted, facts)
        };
        write_whole(path, &backup.pack()?)?;
        Ok((&backup).into())
    }

    pub fn open_backup(&self, path: &Path) -> Result<BackupInfo> {
        Ok((&Backup::unpack(&read_file(path)?)?).into())
    }

    /// Adds what a backup has and this computer does not. Nothing that is here is changed.
    pub fn restore_backup(&self, path: &Path) -> Result<BackupInfo> {
        let backup = Backup::unpack(&read_file(path)?)?;
        backup.reports.iter().try_for_each(|r| fits(&r.template, &r.design))?;
        let db = self.db();
        let mut added = BackupInfo { saved_at: backup.saved_at.clone(), ..Default::default() };
        db.together(|| {
            let known =
                |uid: &str| backup.forms.iter().find(|(u, _)| u == uid).map_or("Form", |(_, name)| name.as_str());
            let mentioned = backup.reports.iter().map(|r| &r.form_uid);
            let mentioned = mentioned.chain(backup.corrections.iter().map(|c| &c.form_uid));
            let mentioned = mentioned.chain(backup.facts.iter().map(|f| &f.form_uid));
            for uid in mentioned.chain(backup.accepted.iter().map(|(uid, _)| uid)) {
                db.add_unseen_form(uid, known(uid))?;
            }
            let mut here = db.reports()?;
            for r in &backup.reports {
                let design = serde_json::to_value(&r.design)?;
                let mut same = false;
                for old in here.iter().filter(|h| h.form_uid == r.form_uid && h.name == r.name) {
                    same |= serde_json::to_value(&old.design)? == design && db.template(old.id)? == r.template;
                }
                if same {
                    continue;
                }
                let taken = |name: &str| here.iter().any(|h| h.name == name);
                let name =
                    match taken(&r.name) {
                        false => r.name.clone(),
                        true => (1..)
                            .map(|n| {
                                if n == 1 { format!("{} (backup)", r.name) } else { format!("{} (backup {n})", r.name) }
                            })
                            .find(|n| !taken(n))
                            .unwrap_or_default(),
                    };
                let schedule = serde_json::to_string(&r.schedule)?;
                let id =
                    db.add_report(&name, &r.form_uid, &r.template_name, &r.template, &r.design, &schedule, &now())?;
                // Its next turn is the next time by the clock, not all the ones missed since.
                if r.schedule.every != Every::Never {
                    db.update_report(id, Column::CheckedAt, Some(&now()))?;
                }
                here.push(db.report(id)?);
                added.reports.push(name);
            }
            for c in &backup.corrections {
                added.corrections += u32::from(db.add_correction(&c.form_uid, &c.correction, false)?);
            }
            for f in &backup.facts {
                added.facts += u32::from(db.add_fact(&f.form_uid, &f.fact, false)?);
            }
            backup.accepted.iter().try_for_each(|(uid, mark)| db.set_accepted(uid, mark, true))
        })?;
        Ok(added)
    }

    // ---- reports ----

    pub fn reports(&self) -> Result<Vec<ReportInfo>> {
        Ok(self.db().reports()?.iter().map(ReportInfo::from).collect())
    }

    /// Reads a chosen file and makes sure it can be used, without keeping it.
    pub fn inspect(&self, source: &TemplateSource) -> Result<()> {
        look_at(&read_template(source)?.1, self.nepal()).map(|_| ())
    }

    pub async fn create_report(
        &self,
        name: &str,
        form_uid: &str,
        source: &TemplateSource,
        progress: impl FnMut(Progress),
    ) -> Result<i64> {
        let name = checked_name(name)?;
        let (template_name, bytes) = read_template(source)?;
        let (sheets, word) = look_at(&bytes, self.nepal())?;
        let schema = self.form(form_uid, false, progress).await?.schema;
        let mut design = Design {
            language: default_language(&schema),
            file_name: vec![
                Part::Text { text: format!("{name} ") },
                Part::Auto { what: Auto::Today, format: Format { date: DateStyle::Iso, ..Default::default() } },
            ],
            ..Default::default()
        };
        if word.is_some() {
            let (schema, rows) = load(&self.db(), form_uid)?;
            let recent = records(&schema, &rows[rows.len().saturating_sub(200)..]);
            let template = Template::open(&bytes)?;
            let mut word = suggest_word(&template, &schema, &recent, self.nepal());
            // A letter to somebody is made for everybody, with their name on the file.
            if let Some(person) = one_person(&template, &word) {
                let mut others = self.db().reports()?;
                others.retain(|r| r.form_uid == form_uid && r.design.split == Split::PerSubmission);
                people::learned(&template, &mut word, &others);
                design.split = Split::PerSubmission;
                design.file_name.truncate(1);
                design.file_name.push(person);
            }
            design.word = Some(word);
        }
        // The first sheet with a list; people add the others when they want them filled too.
        design.sheets = sheets
            .iter()
            .filter(|s| !s.hidden)
            .map(|s| suggest_sheet(s, &schema))
            .find(|d| !d.cells.is_empty())
            .into_iter()
            .collect();
        if let Some(marks) = blanks::usual_marks(&design, &sheets) {
            design.blanks.marks = marks;
            blanks::find(&mut design, &sheets);
        }
        let schedule = Schedule { time: "17:00".into(), only_new: true, ..Default::default() };
        self.db().add_report(
            &name,
            form_uid,
            &template_name,
            &bytes,
            &design,
            &serde_json::to_string(&schedule)?,
            &now(),
        )
    }

    pub fn report(&self, id: i64) -> Result<Report> {
        let (row, template) = {
            let db = self.db();
            (people::whole_report(&db, id, false)?, db.template(id)?)
        };
        let (_, word) = look_at(&template, self.nepal())?;
        let Sheets { sheets, layouts } = draw(&template, &row.design)?;
        Ok(Report { info: (&row).into(), design: row.design, sheets, layouts, word })
    }

    /// The sheets of a report's file with the columns of a design that may not be saved yet.
    pub fn sheets(&self, id: i64, design: &Design) -> Result<Sheets> {
        draw(&self.db().template(id)?, design)
    }

    pub fn save_design(&self, id: i64, design: &Design) -> Result<()> {
        people::keep_design(&self.db(), id, design)
    }

    pub fn rename_report(&self, id: i64, name: &str) -> Result<()> {
        self.db().update_report(id, Column::Name, Some(&checked_name(name)?))
    }

    pub fn set_schedule(&self, id: i64, schedule: &Schedule) -> Result<()> {
        let db = self.db();
        db.update_report(id, Column::Schedule, Some(&serde_json::to_string(schedule)?))?;
        // It starts from now: a time already past today waits for tomorrow.
        db.update_report(id, Column::CheckedAt, (schedule.every != Every::Never).then(now).as_deref())
    }

    /// Returns the design, in which the fields of an Excel file are now those of the new one.
    pub fn replace_template(&self, id: i64, source: &TemplateSource) -> Result<Design> {
        let (name, bytes) = read_template(source)?;
        look_at(&bytes, self.nepal())?;
        let db = self.db();
        let mut design = db.report(id)?.design;
        fits(&bytes, &design)?;
        if design.word.is_some() {
            db.set_template(id, &name, &bytes)?;
            return Ok(design);
        }
        let (before, now) = (draw(&db.template(id)?, &design)?, draw(&bytes, &design)?);
        blanks::follow(&mut design, &before.sheets, &now.sheets);
        db.together(|| {
            db.set_template(id, &name, &bytes)?;
            db.update_report(id, Column::Design, Some(&serde_json::to_string(&design)?))
        })?;
        Ok(design)
    }

    /// A design that may not be saved yet with the fields its file has in these marks. `cell`: only
    /// those of one cell, by its sheet and address.
    pub fn find_fields(
        &self,
        id: i64,
        mut design: Design,
        marks: (String, String),
        cell: Option<(&str, &str)>,
    ) -> Result<Design> {
        let marks = (marks.0.trim().to_owned(), marks.1.trim().to_owned());
        if marks.0.is_empty() || marks.1.is_empty() {
            return Err(Error::msg("Type what stands before and after the name of a field in your file."));
        }
        let views = self.sheets(id, &design)?.sheets;
        if let Some((sheet, address)) = cell {
            blanks::find_in(&mut design, &views, sheet, address);
            return Ok(design);
        }
        if marks != design.blanks.marks {
            blanks::forget(&mut design, &views);
            design.blanks.marks = marks;
        }
        blanks::find(&mut design, &views);
        Ok(design)
    }

    pub fn duplicate_report(&self, id: i64) -> Result<i64> {
        let db = self.db();
        let row = db.report(id)?;
        // Two reports making the same file every evening is never what a copy is for.
        let schedule = Schedule { every: Every::Never, ..serde_json::from_str(&row.schedule).unwrap_or_default() };
        db.add_report(
            &format!("{} (copy)", row.name),
            &row.form_uid,
            &row.template_name,
            &db.template(id)?,
            &row.design,
            &serde_json::to_string(&schedule)?,
            &now(),
        )
    }

    /// Writes a report's setup to one file. The template goes along as it is.
    pub fn share_report(&self, id: i64, path: &Path) -> Result<()> {
        let bytes = {
            let db = self.db();
            let row = db.report(id)?;
            Shared::new(row.name, row.form_uid, row.form_name, row.template_name, row.design).pack(&db.template(id)?)?
        };
        Ok(std::fs::write(path, bytes)?)
    }

    pub async fn open_shared(&self, path: &Path) -> Result<SharedReport> {
        let (shared, template) = Shared::unpack(&read_file(path)?)?;
        fits(&template, &shared.design)?;
        let mine = self.refresh_forms().await?;
        let here = |uid: &str, name: &str| {
            let mut same = mine.iter().filter(|f| f.name == name);
            let only = same.next().filter(|_| same.next().is_none());
            mine.iter().find(|f| f.uid == uid).or(only).map(|f| f.uid.clone())
        };
        Ok(SharedReport {
            cells: shared.design.filled() as u32,
            word: shared.design.word.is_some(),
            forms: (shared.forms().into_iter())
                .map(|(uid, name)| SharedForm { uid: uid.into(), name: name.into(), here: here(uid, name) })
                .collect(),
            name: shared.name,
            template_name: shared.template_name,
        })
    }

    /// `forms`: which form of this account stands for each form of the shared report.
    pub async fn add_shared(
        &self,
        path: &Path,
        name: &str,
        forms: &HashMap<String, String>,
        mut progress: impl FnMut(Progress),
    ) -> Result<i64> {
        let name = checked_name(name)?;
        let (mut shared, template) = Shared::unpack(&read_file(path)?)?;
        fits(&template, &shared.design)?;
        let mine = |uid: &str| forms.get(uid).cloned().ok_or_else(|| Error::msg("Choose a form first."));
        shared.form_uid = mine(&shared.form_uid)?;
        self.form(&shared.form_uid, false, &mut progress).await?;
        for link in &mut shared.design.links {
            link.form_uid = mine(&link.form_uid)?;
            link.form_name = self.form(&link.form_uid, false, &mut progress).await?.info.name;
        }
        // Making files by itself is for each person to choose.
        let schedule = Schedule { time: "17:00".into(), only_new: true, ..Default::default() };
        self.db().add_report(
            &name,
            &shared.form_uid,
            &shared.template_name,
            &template,
            &shared.design,
            &serde_json::to_string(&schedule)?,
            &now(),
        )
    }

    pub fn delete_report(&self, id: i64) -> Result<()> {
        self.db().delete_report(id)
    }

    /// The first guess for one more sheet of a report. `row`: only for the list that starts there.
    pub fn suggest(&self, id: i64, sheet: &str, row: Option<u32>) -> Result<SheetDesign> {
        self.guess(id, sheet, |view, schema| match row {
            None => suggest_sheet(view, schema),
            Some(row) => match find_layouts(view).iter().find(|l| l.row == row) {
                Some(layout) => suggest_list(view, layout, schema),
                None => SheetDesign { name: sheet.to_owned(), ..Default::default() },
            },
        })
    }

    /// The same for a list that grows to the right. `row`: any of its rows. `col`: its column, when
    /// someone chose one.
    pub fn suggest_across(&self, id: i64, sheet: &str, row: u32, col: Option<u32>) -> Result<SheetDesign> {
        self.guess(id, sheet, |view, schema| suggest_across(view, row, col, schema))
    }

    fn guess(
        &self,
        id: i64,
        sheet: &str,
        guess: impl FnOnce(&SheetView, &FormSchema) -> SheetDesign,
    ) -> Result<SheetDesign> {
        let report = self.report(id)?;
        let view = report
            .sheets
            .iter()
            .find(|s| s.name == sheet)
            .ok_or_else(|| Error::msg("This sheet is not in the file."))?;
        let schema = self.db().schema(&report.info.form_uid)?.unwrap_or_default();
        let set = report.design.sheets.iter().find(|s| s.name == sheet);
        let added = set.map(|s| s.added.clone()).unwrap_or_default();
        Ok(SheetDesign { added, ..guess(view, &schema) })
    }

    /// How an answer would best be written, by what stands in these rows and columns of the template.
    pub fn suggest_format(
        &self,
        id: i64,
        sheet: &str,
        rows: (u32, u32),
        cols: (u32, u32),
        field: (&str, &str),
    ) -> Result<Format> {
        let report = self.report(id)?;
        let Some(view) = report.sheets.iter().find(|s| s.name == sheet) else { return Ok(Format::default()) };
        let schema = self.db().schema(field.0)?.unwrap_or_default();
        Ok(format_for(schema.field(field.1), view, rows, cols))
    }

    // ---- what people write themselves ----

    /// What is left to write by hand before the files of a Word report are made. `refresh`: from
    /// new submissions, if there is a connection.
    pub async fn asks(
        &self,
        id: i64,
        design: Design,
        refresh: bool,
        mut progress: impl FnMut(Progress),
    ) -> Result<Asked> {
        let mut row = self.db().report(id)?;
        row.design = design;
        let (gathered, offline) = {
            let _one = self.working.lock().await;
            match self.gather(&row, refresh, &mut progress).await {
                Err(Error::Offline(_)) if refresh => (self.gather(&row, false, &mut progress).await?, true),
                done => (done?, false),
            }
        };
        tokio::task::spawn_blocking(move || {
            let source = gathered.source(&row, &|_| None);
            let (asks, files) = row.design.word.as_ref().map_or(Ok(Default::default()), |word| asks(&source, word))?;
            let used = crate::report::build::used(&source).len() as u32;
            Ok(Asked { asks, files, used, total: gathered.main.1.len() as u32, offline })
        })
        .await
        .map_err(Error::other)?
    }

    /// A small copy of a photo, as an address with the photo in it, to choose it by.
    pub async fn photo(&self, id: i64, photo: &str) -> Result<Option<String>> {
        let row = self.db().report(id)?;
        if !self.db().has_photo(photo)? {
            let gathered = self.gather(&row, false, |_| {}).await?;
            let mut rows = std::iter::once(&gathered.main).chain(&gathered.linked).flat_map(|(_, rows)| rows);
            let Some(found) = rows.find_map(|r| find_photo(r, photo)) else { return Ok(None) };
            // The page asks for all it shows at once.
            let _few = self.looking.acquire().await.map_err(Error::other)?;
            let bytes = self.kobo().await?.photo(&found).await?;
            let ready = tokio::task::spawn_blocking(move || prepare(&bytes)).await.map_err(Error::other)?;
            let Some(ready) = ready else { return Ok(None) };
            let home = gathered.homes_of_photos().remove(photo).unwrap_or(row.form_uid);
            self.db().save_photo(photo, &home, &ready)?;
        }
        let bytes = self.db().photo(photo)?;
        let small = tokio::task::spawn_blocking(move || fitted(&bytes?, 240)).await.map_err(Error::other)?;
        Ok(small.map(|(bytes, ..)| {
            use base64::Engine;
            let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
            format!("data:image/{};base64,{data}", extension(&bytes))
        }))
    }

    // ---- making files ----

    async fn gather(&self, row: &ReportRow, refresh: bool, mut progress: impl FnMut(Progress)) -> Result<Gathered> {
        let mut uids = vec![row.form_uid.as_str()];
        uids.extend(row.design.links.iter().map(|l| l.form_uid.as_str()));
        let mut seen: Vec<&str> = Vec::new();
        for uid in &uids {
            if !seen.contains(uid) && (refresh || self.synced_at(uid)?.is_none()) {
                self.sync(uid, &mut progress).await?;
            }
            seen.push(uid);
        }
        let db = self.db();
        let wanted = |uid: &str| -> Result<(FormSchema, Vec<Value>)> {
            let (schema, mut rows) = load(&db, uid)?;
            let out: HashSet<i64> =
                db.corrections(uid)?.into_iter().filter(|c| c.key == LEFT_OUT).map(|c| c.submission).collect();
            rows.retain(|r| !r["_id"].as_i64().is_some_and(|id| out.contains(&id)));
            Ok((schema, rows))
        };
        let main = wanted(uids[0])?;
        let linked = uids[1..].iter().map(|u| wanted(u)).collect::<Result<Vec<_>>>()?;
        let forms = uids.iter().map(|u| (*u).to_owned()).collect();
        Ok(Gathered { template: db.template(row.id)?, main, linked, forms, nepal: is_nepal(&db)? })
    }

    /// Finds photos that were downloaded before.
    fn kept_photos(&self) -> impl Fn(&Photo) -> Option<Vec<u8>> + Send + 'static {
        let db = self.db.clone();
        move |photo| db.lock().unwrap_or_else(|e| e.into_inner()).photo(&photo.id).ok().flatten()
    }

    /// Downloads the photos that are not here yet, a few at a time. One the server does not give
    /// is left out; without a connection the whole thing ends.
    async fn fetch_photos(
        &self,
        photos: Vec<Photo>,
        gathered: &Gathered,
        mut tell: impl FnMut(usize, usize),
    ) -> Result<()> {
        let mut wanted = Vec::new();
        for p in photos {
            if !self.db().has_photo(&p.id)? {
                wanted.push(p);
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let kobo = self.kobo().await?;
        let homes = gathered.homes_of_photos();
        let (total, mut done) = (wanted.len(), 0);
        let mut wanted = wanted.into_iter();
        let mut running = tokio::task::JoinSet::new();
        tell(0, total);
        loop {
            while running.len() < 4
                && let Some(photo) = wanted.next()
            {
                let kobo = kobo.clone();
                running.spawn(async move {
                    let ready = match kobo.photo(&photo).await {
                        Ok(bytes) => tokio::task::spawn_blocking(move || prepare(&bytes)).await.map_err(Error::other),
                        Err(e) => Err(e),
                    };
                    (photo.id, ready)
                });
            }
            let Some(one) = running.join_next().await else { return Ok(()) };
            let (id, ready) = one.map_err(Error::other)?;
            match ready {
                Ok(Some(bytes)) => {
                    let home = homes.get(&id).map_or(gathered.forms[0].as_str(), |f| f.as_str());
                    self.db().save_photo(&id, home, &bytes)?;
                }
                Ok(None) => log::warn!("a photo is not a picture this app can read"),
                Err(e @ (Error::Offline(_) | Error::BadToken)) => return Err(e),
                Err(e) => log::warn!("a photo was not downloaded: {e}"),
            }
            if self.stopped.load(Ordering::Relaxed) {
                return Err(Error::msg("You stopped it before a file was made."));
            }
            done += 1;
            tell(done, total);
        }
    }

    /// The first file as it would be made now, from a design that may not be saved yet.
    pub async fn preview(&self, id: i64, design: Design, progress: impl FnMut(Progress)) -> Result<Preview> {
        let mut row = self.db().report(id)?;
        row.design = design;
        let mut progress = progress;
        let (gathered, later) = {
            let _one = self.working.lock().await;
            self.stopped.store(false, Ordering::Relaxed);
            let gathered = self.gather(&row, false, &mut progress).await?;
            let mut photos = photos_in(&gathered.source(&row, &|_| None), true)?;
            let mut later = 0;
            for p in photos.split_off(PREVIEW_PHOTOS.min(photos.len())) {
                later += usize::from(!self.db().has_photo(&p.id)?);
            }
            let name = row.form_name.clone();
            let tell =
                |done, total| progress(Progress { writing: false, photos: true, form_name: name.clone(), done, total });
            match self.fetch_photos(photos, &gathered, tell).await {
                // The rest of the file can be looked at without them.
                Ok(()) | Err(Error::Offline(_) | Error::BadToken | Error::NotConnected) => (gathered, later),
                Err(e) => return Err(e),
            }
        };
        let kept = self.kept_photos();
        tokio::task::spawn_blocking(move || {
            let mut first = None;
            let mut outcome = gathered.build(&row, &kept, |file, _| {
                first = Some(file);
                Ok(false)
            })?;
            let lost = outcome.missing_photos.saturating_sub(later);
            if lost > 0 {
                outcome.warnings.push(missing_photos(lost, &row));
            }
            if later > 0 {
                outcome.warnings.push(format!(
                    "Only the first {PREVIEW_PHOTOS} photos are shown here. The finished file gets all of them."
                ));
            }
            let Some(file) = first else {
                return Ok(Preview {
                    sheets: vec![],
                    word: None,
                    file_name: String::new(),
                    more_files: false,
                    outcome,
                });
            };
            let package = Package::open(&file.bytes)?;
            let word = package.is_word().then(|| view_file(&package)).transpose()?;
            Ok(Preview {
                sheets: match word {
                    Some(_) => vec![],
                    None => Viewer::new(&package)?.sheets_with_pictures(&package)?,
                },
                word,
                file_name: format!("{}.{}", file.name, file.extension),
                more_files: file.submissions < outcome.used,
                outcome,
            })
        })
        .await
        .map_err(Error::other)?
    }

    /// Downloads new submissions and makes the files.
    pub async fn run(
        &self,
        id: i64,
        how: Run,
        mut progress: impl FnMut(Progress) + Send + 'static,
    ) -> Result<RunResult> {
        let _one = self.working.lock().await;
        self.stopped.store(false, Ordering::Relaxed);
        let row = Arc::new(people::whole_report(&self.db(), id, true)?);
        if !ReportInfo::from(&*row).ready {
            return Err(Error::msg(
                "This report is not set up yet. Choose which answers go into the Excel file first.",
            ));
        }
        let automatic = how == Run::Automatic;
        let saved = matches!(how, Run::Saved { .. });
        let gathered = Arc::new(self.gather(&row, !saved, &mut progress).await?);
        let mark = gathered.mark();
        let schedule: Schedule = serde_json::from_str(&row.schedule).unwrap_or_default();
        if automatic && schedule.only_new && row.data_mark.as_deref() == Some(mark.as_str()) {
            return Ok(RunResult { files: vec![], outcome: Outcome::default(), to_check: 0 });
        }
        if matches!(how, Run::Download | Run::Saved { checked: false }) {
            let to_check = self.look(row.clone(), gathered.clone()).await?.findings.len() as u32;
            if to_check > 0 {
                return Ok(RunResult { files: vec![], outcome: Outcome::default(), to_check });
            }
        }
        let photos = photos_in(&gathered.source(&row, &|_| None), false)?;
        let name = row.form_name.clone();
        let tell =
            |done, total| progress(Progress { writing: false, photos: true, form_name: name.clone(), done, total });
        match self.fetch_photos(photos, &gathered, tell).await {
            // Saved answers were chosen because there is no connection.
            Err(Error::Offline(_) | Error::NotConnected) if saved => {}
            done => done?,
        }
        let kept = self.kept_photos();
        let folder = self.output_folder()?;
        let made = row.clone();
        let stopped = self.stopped.clone();
        let (paths, outcome, whole, facts) = tokio::task::spawn_blocking(move || {
            let folder = folder_of(&folder, &made);
            let mut paths = Vec::new();
            let mut wanted = 0;
            let mut tell = |done, total| {
                progress(Progress { writing: true, photos: false, form_name: made.form_name.clone(), done, total })
            };
            tell(0, 0);
            let mut outcome = gathered.build(&made, &kept, |file, total| {
                std::fs::create_dir_all(&folder)?;
                let path = write_new(&folder, &file.name, file.extension, &file.bytes)?;
                paths.push((path, file.submissions, file.about));
                wanted = total;
                tell(paths.len(), total);
                Ok(!stopped.load(Ordering::Relaxed))
            })?;
            if outcome.missing_photos > 0 {
                outcome.warnings.push(missing_photos(outcome.missing_photos, &made));
            }
            let mut facts = Vec::new();
            for about in paths.iter().filter_map(|(_, _, about)| *about) {
                facts.extend(people::said_in(&gathered.template, &made.design, about)?);
            }
            let whole = paths.len() == wanted;
            if !whole {
                outcome.warnings.push(format!("You stopped it. {} of {wanted} files were made.", paths.len()));
            }
            Ok::<_, Error>((paths, outcome, whole, facts))
        })
        .await
        .map_err(Error::other)??;

        let db = self.db();
        let files = db.together(|| {
            people::keep_facts(&db, &row.form_uid, facts)?;
            let add = |(path, submissions, about): (PathBuf, usize, Option<i64>)| {
                let file = db.add_file(&row, &path.to_string_lossy(), submissions as u32, about, automatic, &now())?;
                Ok(db.file(file)?.into())
            };
            paths.into_iter().map(add).collect::<Result<Vec<_>>>()
        })?;
        if whole {
            db.update_report(id, Column::DataMark, Some(&mark))?;
        }
        Ok(RunResult { files, outcome, to_check: 0 })
    }

    /// Ends the current run after the file it is writing. Files already made stay.
    pub fn stop_run(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    /// Reports whose turn has come.
    pub fn due(&self, now: DateTime<Local>) -> Result<Vec<ReportInfo>> {
        if self.connection()?.is_none() {
            return Ok(vec![]);
        }
        Ok(self
            .db()
            .reports()?
            .iter()
            .filter(|r| {
                let checked = r.checked_at.as_deref().and_then(|t| DateTime::parse_from_rfc3339(t).ok());
                let info = ReportInfo::from(*r);
                info.ready && info.schedule.is_due(checked.map(|t| t.with_timezone(&Local)), now)
            })
            .map(ReportInfo::from)
            .collect())
    }

    pub fn mark_checked(&self, id: i64) -> Result<()> {
        self.db().update_report(id, Column::CheckedAt, Some(&now()))
    }

    pub fn files(&self, report: Option<i64>) -> Result<Vec<FileInfo>> {
        Ok(self.db().files(report)?.into_iter().map(FileInfo::from).collect())
    }

    pub fn file_path(&self, id: i64) -> Result<PathBuf> {
        let path = PathBuf::from(self.db().file(id)?.path);
        if path.exists() {
            Ok(path)
        } else {
            Err(Error::msg("This file was moved or deleted. Create it again from its report."))
        }
    }

    /// Takes a file off the list. The file itself stays where it is.
    pub fn forget_file(&self, id: i64) -> Result<()> {
        self.db().forget_file(id)
    }
}

struct Gathered {
    template: Vec<u8>,
    main: (FormSchema, Vec<Value>),
    linked: Vec<(FormSchema, Vec<Value>)>,
    /// Their ids: the report's own form, then the linked ones.
    forms: Vec<String>,
    nepal: bool,
}

type FindPhoto<'a> = &'a dyn Fn(&Photo) -> Option<Vec<u8>>;

impl Gathered {
    fn source<'a>(&'a self, row: &'a ReportRow, photos: FindPhoto<'a>) -> Source<'a> {
        Source {
            template: &self.template,
            report_name: &row.name,
            design: &row.design,
            schema: &self.main.0,
            submissions: &self.main.1,
            linked: &self.linked,
            today: Local::now().date_naive(),
            nepal: self.nepal,
            photos,
        }
    }

    fn build(
        &self,
        row: &ReportRow,
        photos: FindPhoto,
        each: impl FnMut(Built, usize) -> Result<bool>,
    ) -> Result<Outcome> {
        build(&self.source(row, photos), each)
    }

    /// The form every photo came with.
    fn homes_of_photos(&self) -> HashMap<String, String> {
        let all = std::iter::once(&self.main.1).chain(self.linked.iter().map(|l| &l.1));
        all.zip(&self.forms)
            .flat_map(|(rows, form)| rows.iter().map(move |r| (r, form)))
            .flat_map(|(r, form)| r["_attachments"].as_array().into_iter().flatten().map(move |a| (a, form)))
            .filter_map(|(a, form)| Some((a["uid"].as_str()?.to_owned(), form.clone())))
            .collect()
    }

    /// Changes when any answer does.
    fn mark(&self) -> String {
        let mut hasher = DefaultHasher::new();
        for rows in std::iter::once(&self.main.1).chain(self.linked.iter().map(|l| &l.1)) {
            for row in rows {
                // Links to attachments are signed anew at every download.
                let answers: HashMap<_, _> =
                    row.as_object().into_iter().flatten().filter(|(k, _)| *k != "_attachments").collect();
                let mut keys: Vec<_> = answers.keys().collect();
                keys.sort();
                for k in keys {
                    (k, answers[*k].to_string()).hash(&mut hasher);
                }
            }
        }
        format!("{:016x}", hasher.finish())
    }
}

/// How a report is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// With new submissions. Odd answers are pointed out first.
    Download,
    /// From what was downloaded before. `checked`: someone saw the odd answers and goes on.
    Saved { checked: bool },
    /// By the clock, with nobody there to ask.
    Automatic,
}

/// A preview does not wait for hundreds of photos.
const PREVIEW_PHOTOS: usize = 24;

fn missing_photos(n: usize, row: &ReportRow) -> String {
    if row.design.word.is_some() {
        let photos = if n == 1 { "photo is" } else { "photos are" };
        return format!("{n} {photos} not on this computer, so the picture of your template is still there.");
    }
    let (photos, names) =
        if n == 1 { ("photo is", "its file name is") } else { ("photos are", "their file names are") };
    format!("{n} {photos} not on this computer, so {names} written instead.")
}

/// A form with its saved submissions, corrected.
fn load(db: &Db, uid: &str) -> Result<(FormSchema, Vec<Value>)> {
    let mut schema = db.schema(uid)?.unwrap_or_default();
    let mut rows = db.submissions(uid)?;
    let corrections = db.corrections(uid)?;
    let mine: Vec<(i64, &str, &str)> = corrections
        .iter()
        .filter(|c| c.key != LEFT_OUT)
        .map(|c| (c.submission, c.key.as_str(), c.value.as_str()))
        .collect();
    correct(&schema, &mut rows, &mine);
    schema.find_photos(&rows);
    Ok((schema, rows))
}

fn id_of(record: &Record) -> i64 {
    record.answers.get("_id").and_then(Value::as_i64).unwrap_or_default()
}

/// An answer as the page shows it.
fn read(record: &Record, field: &Field, language: usize) -> String {
    let date = if field.kind == FieldKind::Date { DateStyle::Iso } else { DateStyle::default() };
    let format = Format { date, ..Default::default() };
    write_answer(record, &field.key, Some(field), &format, language).into_text(Default::default())
}

/// What KoboToolbox has for a question; empty without an answer, none without the submission.
fn raw_answer(schema: &FormSchema, rows: &[Value], id: i64, key: &str) -> Option<String> {
    records(schema, rows).iter().find(|r| id_of(r) == id).map(|r| r.text(key).unwrap_or_default())
}

/// A typed answer the way the form would keep it.
fn checked_answer(field: &Field, typed: &str) -> Result<String> {
    if typed.is_empty() {
        return Ok(String::new());
    }
    let known = |code: &str| field.choices.is_empty() || field.choices.iter().any(|c| c.name == code);
    let choice = || Error::msg("Choose one of the answers of the form.");
    match field.kind {
        FieldKind::Number => {
            let number = crate::bs_date::to_ascii_digits(typed).replace(',', "");
            match number.trim().parse::<f64>() {
                Ok(n) if n.is_finite() => Ok(number.trim().to_owned()),
                _ => Err(Error::msg("Type a number.")),
            }
        }
        FieldKind::Date | FieldKind::DateTime => {
            parse_date(typed).map(|_| typed.to_owned()).ok_or_else(|| Error::msg("Choose a date."))
        }
        FieldKind::SelectOne => known(typed).then(|| typed.to_owned()).ok_or_else(choice),
        FieldKind::SelectMany => typed.split_whitespace().all(known).then(|| typed.to_owned()).ok_or_else(choice),
        FieldKind::Photo | FieldKind::Media | FieldKind::Location => {
            Err(Error::msg("This kind of answer can only be changed in KoboToolbox."))
        }
        FieldKind::Text | FieldKind::Calculated | FieldKind::Time => Ok(typed.to_owned()),
    }
}

/// Corrections of an answer that got yet another one in KoboToolbox afterwards.
fn changed_since(
    row: &ReportRow,
    (schema, corrected): &(FormSchema, Vec<Value>),
    before: &[Value],
    corrections: &[Correction],
) -> Vec<Finding> {
    if corrections.is_empty() {
        return vec![];
    }
    let language = row.design.language;
    let (now, before) = (records(schema, corrected), records(schema, before));
    let names = Names::new(schema, &[], &now.iter().collect::<Vec<_>>(), language);
    let one = |c: &Correction| -> Option<Finding> {
        let field = schema.field(&c.key)?;
        let mine = now.iter().find(|r| id_of(r) == c.submission)?;
        let theirs = before.iter().find(|r| id_of(r) == c.submission)?;
        let raw = theirs.text(&c.key).unwrap_or_default();
        if raw == c.was || raw == c.value {
            return None;
        }
        let text = read(theirs, field, language);
        Some(Finding {
            mark: mark(FindingKind::Changed, c.submission, &c.key, &format!("{raw}\n{}", c.value)),
            kind: FindingKind::Changed,
            submission: c.submission,
            who: names.of(mine),
            key: c.key.clone(),
            label: label(field, language),
            answer: read(mine, field, language),
            why: match text.is_empty() {
                true => "You corrected this. KoboToolbox has no answer now.".into(),
                false => format!("You corrected this. KoboToolbox has another answer now: “{text}”."),
            },
            correctable: false,
        })
    };
    corrections.iter().filter_map(one).collect()
}

impl From<&Backup> for BackupInfo {
    fn from(b: &Backup) -> Self {
        Self {
            saved_at: b.saved_at.clone(),
            reports: b.reports.iter().map(|r| r.name.clone()).collect(),
            corrections: b.corrections.len() as u32,
            facts: b.facts.len() as u32,
        }
    }
}

fn first_entry(record: &Record, repeat: &str) -> Option<Record> {
    let (key, value) =
        record.answers.iter().find(|(k, v)| v.is_array() && (*k == repeat || repeat.starts_with(&format!("{k}/"))))?;
    let entry = value.as_array()?.first()?.as_object()?;
    let inner = Record { answers: entry.clone(), submitted: record.submitted.clone() };
    if key == repeat { Some(inner) } else { first_entry(&inner, repeat) }
}

fn shorten(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > 60 { line.chars().take(59).chain(['…']).collect() } else { line }
}

fn checked_name(name: &str) -> Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    match name.chars().count() {
        0 => Err(Error::msg("Give the report a name.")),
        1..=120 => Ok(name),
        _ => Err(Error::msg("The name is too long.")),
    }
}

/// The form's first language with labels: some forms list an empty default one first.
fn default_language(schema: &FormSchema) -> usize {
    (0..schema.languages.len())
        .find(|&l| {
            schema.fields.iter().any(|f| !f.name.starts_with('_') && f.labels.get(l).is_some_and(Option::is_some))
        })
        .unwrap_or(0)
}

fn read_template(source: &TemplateSource) -> Result<(String, Vec<u8>)> {
    match source {
        TemplateSource::Path { path } => {
            let path = Path::new(path);
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // Excel and Word lock a file that is open, on Windows.
            let bytes = std::fs::read(path).map_err(|_| {
                Error::msg(format!(
                    "“{name}” could not be opened. If it is open in Excel or Word, close it and try again."
                ))
            })?;
            Ok((name, bytes))
        }
        TemplateSource::Data { name, data } => {
            use base64::Engine;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| Error::bad_template("it did not arrive whole"))?;
            Ok((name.clone(), bytes))
        }
    }
}

/// What someone chose, else what the clock says: no other country is 5:45 ahead.
fn is_nepal(db: &Db) -> Result<bool> {
    let here = || Local::now().offset().local_minus_utc() == (5 * 60 + 45) * 60;
    Ok(db.setting("nepal")?.map_or_else(here, |s| s == "yes"))
}

/// What the page draws of a template: the sheets of an Excel file, or a Word file.
fn look_at(template: &[u8], nepal: bool) -> Result<(Vec<SheetView>, Option<WordView>)> {
    let package = Package::open(template)?;
    if !package.is_word() {
        return Ok((Viewer::new(&package)?.sheets(&package)?, None));
    }
    let template = Template::open(template)?;
    if template.blanks.iter().all(|b| b.picture) {
        return Err(Error::NoBlanks);
    }
    Ok((vec![], Some(view_template(&template, nepal)?)))
}

/// The sheets of an Excel file as a design has them, with the columns that were added.
fn draw(template: &[u8], design: &Design) -> Result<Sheets> {
    let mut package = Package::open(template)?;
    if package.is_word() {
        return Ok(Sheets::default());
    }
    columns::add(&mut package, design)?;
    let sheets = Viewer::new(&package)?.sheets(&package)?;
    Ok(Sheets { layouts: sheets.iter().map(find_layouts).collect(), sheets })
}

/// A design for the blanks of a Word file cannot fill an Excel file, nor the other way round.
fn fits(template: &[u8], design: &Design) -> Result<()> {
    match (Package::open(template)?.is_word(), design.word.is_some()) {
        (true, false) => Err(Error::msg(
            "This report fills an Excel file. Choose an Excel file, or make a new report for the Word file.",
        )),
        (false, true) => Err(Error::msg(
            "This report fills a Word file. Choose a Word file, or make a new report for the Excel file.",
        )),
        _ => Ok(()),
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|_| Error::msg("The file could not be opened. It may have been moved or deleted."))
}

/// A file someone chose the place of. Never half a file there, also when the disk is full.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    let part = path.with_file_name(name);
    let done = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    Ok(done?)
}

/// Where the files of a report go. Several of them have a folder of their own.
fn folder_of(output: &Path, report: &ReportRow) -> PathBuf {
    match report.design.split {
        Split::OneFile => output.to_owned(),
        _ => output.join(safe_file_name(&report.name)),
    }
}

/// Never replaces a file: people fill in the ones they already have.
fn write_new(folder: &Path, name: &str, extension: &str, bytes: &[u8]) -> Result<PathBuf> {
    use std::io::Write;
    for n in 1..10_000 {
        let file = if n == 1 { format!("{name}.{extension}") } else { format!("{name} ({n}).{extension}") };
        let path = folder.join(file);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(bytes) {
                    drop(f);
                    let _ = std::fs::remove_file(&path);
                    return Err(e.into());
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(Error::msg(format!(
                    "The file could not be saved in {}. Choose another folder in Settings. ({e})",
                    folder.display()
                )));
            }
        }
    }
    Err(Error::msg("There are too many files with this name in the folder."))
}
