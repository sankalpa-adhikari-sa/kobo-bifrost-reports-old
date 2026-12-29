//! Everything the app can do, apart from how the page asks for it (commands.rs).

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, Local, SecondsFormat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::db::{Column, Db, FileRow, FormRow, ReportRow};
use crate::error::{Error, Result};
use crate::kobo::client::{Kobo, server_url};
use crate::kobo::form::FormSchema;
use crate::report::build::{Built, Outcome, Source, build, safe_file_name};
use crate::report::model::{Auto, DateStyle, Design, Format, Part, SheetDesign, Split};
use crate::report::suggest::{Layout, find_layout, format_for, suggest_sheet};
use crate::report::values::{Record, records, write_answer};
use crate::schedule::{Every, Schedule};
use crate::secrets::Secrets;
use crate::share::Shared;
use crate::xlsx::Package;
use crate::xlsx::view::{SheetView, Viewer};

pub struct Core {
    db: Mutex<Db>,
    secrets: Arc<Secrets>,
    client: Mutex<Option<Kobo>>,
    default_folder: PathBuf,
    /// One download or run at a time: a second click waits instead of doubling the work.
    working: tokio::sync::Mutex<()>,
    /// Someone asked to stop the run that is going on.
    stopped: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Status {
    pub connection: Option<Connection>,
    pub output_folder: String,
    /// Goes on working by the clock when its window is closed.
    pub background: bool,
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
}

/// A report someone shared, before it is added.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedReport {
    pub name: String,
    pub template_name: String,
    pub cells: u32,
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

/// An Excel file the person chose or dropped on the window.
#[derive(Debug, Clone, Deserialize, TS)]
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
    /// Cells that get an answer; a report without any is not ready.
    pub cells: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Report {
    pub info: ReportInfo,
    pub design: Design,
    pub sheets: Vec<SheetView>,
    /// Where the list of each sheet seems to be, in the order of `sheets`.
    pub layouts: Vec<Option<Layout>>,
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
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Preview {
    pub sheets: Vec<SheetView>,
    pub file_name: String,
    /// More files than the one shown would be made.
    pub more_files: bool,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Progress {
    /// Files are being written; before that, submissions are downloaded.
    pub writing: bool,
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
            cells: r.design.sheets.iter().map(|s| s.cells.len() as u32).sum(),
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
            db: Mutex::new(db),
            secrets: Arc::new(secrets),
            client: Mutex::new(None),
            default_folder,
            working: tokio::sync::Mutex::new(()),
            stopped: Arc::default(),
        }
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
        })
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
        let schema = db.schema(uid)?.ok_or_else(gone)?;
        let rows = db.submissions(uid)?;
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
        progress(Progress { writing: false, form_name: name.clone(), done: 0, total: form.submissions as usize });
        let rows = kobo
            .submissions(uid, |done, total| progress(Progress { writing: false, form_name: name.clone(), done, total }))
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
        let schema = db.schema(uid)?.unwrap_or_default();
        let rows = db.submissions(uid)?;
        drop(db);
        let fields: Vec<_> = schema.fields.iter().filter(|f| f.repeat.is_none()).collect();
        let as_text = Format { date: DateStyle::Iso, ..Default::default() };
        let rows = records(&schema, &rows)
            .iter()
            .rev()
            .map(|record| {
                fields
                    .iter()
                    .map(|f| {
                        let format =
                            if f.kind == crate::kobo::form::FieldKind::Date { &as_text } else { &Format::default() };
                        write_answer(record, &f.key, Some(f), format, language).into_text(Default::default())
                    })
                    .collect()
            })
            .collect();
        Ok(Answers { columns: fields.iter().map(|f| f.key.clone()).collect(), rows })
    }

    // ---- reports ----

    pub fn reports(&self) -> Result<Vec<ReportInfo>> {
        Ok(self.db().reports()?.iter().map(ReportInfo::from).collect())
    }

    /// Reads a chosen file and makes sure it can be used, without keeping it.
    pub fn inspect(&self, source: &TemplateSource) -> Result<Vec<SheetView>> {
        let (_, bytes) = read_template(source)?;
        let package = Package::open(&bytes)?;
        Viewer::new(&package)?.sheets(&package)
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
        let package = Package::open(&bytes)?;
        let sheets = Viewer::new(&package)?.sheets(&package)?;
        let schema = self.form(form_uid, false, progress).await?.schema;
        let mut design = Design {
            language: default_language(&schema),
            file_name: vec![
                Part::Text { text: format!("{name} ") },
                Part::Auto { what: Auto::Today, format: Format { date: DateStyle::Iso, ..Default::default() } },
            ],
            ..Default::default()
        };
        // The first sheet with a list; people add the others when they want them filled too.
        design.sheets = sheets
            .iter()
            .filter(|s| !s.hidden)
            .map(|s| suggest_sheet(s, &schema))
            .find(|d| !d.cells.is_empty())
            .into_iter()
            .collect();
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
            (db.report(id)?, db.template(id)?)
        };
        let package = Package::open(&template)?;
        let sheets = Viewer::new(&package)?.sheets(&package)?;
        let layouts = sheets.iter().map(find_layout).collect();
        Ok(Report { info: (&row).into(), design: row.design, sheets, layouts })
    }

    pub fn save_design(&self, id: i64, design: &Design) -> Result<()> {
        self.db().update_report(id, Column::Design, Some(&serde_json::to_string(design)?))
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

    pub fn replace_template(&self, id: i64, source: &TemplateSource) -> Result<()> {
        let (name, bytes) = read_template(source)?;
        let package = Package::open(&bytes)?;
        Viewer::new(&package)?.sheets(&package)?;
        self.db().set_template(id, &name, &bytes)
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

    /// Writes a report's setup to one file. The Excel template goes along as it is.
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
        Package::open(&template)?;
        let mine = self.refresh_forms().await?;
        let here = |uid: &str, name: &str| {
            let mut same = mine.iter().filter(|f| f.name == name);
            let only = same.next().filter(|_| same.next().is_none());
            mine.iter().find(|f| f.uid == uid).or(only).map(|f| f.uid.clone())
        };
        Ok(SharedReport {
            cells: shared.design.sheets.iter().map(|s| s.cells.len() as u32).sum(),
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
        Package::open(&template)?;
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

    /// The first guess for one more sheet of a report.
    pub fn suggest(&self, id: i64, sheet: &str) -> Result<SheetDesign> {
        let report = self.report(id)?;
        let view = report
            .sheets
            .iter()
            .find(|s| s.name == sheet)
            .ok_or_else(|| Error::msg("This sheet is not in the file."))?;
        let schema = self.db().schema(&report.info.form_uid)?.unwrap_or_default();
        Ok(suggest_sheet(view, &schema))
    }

    /// How an answer would best be written in a column, by what stands there in the template.
    pub fn suggest_format(
        &self,
        id: i64,
        sheet: &str,
        rows: (u32, u32),
        col: u32,
        field: (&str, &str),
    ) -> Result<Format> {
        let report = self.report(id)?;
        let Some(view) = report.sheets.iter().find(|s| s.name == sheet) else { return Ok(Format::default()) };
        let schema = self.db().schema(field.0)?.unwrap_or_default();
        Ok(format_for(schema.field(field.1), view, rows.0, rows.1, col))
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
        let load = |uid: &str| -> Result<(FormSchema, Vec<Value>)> {
            Ok((db.schema(uid)?.unwrap_or_default(), db.submissions(uid)?))
        };
        let main = load(uids[0])?;
        let linked = uids[1..].iter().map(|u| load(u)).collect::<Result<Vec<_>>>()?;
        Ok(Gathered { template: db.template(row.id)?, main, linked })
    }

    /// The first file as it would be made now, from a design that may not be saved yet.
    pub async fn preview(&self, id: i64, design: Design, progress: impl FnMut(Progress)) -> Result<Preview> {
        let mut row = self.db().report(id)?;
        row.design = design;
        let gathered = {
            let _one = self.working.lock().await;
            self.gather(&row, false, progress).await?
        };
        tokio::task::spawn_blocking(move || {
            let mut first = None;
            let outcome = gathered.build(&row, |file, _| {
                first = Some(file);
                Ok(false)
            })?;
            let Some(file) = first else {
                return Ok(Preview { sheets: vec![], file_name: String::new(), more_files: false, outcome });
            };
            let package = Package::open(&file.bytes)?;
            Ok(Preview {
                sheets: Viewer::new(&package)?.sheets(&package)?,
                file_name: format!("{}.{}", file.name, file.extension),
                more_files: file.submissions < outcome.used,
                outcome,
            })
        })
        .await
        .map_err(Error::other)?
    }

    /// Downloads new submissions and makes the files. `saved`: use what was downloaded before.
    pub async fn run(
        &self,
        id: i64,
        saved: bool,
        automatic: bool,
        mut progress: impl FnMut(Progress) + Send + 'static,
    ) -> Result<RunResult> {
        let _one = self.working.lock().await;
        self.stopped.store(false, Ordering::Relaxed);
        let row = Arc::new(self.db().report(id)?);
        if row.design.sheets.iter().all(|s| s.cells.is_empty()) {
            return Err(Error::msg(
                "This report is not set up yet. Choose which answers go into the Excel file first.",
            ));
        }
        let gathered = self.gather(&row, !saved, &mut progress).await?;
        let mark = gathered.mark();
        let schedule: Schedule = serde_json::from_str(&row.schedule).unwrap_or_default();
        if automatic && schedule.only_new && row.data_mark.as_deref() == Some(mark.as_str()) {
            return Ok(RunResult { files: vec![], outcome: Outcome::default() });
        }
        let folder = self.output_folder()?;
        let made = row.clone();
        let stopped = self.stopped.clone();
        let (paths, outcome, whole) = tokio::task::spawn_blocking(move || {
            let folder = match made.design.split {
                Split::OneFile => folder,
                _ => folder.join(safe_file_name(&made.name)),
            };
            let mut paths = Vec::new();
            let mut wanted = 0;
            let mut tell =
                |done, total| progress(Progress { writing: true, form_name: made.form_name.clone(), done, total });
            tell(0, 0);
            let mut outcome = gathered.build(&made, |file, total| {
                std::fs::create_dir_all(&folder)?;
                paths.push((write_new(&folder, &file.name, file.extension, &file.bytes)?, file.submissions));
                wanted = total;
                tell(paths.len(), total);
                Ok(!stopped.load(Ordering::Relaxed))
            })?;
            let whole = paths.len() == wanted;
            if !whole {
                outcome.warnings.push(format!("You stopped it. {} of {wanted} files were made.", paths.len()));
            }
            Ok::<_, Error>((paths, outcome, whole))
        })
        .await
        .map_err(Error::other)??;

        let db = self.db();
        let files = db.together(|| {
            let add = |(path, submissions): (PathBuf, usize)| {
                let file = db.add_file(&row, &path.to_string_lossy(), submissions as u32, automatic, &now())?;
                Ok(db.file(file)?.into())
            };
            paths.into_iter().map(add).collect::<Result<Vec<_>>>()
        })?;
        if whole {
            db.update_report(id, Column::DataMark, Some(&mark))?;
        }
        Ok(RunResult { files, outcome })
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
                info.cells > 0 && info.schedule.is_due(checked.map(|t| t.with_timezone(&Local)), now)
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
}

impl Gathered {
    fn build(&self, row: &ReportRow, each: impl FnMut(Built, usize) -> Result<bool>) -> Result<Outcome> {
        build(
            &Source {
                template: &self.template,
                report_name: &row.name,
                design: &row.design,
                schema: &self.main.0,
                submissions: &self.main.1,
                linked: &self.linked,
                today: Local::now().date_naive(),
            },
            each,
        )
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
            // Excel locks a file that is open, on Windows.
            let bytes = std::fs::read(path).map_err(|_| {
                Error::msg(format!("“{name}” could not be opened. If it is open in Excel, close it and try again."))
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

fn read_file(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|_| Error::msg("The file could not be opened. It may have been moved or deleted."))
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
