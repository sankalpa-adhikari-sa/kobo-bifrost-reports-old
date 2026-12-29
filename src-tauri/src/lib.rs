pub mod bs_date;
mod commands;
pub mod core;
pub mod db;
pub mod error;
pub mod kobo;
pub mod report;
pub mod schedule;
pub mod secrets;
pub mod xlsx;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::core::{Core, FileInfo};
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

pub fn run() {
    tauri::Builder::default()
        // First, so a second start only brings the open window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let documents = app.path().document_dir().or_else(|_| app.path().home_dir())?;
            let core = Arc::new(Core::new(
                db::Db::open(&data.join("data.db"))?,
                secrets::Secrets::new(&data),
                documents.join("Kobo Excel Builder"),
            ));
            app.manage(core.clone());
            tauri::async_runtime::spawn(keep_schedule(app.handle().clone(), core));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::connect,
            commands::disconnect,
            commands::open_token_page,
            commands::set_output_folder,
            commands::open_output_folder,
            commands::list_forms,
            commands::get_form,
            commands::get_answers,
            commands::inspect_template,
            commands::list_reports,
            commands::create_report,
            commands::get_report,
            commands::save_design,
            commands::rename_report,
            commands::set_schedule,
            commands::replace_template,
            commands::duplicate_report,
            commands::delete_report,
            commands::suggest_sheet,
            commands::suggest_format,
            commands::preview_report,
            commands::run_report,
            commands::stop_run,
            commands::list_files,
            commands::open_file,
            commands::show_file,
            commands::forget_file,
        ])
        .run(tauri::generate_context!())
        .expect("the app could not start");
}

/// Makes the files of scheduled reports while the app is open.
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
            let (files, problem) = match core.run(report.id, false, true, |_| {}).await {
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
                let _ = app.emit("scheduled", Scheduled { report_name: report.name, files, problem });
            }
        }
    }
}
