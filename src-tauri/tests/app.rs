//! The whole way from a token to a file, against a small stand-in for a Kobo server.
// Only here can the password store be left out, so a test never touches a real one.
#![cfg(target_os = "linux")]

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use kobo_excel_builder_lib::core::{Core, TemplateSource};
use kobo_excel_builder_lib::db::Db;
use kobo_excel_builder_lib::error::Error;
use kobo_excel_builder_lib::report::model::{Link, Part, Split};
use kobo_excel_builder_lib::schedule::{Every, Schedule};
use kobo_excel_builder_lib::secrets::Secrets;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TOKEN: &str = "secret123";

#[derive(Default)]
struct Server {
    rows: Mutex<Vec<Value>>,
    down: AtomicBool,
    busy_once: AtomicBool,
    pages: AtomicUsize,
}

impl Server {
    fn answer(&self, host: &str, target: &str, authorized: bool) -> (u16, String) {
        let url = url::Url::parse(&format!("http://{host}{target}")).unwrap();
        let query = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
        if !authorized {
            return (401, json!({"detail": "Invalid token."}).to_string());
        }
        if self.busy_once.swap(false, Ordering::SeqCst) {
            return (503, String::new());
        }
        let form = json!({
            "uid": "aForm1", "name": "नमुना फारम", "owner__username": "office", "has_deployment": true,
            "deployment__active": true, "deployment__submission_count": 3, "deployment__last_submission_time": null,
            "content": {
                "translations": [null],
                "survey": [
                    {"type": "text", "name": "name", "label": ["आवेदकको नाम"]},
                    {"type": "text", "name": "address", "label": ["ठेगाना"]},
                    {"type": "integer", "name": "budget", "label": ["बजेट"]},
                    {"type": "select_one_from_file", "file": "marks.csv", "name": "mark", "label": ["कैफियत"]},
                ],
            },
        });
        let body = match url.path() {
            "/me/" => json!({"username": "office"}),
            "/api/v2/assets/" => {
                json!({"count": 2, "results": [form, {"uid": "draft", "name": "x", "has_deployment": false}]})
            }
            "/api/v2/assets/aForm1/" => form,
            "/api/v2/assets/aForm1/files/" => json!({"results": [
                {"metadata": {"filename": "marks.csv"}, "content": format!("http://{host}/file.csv")},
            ]}),
            "/file.csv" => return (200, "name,label\ngood,राम्रो\n".into()),
            "/api/v2/assets/aForm1/data/" => {
                self.pages.fetch_add(1, Ordering::SeqCst);
                let rows = self.rows.lock().unwrap();
                let start: usize = query("start").unwrap().parse().unwrap();
                // A server may give fewer than asked for.
                let page: Vec<_> = rows.iter().skip(start).take(2).collect();
                json!({"count": rows.len(), "results": page})
            }
            _ => return (404, "{}".into()),
        };
        (200, body.to_string())
    }
}

async fn start() -> (Arc<Server>, String) {
    let server = Arc::new(Server::default());
    *server.rows.lock().unwrap() = (1..=3).map(row).collect();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let (shared, address) = (server.clone(), host.clone());
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            if shared.down.load(Ordering::SeqCst) {
                continue;
            }
            let (server, host) = (shared.clone(), host.clone());
            tokio::spawn(async move {
                let mut text = Vec::new();
                let mut part = [0; 4096];
                while !text.windows(4).any(|w| w == b"\r\n\r\n") {
                    match socket.read(&mut part).await {
                        Ok(n) if n > 0 => text.extend(&part[..n]),
                        _ => return,
                    }
                }
                let text = String::from_utf8_lossy(&text).to_string();
                let target = text.split(' ').nth(1).unwrap();
                let authorized = text.to_lowercase().contains(&format!("authorization: token {TOKEN}"));
                let (status, body) = server.answer(&host, target, authorized);
                let head =
                    format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = socket.write_all((head + &body).as_bytes()).await;
            });
        }
    });
    (server, format!("http://{address}"))
}

fn row(i: usize) -> Value {
    json!({"_id": i, "_submission_time": format!("2026-12-{i:02}T00:00:00"), "name": format!("व्यक्ति {i}"),
        "address": "बाँके", "budget": (i * 100).to_string(), "mark": "good", "_attachments": [{"download_url": i}]})
}

fn app(dir: &std::path::Path) -> Core {
    // No password store in tests: a made-up address for it makes the file take over.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent") };
    Core::new(Db::open(&dir.join("data.db")).unwrap(), Secrets::new(dir), dir.join("out"))
}

fn template() -> TemplateSource {
    TemplateSource::Path { path: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/office.xlsx").into() }
}

#[tokio::test(flavor = "multi_thread")]
async fn from_a_token_to_a_file() {
    let (server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());

    assert!(matches!(app.refresh_forms().await, Err(Error::NotConnected)));
    assert!(matches!(app.connect(&address, "wrong").await, Err(Error::BadToken)));
    assert!(app.status().unwrap().connection.is_none());
    server.busy_once.store(true, Ordering::SeqCst);
    let connection = app.connect(&address, &format!(" {TOKEN}\n")).await.unwrap();
    assert_eq!((connection.username.as_str(), connection.in_password_store), ("office", false));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(dir.path().join("token")).unwrap().permissions().mode() & 0o777, 0o600);

    let forms = app.refresh_forms().await.unwrap();
    assert_eq!(forms.iter().map(|f| f.uid.as_str()).collect::<Vec<_>>(), ["aForm1"], "drafts have no answers");

    let mut seen = Vec::new();
    let id = app.create_report(" नमुना ", "aForm1", &template(), |p| seen.push((p.done, p.total))).await.unwrap();
    assert_eq!(seen.last(), Some(&(3, 3)));
    let form = app.form("aForm1", false, |_| {}).await.unwrap();
    assert_eq!(form.samples["mark"], "राम्रो", "choices come from the form's file");

    let report = app.report(id).unwrap();
    assert_eq!((report.info.name.as_str(), report.design.sheets.len()), ("नमुना", 1));
    let preview = app.preview(id, report.design.clone(), |_| {}).await.unwrap();
    assert_eq!(preview.sheets[0].text(8, 2), "व्यक्ति 2");

    let made = app.run(id, false, false, |_| {}).await.unwrap();
    assert_eq!((made.files.len(), made.outcome.used), (1, 3));
    assert!(std::path::Path::new(&made.files[0].folder).join(&made.files[0].name).exists());
    let again = app.run(id, false, false, |_| {}).await.unwrap();
    assert!(again.files[0].name.ends_with("(2).xlsx"), "{}", again.files[0].name);

    // By itself: nothing new, then something new.
    app.set_schedule(id, &Schedule { every: Every::Day, time: "00:00".into(), only_new: true, weekday: 0 }).unwrap();
    assert!(app.due(chrono::Local::now()).unwrap().is_empty());
    assert_eq!(app.due(chrono::Local::now() + chrono::TimeDelta::days(1)).unwrap().len(), 1);
    assert!(app.run(id, false, true, |_| {}).await.unwrap().files.is_empty());
    server.rows.lock().unwrap()[0]["budget"] = json!("5");
    let new = app.run(id, false, true, |_| {}).await.unwrap();
    assert!(new.files[0].automatic);

    // Without internet the saved answers still work.
    server.down.store(true, Ordering::SeqCst);
    assert!(matches!(app.run(id, false, false, |_| {}).await, Err(Error::Offline(_))));
    assert_eq!(app.run(id, true, false, |_| {}).await.unwrap().outcome.used, 3);
    assert_eq!(app.files(Some(id)).unwrap().len(), 4);

    app.disconnect().await.unwrap();
    assert!(!dir.path().join("token").exists());
    assert!(app.answers("aForm1", 0).unwrap().rows.is_empty());
    assert_eq!(app.reports().unwrap().len(), 1, "reports stay");
    let raw = std::fs::read(dir.path().join("data.db")).unwrap();
    assert!(!raw.windows(6).any(|w| w == "बाँ".as_bytes()), "removed answers are gone from the file");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_colleague_gets_the_same_report() {
    let (_server, address) = start().await;
    let (mine, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (me, colleague) = (app(mine.path()), app(theirs.path()));
    me.connect(&address, TOKEN).await.unwrap();
    let id = me.create_report("नमुना", "aForm1", &template(), |_| {}).await.unwrap();
    me.set_schedule(id, &Schedule { every: Every::Day, time: "00:00".into(), only_new: true, weekday: 0 }).unwrap();
    let file = mine.path().join("x.koboreport");
    me.share_report(id, &file).unwrap();

    assert!(matches!(colleague.open_shared(&file).await, Err(Error::NotConnected)));
    colleague.connect(&address, TOKEN).await.unwrap();
    let shared = colleague.open_shared(&file).await.unwrap();
    assert_eq!((shared.name.as_str(), shared.forms.len()), ("नमुना", 1));
    assert_eq!(shared.forms[0].here.as_deref(), Some("aForm1"));
    let same = |to: &str| HashMap::from([("aForm1".to_owned(), to.to_owned())]);
    assert!(colleague.add_shared(&file, "b", &HashMap::new(), |_| {}).await.is_err(), "no form chosen");
    assert!(colleague.add_shared(&file, "b", &same("aNone"), |_| {}).await.is_err(), "no such form");
    assert!(colleague.reports().unwrap().is_empty(), "nothing half added");
    let new = colleague.add_shared(&file, "b", &same("aForm1"), |_| {}).await.unwrap();
    let (before, after) = (me.report(id).unwrap(), colleague.report(new).unwrap());
    assert_eq!(serde_json::to_value(&after.design).unwrap(), serde_json::to_value(&before.design).unwrap());
    assert_eq!(after.info.schedule.every, Every::Never, "each person chooses that");
    assert_eq!(colleague.run(new, true, false, |_| {}).await.unwrap().outcome.used, 3);

    assert!(me.open_shared(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/office.xlsx").as_ref()).await.is_err());
    assert!(!me.background() && me.first_start_of("1").unwrap() && !me.first_start_of("1").unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn many_files_can_be_stopped() {
    let (_server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = Arc::new(app(dir.path()));
    app.connect(&address, TOKEN).await.unwrap();
    let id = app.create_report("x", "aForm1", &template(), |_| {}).await.unwrap();
    let mut design = app.report(id).unwrap().design;
    design.split = Split::PerSubmission;
    app.save_design(id, &design).unwrap();

    let (seen, core) = (Arc::new(Mutex::new(vec![])), app.clone());
    let seen_too = seen.clone();
    let made = app
        .run(id, true, false, move |p| {
            assert!(p.writing);
            seen_too.lock().unwrap().push((p.done, p.total));
            if p.done == 2 {
                core.stop_run();
            }
        })
        .await
        .unwrap();
    assert_eq!(*seen.lock().unwrap(), [(0, 0), (1, 3), (2, 3)]);
    assert_eq!((made.files.len(), app.files(Some(id)).unwrap().len()), (2, 2), "what was made stays");
    assert_eq!(made.outcome.warnings, ["You stopped it. 2 of 3 files were made."]);
    let rest = app.run(id, true, false, |_| {}).await.unwrap();
    assert_eq!((rest.files.len(), rest.outcome.warnings.len()), (3, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_of_another_form() {
    let (_server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());
    app.connect(&address, TOKEN).await.unwrap();
    let id = app.create_report("x", "aForm1", &template(), |_| {}).await.unwrap();
    let mut design = app.report(id).unwrap().design;
    design.links = vec![Link {
        id: "l1".into(),
        form_uid: "aForm1".into(),
        form_name: "x".into(),
        this_key: "name".into(),
        other_key: "name".into(),
    }];
    let part = Part::Field { key: "l1:budget".into(), format: Default::default() };
    design.sheets[0].cells.get_mut("C7").unwrap().parts = vec![part];
    app.save_design(id, &design).unwrap();
    let copy = app.duplicate_report(id).unwrap();
    let preview = app.preview(copy, app.report(copy).unwrap().design, |_| {}).await.unwrap();
    assert_eq!(preview.sheets[0].text(9, 3), "300");
}
