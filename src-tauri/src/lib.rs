pub mod ai;
mod background;
pub mod backup;
pub mod bs_date;
mod commands;
pub mod core;
pub mod db;
pub mod docx;
pub mod error;
pub mod kobo;
pub mod photo;
pub mod report;
pub mod schedule;
pub mod secrets;
pub mod share;
pub mod xlsx;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use ts_rs::TS;

use crate::core::{Core, FileInfo, Run};
use crate::error::Error;

/// Told to the page when a scheduled report had its turn.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Scheduled {
    pub report_name: String,
    pub files: Vec<FileInfo>,
    pub problem: Option<String>,
}

/// Where new files go until someone chooses another folder. One from the time when the app was called
/// something else stays in use, so all files are in one place.
fn files_folder(documents: &std::path::Path) -> std::path::PathBuf {
    let old = documents.join(background::OLD_NAME);
    if old.is_dir() { old } else { documents.join("Kobo Bifrost Reports") }
}

pub fn run() {
    tauri::Builder::default()
        // First, so a second start only brings the open window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| background::show_window(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![background::HIDDEN])))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let documents = app.path().document_dir().or_else(|_| app.path().home_dir())?;
            let core =
                Core::new(db::Db::open(&data.join("data.db"))?, secrets::Secrets::new(&data), files_folder(&documents));
            // To try the app without Anthropic. A finished app always asks the real one.
            #[cfg(debug_assertions)]
            let core = match std::env::var("KOBO_CLAUDE_SERVER") {
                Ok(server) => core.with_claude_at(server),
                Err(_) => core,
            };
            let core = Arc::new(core);
            app.manage(core.clone());
            let background = core.background();
            if background {
                background::show_tray(app.handle());
            }
            // After an update the app starts as it did before, but someone is waiting for it.
            let updated = core.first_start_of(&app.package_info().version.to_string())?;
            if updated {
                background::forget_old_name(app.handle(), background);
            }
            if updated || !background || !std::env::args().any(|a| a == background::HIDDEN) {
                background::show_window(app.handle());
            }
            tauri::async_runtime::spawn(keep_schedule(app.handle().clone(), core));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<Arc<Core>>().background()
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::connect,
            commands::disconnect,
            commands::open_token_page,
            commands::set_key,
            commands::forget_key,
            commands::open_key_page,
            commands::propose,
            commands::find_blanks,
            commands::put_blanks,
            commands::draft,
            commands::read_papers,
            commands::set_output_folder,
            commands::set_nepal,
            commands::set_background,
            commands::open_output_folder,
            commands::list_forms,
            commands::get_form,
            commands::get_answers,
            commands::inspect_template,
            commands::list_reports,
            commands::create_report,
            commands::get_report,
            commands::get_sheets,
            commands::save_design,
            commands::rename_report,
            commands::set_schedule,
            commands::replace_template,
            commands::find_fields,
            commands::duplicate_report,
            commands::share_report,
            commands::open_shared,
            commands::add_shared,
            commands::delete_report,
            commands::get_asks,
            commands::get_photo,
            commands::get_people,
            commands::get_person,
            commands::save_person,
            commands::make_documents,
            commands::check_report,
            commands::accept_findings,
            commands::get_submission,
            commands::correct_answer,
            commands::leave_out,
            commands::save_backup,
            commands::open_backup,
            commands::restore_backup,
            commands::suggest_sheet,
            commands::suggest_across,
            commands::suggest_format,
            commands::preview_report,
            commands::run_report,
            commands::stop_run,
            commands::list_files,
            commands::open_file,
            commands::show_file,
            commands::forget_file,
            commands::updates_itself,
            commands::open_downloads,
        ])
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|_app, _event| {
            // A click on its icon in the Dock.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                background::show_window(_app);
            }
        });
}

/// Makes the files of scheduled reports while the app is running, with or without its window.
async fn keep_schedule(app: AppHandle, core: Arc<Core>) {
    // Without internet a report keeps its turn, and is tried again a little later.
    let mut retry: HashMap<i64, Instant> = HashMap::new();
    loop {
        tokio::time::sleep(Duration::from_secs(20)).await;
        let due = core.due(Local::now()).unwrap_or_default();
        for report in due {
            if retry.get(&report.id).is_some_and(|t| *t > Instant::now()) {
                continue;
            }
            let (files, problem) = match core.run(report.id, Run::Automatic, |_| {}).await {
                Ok(result) => (result.files, None),
                Err(Error::Offline(why)) => {
                    log::info!("{}: {why}", report.name);
                    retry.insert(report.id, Instant::now() + Duration::from_secs(600));
                    continue;
                }
                Err(e) => (vec![], Some(e.to_string())),
            };
            retry.remove(&report.id);
            if let Err(e) = core.mark_checked(report.id) {
                log::warn!("{e}");
            }
            if !files.is_empty() || problem.is_some() {
                let done = Scheduled { report_name: report.name, files, problem };
                background::tell(&app, &done);
                let _ = app.emit("scheduled", done);
            }
        }
    }
}
