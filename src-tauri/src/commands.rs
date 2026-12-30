//! What the page can ask for. Each command only passes the question on to `Core`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::utils::{config::BundleType, platform::bundle_type};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::ai::KEY_PAGE;
use crate::core::*;
use crate::error::{Error, Result};
use crate::report::model::{Design, Format, SheetDesign};
use crate::schedule::Schedule;

type App<'a> = State<'a, Arc<Core>>;

fn report_to(channel: Channel<Progress>) -> impl FnMut(Progress) + Send + 'static {
    move |p| {
        // The page may have moved on; the work goes on without it.
        let _ = channel.send(p);
    }
}

#[tauri::command]
pub fn status(core: App) -> Result<Status> {
    core.status()
}

#[tauri::command]
pub async fn connect(core: App<'_>, server: String, token: String) -> Result<Connection> {
    core.connect(&server, &token).await
}

#[tauri::command]
pub async fn disconnect(core: App<'_>) -> Result<()> {
    core.disconnect().await
}

#[tauri::command]
pub fn open_token_page(app: AppHandle, server: String) -> Result<()> {
    app.opener().open_url(Core::token_page(&server)?, None::<&str>).map_err(Error::other)
}

#[tauri::command]
pub async fn set_key(core: App<'_>, key: String) -> Result<ClaudeKey> {
    core.set_key(&key).await
}

#[tauri::command]
pub async fn forget_key(core: App<'_>) -> Result<()> {
    core.forget_key().await
}

#[tauri::command]
pub fn open_key_page(app: AppHandle) -> Result<()> {
    app.opener().open_url(KEY_PAGE, None::<&str>).map_err(Error::other)
}

#[tauri::command]
pub async fn propose(core: App<'_>, id: i64, design: Design, sheet: Option<String>) -> Result<Proposals> {
    core.propose(id, design, sheet.as_deref()).await
}

#[tauri::command]
pub async fn find_blanks(
    core: App<'_>,
    source: TemplateSource,
    form_uid: String,
    progress: Channel<Progress>,
) -> Result<Vec<NewBlank>> {
    core.find_blanks(&source, &form_uid, report_to(progress)).await
}

#[tauri::command(async)]
pub fn put_blanks(source: TemplateSource, blanks: Vec<NewBlank>) -> Result<TemplateSource> {
    Core::put_blanks(&source, blanks)
}

#[tauri::command]
pub async fn draft(core: App<'_>, wish: DraftWish) -> Result<Drafted> {
    core.draft(wish).await
}

#[tauri::command]
pub async fn read_papers(core: App<'_>, files: Vec<String>, fields: Vec<WantedField>) -> Result<Vec<FoundField>> {
    core.read_papers(&files, fields).await
}

#[tauri::command]
pub fn set_output_folder(core: App, folder: String) -> Result<()> {
    core.set_output_folder(&folder)
}

#[tauri::command]
pub fn set_nepal(core: App, on: bool) -> Result<()> {
    core.set_nepal(on)
}

#[tauri::command]
pub fn set_background(app: AppHandle, core: App, on: bool) -> Result<()> {
    crate::background::set(&app, on)?;
    core.set_background(on)
}

#[tauri::command]
pub fn open_output_folder(app: AppHandle, core: App) -> Result<()> {
    let folder = core.output_folder()?;
    std::fs::create_dir_all(&folder)?;
    app.opener().open_path(folder.to_string_lossy(), None::<&str>).map_err(Error::other)
}

#[tauri::command]
pub async fn list_forms(core: App<'_>, refresh: bool) -> Result<Vec<FormInfo>> {
    if refresh { core.refresh_forms().await } else { core.saved_forms() }
}

#[tauri::command]
pub async fn get_form(core: App<'_>, uid: String, refresh: bool, progress: Channel<Progress>) -> Result<FormDetail> {
    core.form(&uid, refresh, report_to(progress)).await
}

#[tauri::command(async)]
pub fn get_answers(core: App, uid: String, language: usize) -> Result<Answers> {
    core.answers(&uid, language)
}

#[tauri::command(async)]
pub fn inspect_template(core: App, source: TemplateSource) -> Result<()> {
    core.inspect(&source)
}

#[tauri::command]
pub fn list_reports(core: App) -> Result<Vec<ReportInfo>> {
    core.reports()
}

#[tauri::command]
pub async fn create_report(
    core: App<'_>,
    name: String,
    form_uid: String,
    source: TemplateSource,
    progress: Channel<Progress>,
) -> Result<i64> {
    core.create_report(&name, &form_uid, &source, report_to(progress)).await
}

#[tauri::command(async)]
pub fn get_report(core: App, id: i64) -> Result<Report> {
    core.report(id)
}

#[tauri::command(async)]
pub fn get_sheets(core: App, id: i64, design: Design) -> Result<Sheets> {
    core.sheets(id, &design)
}

#[tauri::command]
pub fn save_design(core: App, id: i64, design: Design) -> Result<()> {
    core.save_design(id, &design)
}

#[tauri::command]
pub fn rename_report(core: App, id: i64, name: String) -> Result<()> {
    core.rename_report(id, &name)
}

#[tauri::command]
pub fn set_schedule(core: App, id: i64, schedule: Schedule) -> Result<()> {
    core.set_schedule(id, &schedule)
}

#[tauri::command(async)]
pub fn replace_template(core: App, id: i64, source: TemplateSource) -> Result<Design> {
    core.replace_template(id, &source)
}

#[tauri::command(async)]
pub fn find_fields(
    core: App,
    id: i64,
    design: Design,
    marks: (String, String),
    cell: Option<(String, String)>,
) -> Result<Design> {
    core.find_fields(id, design, marks, cell.as_ref().map(|(sheet, cell)| (sheet.as_str(), cell.as_str())))
}

#[tauri::command]
pub fn duplicate_report(core: App, id: i64) -> Result<i64> {
    core.duplicate_report(id)
}

#[tauri::command(async)]
pub fn share_report(core: App, id: i64, path: String) -> Result<()> {
    core.share_report(id, Path::new(&path))
}

#[tauri::command]
pub async fn open_shared(core: App<'_>, path: String) -> Result<SharedReport> {
    core.open_shared(Path::new(&path)).await
}

#[tauri::command]
pub async fn add_shared(
    core: App<'_>,
    path: String,
    name: String,
    forms: HashMap<String, String>,
    progress: Channel<Progress>,
) -> Result<i64> {
    core.add_shared(Path::new(&path), &name, &forms, report_to(progress)).await
}

#[tauri::command]
pub fn delete_report(core: App, id: i64) -> Result<()> {
    core.delete_report(id)
}

#[tauri::command(async)]
pub fn suggest_sheet(core: App, id: i64, sheet: String, row: Option<u32>) -> Result<SheetDesign> {
    core.suggest(id, &sheet, row)
}

#[tauri::command(async)]
pub fn suggest_across(core: App, id: i64, sheet: String, row: u32, col: Option<u32>) -> Result<SheetDesign> {
    core.suggest_across(id, &sheet, row, col)
}

#[tauri::command(async)]
pub fn suggest_format(
    core: App,
    id: i64,
    sheet: String,
    rows: (u32, u32),
    cols: (u32, u32),
    form_uid: String,
    key: String,
) -> Result<Format> {
    core.suggest_format(id, &sheet, rows, cols, (&form_uid, &key))
}

#[tauri::command]
pub async fn preview_report(core: App<'_>, id: i64, design: Design, progress: Channel<Progress>) -> Result<Preview> {
    core.preview(id, design, report_to(progress)).await
}

#[tauri::command]
pub async fn run_report(
    core: App<'_>,
    id: i64,
    saved: bool,
    checked: bool,
    progress: Channel<Progress>,
) -> Result<RunResult> {
    core.run(id, if saved { Run::Saved { checked } } else { Run::Download }, report_to(progress)).await
}

#[tauri::command]
pub async fn get_asks(
    core: App<'_>,
    id: i64,
    design: Design,
    refresh: bool,
    progress: Channel<Progress>,
) -> Result<Asked> {
    core.asks(id, design, refresh, report_to(progress)).await
}

#[tauri::command]
pub async fn get_people(core: App<'_>, uid: String, progress: Channel<Progress>) -> Result<People> {
    core.people(&uid, report_to(progress)).await
}

#[tauri::command]
pub async fn get_person(core: App<'_>, uid: String, id: i64, progress: Channel<Progress>) -> Result<Person> {
    core.person(&uid, id, report_to(progress)).await
}

#[tauri::command(async)]
pub fn save_person(core: App, uid: String, id: i64, texts: PersonTexts) -> Result<()> {
    core.save_person(&uid, id, &texts)
}

#[tauri::command]
pub async fn make_documents(
    core: App<'_>,
    uid: String,
    id: i64,
    reports: Vec<i64>,
    progress: Channel<Progress>,
) -> Result<RunResult> {
    core.make_documents(&uid, id, &reports, report_to(progress)).await
}

#[tauri::command]
pub async fn get_photo(core: App<'_>, id: i64, photo: String) -> Result<Option<String>> {
    core.photo(id, &photo).await
}

#[tauri::command]
pub async fn check_report(core: App<'_>, id: i64, progress: Channel<Progress>) -> Result<Checked> {
    core.check(id, report_to(progress)).await
}

#[tauri::command]
pub fn accept_findings(core: App, id: i64, marks: Vec<String>, on: bool) -> Result<()> {
    core.accept(id, &marks, on)
}

#[tauri::command(async)]
pub fn get_submission(core: App, uid: String, id: i64, language: usize) -> Result<Submission> {
    core.submission(&uid, id, language)
}

#[tauri::command(async)]
pub fn correct_answer(core: App, uid: String, id: i64, key: String, value: Option<String>) -> Result<()> {
    core.correct_answer(&uid, id, &key, value.as_deref())
}

#[tauri::command]
pub fn leave_out(core: App, uid: String, id: i64, on: bool) -> Result<()> {
    core.leave_out(&uid, id, on)
}

#[tauri::command(async)]
pub fn save_backup(core: App, path: String) -> Result<BackupInfo> {
    core.save_backup(Path::new(&path))
}

#[tauri::command(async)]
pub fn open_backup(core: App, path: String) -> Result<BackupInfo> {
    core.open_backup(Path::new(&path))
}

#[tauri::command(async)]
pub fn restore_backup(core: App, path: String) -> Result<BackupInfo> {
    core.restore_backup(Path::new(&path))
}

#[tauri::command]
pub fn stop_run(core: App) {
    core.stop_run();
}

#[tauri::command]
pub fn list_files(core: App, report: Option<i64>) -> Result<Vec<FileInfo>> {
    core.files(report)
}

#[tauri::command]
pub fn open_file(app: AppHandle, core: App, id: i64) -> Result<()> {
    app.opener().open_path(core.file_path(id)?.to_string_lossy(), None::<&str>).map_err(Error::other)
}

#[tauri::command]
pub fn show_file(app: AppHandle, core: App, id: i64) -> Result<()> {
    app.opener().reveal_item_in_dir(core.file_path(id)?).map_err(Error::other)
}

#[tauri::command]
pub fn forget_file(core: App, id: i64) -> Result<()> {
    core.forget_file(id)
}

/// Not when pacman installed the app, on Arch Linux: only pacman may replace its files.
#[tauri::command]
pub fn updates_itself() -> bool {
    bundle_type() != Some(BundleType::Pacman)
}

#[tauri::command]
pub fn open_downloads(app: AppHandle) -> Result<()> {
    let project = app.config().bundle.homepage.as_deref().unwrap_or_default();
    app.opener().open_url(format!("{project}/releases/latest"), None::<&str>).map_err(Error::other)
}
