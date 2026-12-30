//! The whole way from a token to a file, against a small stand-in for a Kobo server.
// Only here can the password store be left out, so a test never touches a real one.
#![cfg(target_os = "linux")]

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use kobo_bifrost_reports_lib::core::{Core, Person, Run, Stage, TemplateSource};
use kobo_bifrost_reports_lib::db::Db;
use kobo_bifrost_reports_lib::error::Error;
use kobo_bifrost_reports_lib::report::model::{Across, AddedColumn, CellContent, Design, Format, Link, Part, Split};
use kobo_bifrost_reports_lib::schedule::{Every, Schedule};
use kobo_bifrost_reports_lib::secrets::Secrets;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

mod docx;
mod office;

const TOKEN: &str = "secret123";

#[derive(Default)]
struct Server {
    rows: Mutex<Vec<Value>>,
    down: AtomicBool,
    busy_once: AtomicBool,
    pages: AtomicUsize,
    photos: AtomicUsize,
}

impl Server {
    fn answer(&self, host: &str, target: &str, authorized: bool) -> (u16, Vec<u8>) {
        if target.starts_with("/api/v2/photo/") && authorized {
            self.photos.fetch_add(1, Ordering::SeqCst);
            return if target.ends_with("lost.jpg") { (404, vec![]) } else { (200, photo()) };
        }
        let (status, text) = self.text(host, target, authorized);
        (status, text.into_bytes())
    }

    fn text(&self, host: &str, target: &str, authorized: bool) -> (u16, String) {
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
                    {"type": "image", "name": "photo", "label": ["फोटो"]},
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
                let _ = socket.write_all(&[head.as_bytes(), &body].concat()).await;
            });
        }
    });
    (server, format!("http://{address}"))
}

fn row(i: usize) -> Value {
    json!({"_id": i, "_submission_time": format!("2026-12-{i:02}T00:00:00"), "name": format!("व्यक्ति {i}"),
        "address": "पहिलो गाउँ", "budget": (i * 100).to_string(), "mark": "good", "_attachments": [{"download_url": i}]})
}

fn photo() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let picture = image::RgbImage::from_fn(800, 600, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90]));
    picture.write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn with_photo(mut row: Value, address: &str, name: &str) -> Value {
    row["photo"] = json!(name);
    row["_attachments"] = json!([{"uid": format!("att{}", row["_id"]), "question_xpath": "photo", "mimetype": "image/jpeg",
        "media_file_basename": name, "is_deleted": false, "download_url": format!("{address}/api/v2/photo/{name}"),
        "download_large_url": format!("{address}/api/v2/photo/large-{name}")}]);
    row
}

fn field(key: &str, format: Format) -> CellContent {
    CellContent::of(vec![Part::Field { key: key.into(), format }])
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

    let made = app.run(id, Run::Download, |_| {}).await.unwrap();
    assert_eq!((made.files.len(), made.outcome.used), (1, 3));
    assert!(std::path::Path::new(&made.files[0].folder).join(&made.files[0].name).exists());
    let again = app.run(id, Run::Download, |_| {}).await.unwrap();
    assert!(again.files[0].name.ends_with("(2).xlsx"), "{}", again.files[0].name);

    // By itself: nothing new, then something new.
    app.set_schedule(id, &Schedule { every: Every::Day, time: "00:00".into(), only_new: true, weekday: 0 }).unwrap();
    assert!(app.due(chrono::Local::now()).unwrap().is_empty());
    assert_eq!(app.due(chrono::Local::now() + chrono::TimeDelta::days(1)).unwrap().len(), 1);
    assert!(app.run(id, Run::Automatic, |_| {}).await.unwrap().files.is_empty());
    server.rows.lock().unwrap()[0]["budget"] = json!("5");
    let new = app.run(id, Run::Automatic, |_| {}).await.unwrap();
    assert!(new.files[0].automatic);

    // Without internet the saved answers still work.
    server.down.store(true, Ordering::SeqCst);
    assert!(matches!(app.run(id, Run::Download, |_| {}).await, Err(Error::Offline(_))));
    assert_eq!(app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap().outcome.used, 3);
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
    assert_eq!(colleague.run(new, Run::Saved { checked: true }, |_| {}).await.unwrap().outcome.used, 3);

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
        .run(id, Run::Saved { checked: true }, move |p| {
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
    let rest = app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap();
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

#[tokio::test(flavor = "multi_thread")]
async fn an_added_column_is_part_of_the_setup() {
    let (_server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());
    app.connect(&address, TOKEN).await.unwrap();
    let id = app.create_report("x", "aForm1", &template(), |_| {}).await.unwrap();
    let before = app.report(id).unwrap();
    let mut design = before.design.clone();
    design.sheets[0].added = vec![AddedColumn { col: 10, like_next: false }];
    let heading = CellContent::of(vec![Part::Text { text: "थप".into() }]);
    design.sheets[0].cells.extend([("J5".into(), heading), ("J7".into(), field("budget", Format::default()))]);

    // It is drawn before it is saved, with the title over it too.
    let drawn = app.sheets(id, &design).unwrap();
    assert_eq!((drawn.sheets[0].columns.len(), drawn.sheets[0].text(5, 10)), (10, "थप"));
    assert_eq!((drawn.sheets[0].cell(1, 1).unwrap().span, &drawn.layouts[0]), (Some((10, 1)), &before.layouts[0]));
    assert_eq!(app.report(id).unwrap().sheets[0].columns.len(), 9);

    app.save_design(id, &design).unwrap();
    assert_eq!(app.report(id).unwrap().sheets[0].columns.len(), 10);
    // A guess for the whole sheet keeps it. A copy and a shared report have it as well.
    assert_eq!(app.suggest(id, &design.sheets[0].name, None).unwrap().added, design.sheets[0].added);
    // A list that grows to the right, beside the title of its row and written like the old entries.
    let right = app.suggest_across(id, "Right", 5, None).unwrap();
    let across = Across { col: 2, last_col: 3, ..Default::default() };
    assert_eq!((right.lists[0].row, right.lists[0].last_row, right.lists[0].across), (3, 7, Some(across)));
    assert!(app.suggest_format(id, "Right", (5, 5), (2, 3), ("aForm1", "photo")).is_ok_and(|f| !f.photo));
    let shared = dir.path().join("x.koboreport");
    app.share_report(id, &shared).unwrap();
    let forms = HashMap::from([("aForm1".to_owned(), "aForm1".to_owned())]);
    let other = app.add_shared(&shared, "y", &forms, |_| {}).await.unwrap();
    for report in [app.duplicate_report(id).unwrap(), other] {
        let preview = app.preview(report, app.report(report).unwrap().design, |_| {}).await.unwrap();
        assert_eq!((preview.sheets[0].text(5, 10), preview.sheets[0].text(9, 10)), ("थप", "300"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn photos_are_fetched_once() {
    let (server, address) = start().await;
    let rows = vec![
        with_photo(row(1), &address, "a.jpg"),
        with_photo(row(2), &address, "lost.jpg"),
        // The server calls itself by another name than people do.
        with_photo(row(3), &address.replace("127.0.0.1", "10.0.0.7"), "c.jpg"),
    ];
    *server.rows.lock().unwrap() = rows;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());
    app.connect(&address, TOKEN).await.unwrap();
    let id = app.create_report("x", "aForm1", &template(), |_| {}).await.unwrap();
    app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap();
    assert_eq!(server.photos.load(Ordering::SeqCst), 0, "nothing is downloaded that is not shown");

    let mut design = app.report(id).unwrap().design;
    design.sheets[0].cells.insert("I7".into(), field("photo", Format { photo: true, ..Default::default() }));
    app.save_design(id, &design).unwrap();
    let preview = app.preview(id, design, |_| {}).await.unwrap();
    let pictures = &preview.sheets[0].pictures;
    // The template's own picture is there too.
    let shown: Vec<_> = pictures.iter().map(|p| (p.row, p.col)).filter(|p| p.1 == 9).collect();
    assert_eq!(shown, [(7, 9), (9, 9)]);
    assert_eq!(preview.sheets[0].text(8, 9), "lost.jpg", "its name where the photo is not");
    assert_eq!(preview.outcome.warnings, ["1 photo is not on this computer, so its file name is written instead."]);
    assert_eq!(server.photos.load(Ordering::SeqCst), 3);

    let made = app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap();
    assert_eq!(made.outcome.missing_photos, 1);
    assert_eq!(server.photos.load(Ordering::SeqCst), 4, "only the lost one is asked for again");
    server.down.store(true, Ordering::SeqCst);
    let offline = app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap();
    assert_eq!(offline.outcome.missing_photos, 1);
    server.down.store(false, Ordering::SeqCst);

    // Deleted in KoboToolbox: gone here too.
    server.rows.lock().unwrap().remove(0);
    app.form("aForm1", true, |_| {}).await.unwrap();
    app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap();
    assert_eq!(server.photos.load(Ordering::SeqCst), 5);
    app.disconnect().await.unwrap();
    let size = std::fs::metadata(dir.path().join("data.db")).unwrap().len();
    assert!(size < 200_000, "{size}");
}

#[tokio::test(flavor = "multi_thread")]
async fn corrections_stay_after_a_download() {
    let (server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());
    app.connect(&address, TOKEN).await.unwrap();
    let id = app.create_report("x", "aForm1", &template(), |_| {}).await.unwrap();
    let design = app.report(id).unwrap().design;
    let set = |i, key, value| app.correct_answer("aForm1", i, key, value);

    set(2, "name", Some(" ठीक नाम ")).unwrap();
    set(2, "budget", Some("१,५००")).unwrap();
    assert!(set(2, "budget", Some("धेरै")).is_err());
    assert!(set(2, "mark", Some("bad")).is_err());
    assert!(set(2, "photo", Some("x.jpg")).is_err());
    assert!(set(99, "name", Some("x")).is_err());
    app.form("aForm1", true, |_| {}).await.unwrap();
    let shown = app.preview(id, design.clone(), |_| {}).await.unwrap();
    assert_eq!((shown.sheets[0].text(8, 2), shown.sheets[0].text(8, 5)), ("ठीक नाम", "1500"));
    let one = app.submission("aForm1", 2, 0).unwrap();
    assert_eq!((one.who.as_str(), one.left_out), ("ठीक नाम", false));
    let name = one.answers.iter().find(|a| a.key == "name").unwrap();
    assert_eq!((name.raw.as_str(), name.before.as_deref()), ("ठीक नाम", Some("व्यक्ति 2")));
    let table = app.answers("aForm1", 0).unwrap();
    assert_eq!((table.ids.as_slice(), table.corrected.len()), ([3, 2, 1].as_slice(), 2));
    assert!(table.corrected.iter().all(|c| c.0 == 1));

    // Written anew in KoboToolbox: worth a look, the correction stays until then.
    server.rows.lock().unwrap()[1]["name"] = json!("अर्को");
    app.form("aForm1", true, |_| {}).await.unwrap();
    let found = app.check(id, |_| {}).await.unwrap().findings;
    assert_eq!(found.len(), 1);
    assert!(found[0].why.contains("अर्को") && found[0].answer == "ठीक नाम");
    let stopped = app.run(id, Run::Download, |_| {}).await.unwrap();
    assert_eq!((stopped.to_check, stopped.files.len()), (1, 0), "someone has to look first");
    assert_eq!(app.run(id, Run::Automatic, |_| {}).await.unwrap().files.len(), 1, "nobody is there to ask");
    assert_eq!(app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap().files.len(), 1);
    app.accept(id, &[found[0].mark.clone()], true).unwrap();
    assert_eq!(app.run(id, Run::Download, |_| {}).await.unwrap().files.len(), 1);
    let checked = app.check(id, |_| {}).await.unwrap();
    assert_eq!((checked.findings.len(), checked.accepted, checked.submissions), (0, 1, 3));
    app.accept(id, &[found[0].mark.clone()], false).unwrap();
    assert_eq!(app.check(id, |_| {}).await.unwrap().findings.len(), 1);

    set(2, "name", None).unwrap();
    assert_eq!(app.submission("aForm1", 2, 0).unwrap().who, "अर्को");
    app.leave_out("aForm1", 1, true).unwrap();
    assert_eq!(app.answers("aForm1", 0).unwrap().left_out, [2]);
    assert_eq!(app.preview(id, design.clone(), |_| {}).await.unwrap().outcome.total, 2);
    app.leave_out("aForm1", 1, false).unwrap();
    assert_eq!(app.preview(id, design, |_| {}).await.unwrap().outcome.total, 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_brings_everything_back() {
    let (_server, address) = start().await;
    let (old, new) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (before, after) = (app(old.path()), app(new.path()));
    before.connect(&address, TOKEN).await.unwrap();
    let id = before.create_report("नमुना", "aForm1", &template(), |_| {}).await.unwrap();
    before.create_report("Other", "aForm1", &template(), |_| {}).await.unwrap();
    let daily = Schedule { every: Every::Day, time: "00:00".into(), only_new: true, weekday: 0 };
    before.set_schedule(id, &daily).unwrap();
    before.correct_answer("aForm1", 2, "name", Some("ठीक नाम")).unwrap();
    before.leave_out("aForm1", 1, true).unwrap();
    let file = old.path().join("x.kobobackup");
    let saved = before.save_backup(&file).unwrap();
    assert_eq!((saved.reports.len(), saved.corrections), (2, 2));
    assert!(!std::fs::read(&file).unwrap().windows(TOKEN.len()).any(|w| w == TOKEN.as_bytes()));
    assert_eq!(before.restore_backup(&file).unwrap().reports.len(), 0, "it is all here");

    // On a new computer, also before the forms were ever listed there.
    after.connect(&address, TOKEN).await.unwrap();
    assert_eq!(after.open_backup(&file).unwrap().reports.len(), 2);
    assert!(after.reports().unwrap().is_empty(), "looking changes nothing");
    let added = after.restore_backup(&file).unwrap();
    assert_eq!((added.reports.len(), added.corrections), (2, 2));
    after.refresh_forms().await.unwrap();
    let mine = after.reports().unwrap().into_iter().find(|r| r.name == "नमुना").unwrap();
    assert_eq!((mine.schedule.clone(), mine.form_name.as_str()), (daily, "नमुना फारम"));
    assert!(after.due(chrono::Local::now()).unwrap().is_empty());
    let design = after.report(mine.id).unwrap().design;
    let shown = after.preview(mine.id, design.clone(), |_| {}).await.unwrap();
    assert_eq!((shown.outcome.total, shown.sheets[0].text(7, 2)), (2, "ठीक नाम"));

    // Changed since: both are kept, under two names.
    after.save_design(mine.id, &kobo_bifrost_reports_lib::report::model::Design { language: 5, ..design }).unwrap();
    after.correct_answer("aForm1", 2, "name", Some("नयाँ")).unwrap();
    assert_eq!(after.restore_backup(&file).unwrap().reports, ["नमुना (backup)"]);
    assert_eq!(after.submission("aForm1", 2, 0).unwrap().who, "नयाँ", "what is here wins");
    assert!(after.restore_backup(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/office.xlsx").as_ref()).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_word_report_asks_first() {
    let (server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());
    // Else the clock of the computer decides how numbers are written.
    app.set_nepal(true).unwrap();
    app.connect(&address, TOKEN).await.unwrap();
    server.rows.lock().unwrap()[0] = with_photo(row(1), &address, "a.jpg");

    let head = docx::row(&["क्र.सं.", "आवेदकको नाम", "ठेगाना"]);
    let rows = docx::row(&["१", "[नाम]", "[ठेगाना]"]) + &docx::row(&["२", "[नाम]", "[ठेगाना]"]);
    let body =
        docx::p("[पत्र संख्या]") + &docx::table(&(head + &rows)) + &docx::picture() + &docx::p("तस्बिर: [तस्बिरको विवरण]");
    let body = body + &docx::picture() + &docx::p("तस्बिर: [तस्बिरको विवरण]");
    let word = |body: &str| {
        let path = dir.path().join("letter.dotx");
        std::fs::write(&path, docx::docx(body)).unwrap();
        TemplateSource::Path { path: path.to_string_lossy().into() }
    };
    let empty = app.create_report("x", "aForm1", &word(&docx::p("कुनै खाली ठाउँ छैन")), |_| {}).await.unwrap_err();
    assert!(empty.to_string().contains("square brackets"), "{empty}");
    let id = app.create_report("पत्र", "aForm1", &word(&body), |_| {}).await.unwrap();

    let report = app.report(id).unwrap();
    assert!(report.info.word && report.info.ready && report.sheets.is_empty());
    let view = report.word.unwrap();
    assert_eq!((view.parts.len(), view.blanks.len()), (2, 5));
    let asked = app.asks(id, report.design.clone(), true, |_| {}).await.unwrap();
    assert_eq!((asked.used, asked.total, asked.offline), (3, 3, false));
    let photo = &asked.asks.iter().find(|a| !a.photos.is_empty()).unwrap().photos[0].photo;
    for _ in 0..2 {
        assert!(app.photo(id, photo).await.unwrap().unwrap().starts_with("data:image/jpeg;base64,"));
    }
    assert_eq!(server.photos.load(Ordering::SeqCst), 1, "looked at twice, downloaded once");
    assert!(app.photo(id, "other").await.unwrap().is_none());

    let mut design = report.design;
    let number = asked.asks.iter().find(|a| a.name == "पत्र संख्या").unwrap();
    design.word.as_mut().unwrap().written.insert(number.path.clone(), "४५".into());
    app.save_design(id, &design).unwrap();
    let preview = app.preview(id, design.clone(), |_| {}).await.unwrap();
    assert!(preview.sheets.is_empty() && preview.word.unwrap().body.len() == 4);
    let made = app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap();
    assert!(made.files[0].name.ends_with(".docx"));
    let text = docx::text_of(&std::fs::read(app.file_path(made.files[0].id).unwrap()).unwrap());
    assert!(
        text.starts_with("४५\n") && text.contains("३|व्यक्ति ३|पहिलो गाउँ\n") && text.matches("तस्बिर:").count() == 1,
        "{text}"
    );

    // What was written stays with its writer.
    let path = dir.path().join("a.koboreport");
    app.share_report(id, &path).unwrap();
    assert!(app.open_shared(&path).await.unwrap().word);
    let forms = HashMap::from([("aForm1".to_string(), "aForm1".to_string())]);
    let copy = app.add_shared(&path, "copy", &forms, |_| {}).await.unwrap();
    let copied = app.report(copy).unwrap().design.word.unwrap();
    assert!(copied.written.is_empty() && copied.blanks.len() == design.word.unwrap().blanks.len());

    assert!(app.replace_template(id, &template()).unwrap_err().to_string().contains("fills a Word file"));
    server.down.store(true, Ordering::SeqCst);
    assert!(app.asks(id, app.report(id).unwrap().design, true, |_| {}).await.unwrap().offline);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_has_all_documents() {
    let (server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());
    // Else the clock of the computer decides how numbers are written.
    app.set_nepal(true).unwrap();
    app.connect(&address, TOKEN).await.unwrap();
    let word = |name: &str, body: &str| {
        let path = dir.path().join(format!("{name}.dotx"));
        std::fs::write(&path, docx::docx(body)).unwrap();
        TemplateSource::Path { path: path.to_string_lossy().into() }
    };
    assert!(app.people("aForm1", |_| {}).await.unwrap().documents.is_empty());

    let grant = docx::sum("अनुदान रकम", "[खर्च रकम]*[अनुदान प्रतिशत]/100");
    let agreement = [
        docx::p("[पत्र संख्या]"),
        docx::p("श्री [आवेदकको नाम], मिति [सम्झौता मिति]"),
        docx::p("खर्च [खर्च रकम] को [अनुदान प्रतिशत]% ले X").replace("X</w:t></w:r>", &format!("</w:t></w:r>{grant}")),
    ];
    let agreement = app.create_report("१ सम्झौता", "aForm1", &word("a", &agreement.concat()), |_| {}).await.unwrap();
    let board = docx::p("[आवेदकको नाम]: अनुदान रु. [अनुदान रकम], सम्झौता [सम्झौता मिति]");
    let board = app.create_report("२ बोर्ड", "aForm1", &word("b", &board), |_| {}).await.unwrap();
    // The board has no blank for the cost, but its amount needs it.
    let design = app.report(board).unwrap().design;
    assert_eq!(design.word.as_ref().unwrap().per_file, ["सम्झौता मिति", "खर्च रकम"]);
    let asked = app.asks(board, design, false, |_| {}).await.unwrap();
    let names: Vec<&str> = asked.asks.iter().take(3).map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["खर्च रकम", "अनुदान प्रतिशत", "सम्झौता मिति"]);

    let people = app.people("aForm1", |_| {}).await.unwrap();
    assert_eq!(people.documents.iter().map(|d| d.report).collect::<Vec<_>>(), [agreement, board]);
    assert_eq!((people.people[1].who.as_str(), people.people[1].about.as_str()), ("व्यक्ति 2", "पहिलो गाउँ"));
    assert_eq!(people.people[1].documents, [Stage::ToMake; 2]);

    let mut person = app.person("aForm1", 2, |_| {}).await.unwrap();
    let shared: Vec<(&str, bool, usize)> =
        person.asks.iter().map(|a| (a.ask.name.as_str(), a.office, a.documents.len())).collect();
    assert_eq!(shared, [("सम्झौता मिति", false, 2), ("खर्च रकम", false, 2), ("अनुदान प्रतिशत", true, 2)]);
    assert_eq!(person.documents.iter().map(|d| d.asks.len()).collect::<Vec<_>>(), [1, 0]);
    let texts = &mut person.texts;
    for (name, text) in [("सम्झौता मिति", "2083/9/1"), ("खर्च रकम", "2000"), ("अनुदान प्रतिशत", "50")]
    {
        texts.written.insert(format!("@2|{name}"), text.into());
    }
    texts.documents[0].written.insert("@2|पत्र संख्या".into(), "7".into());
    // Nothing is taken over about somebody else.
    texts.documents[0].written.insert("@3|पत्र संख्या".into(), "8".into());
    app.save_person("aForm1", 2, texts).unwrap();

    let made = app.make_documents("aForm1", 2, &[agreement, board], |_| {}).await.unwrap();
    assert_eq!((made.files.len(), made.outcome.warnings.len()), (2, 0), "{:?}", made.outcome.warnings);
    let folders: Vec<_> = made.files.iter().map(|f| f.folder.rsplit(['/', '\\']).next().unwrap()).collect();
    assert_eq!(folders, ["१ सम्झौता", "२ बोर्ड"], "where the reports put theirs");
    let text = |id| docx::text_of(&std::fs::read(app.file_path(id).unwrap()).unwrap());
    let first = text(made.files[0].id);
    assert!(first.starts_with("७\nश्री व्यक्ति २, मिति २०८३/९/१\nखर्च २,०००.०० को ५०% ले १,०००.००"), "{first}");
    assert_eq!(text(made.files[1].id), "व्यक्ति २: अनुदान रु. १,०००.००, सम्झौता २०८३/९/१\n");

    let person = app.person("aForm1", 2, |_| {}).await.unwrap();
    assert!(person.documents.iter().all(|d| d.stage == Stage::Made) && person.files.len() == 2);
    std::fs::remove_file(app.file_path(made.files[0].id).unwrap()).unwrap();
    assert_eq!(app.people("aForm1", |_| {}).await.unwrap().people[1].documents, [Stage::ToMake, Stage::Made]);

    // The next one gets what the office said last, but never what is somebody's own.
    let next = app.person("aForm1", 3, |_| {}).await.unwrap().texts;
    assert_eq!(next.written, BTreeMap::from([("@3|अनुदान प्रतिशत".to_string(), "50".to_string())]));
    assert!(next.documents[0].written.is_empty());

    // The report's own page has the same texts, and a change there counts everywhere.
    let mut design = app.report(agreement).unwrap().design;
    let written = &mut design.word.as_mut().unwrap().written;
    assert_eq!((written["@2|खर्च रकम"].as_str(), written["@2|पत्र संख्या"].as_str()), ("2000", "7"));
    written.insert("@2|खर्च रकम".into(), "3000".into());
    written.insert("@1|खर्च रकम".into(), "100".into());
    written.insert("अनुदान प्रतिशत".into(), "40".into());
    app.save_design(agreement, &design).unwrap();
    let cost = |p: &Person, id: i64| p.texts.written.get(&format!("@{id}|खर्च रकम")).cloned();
    assert_eq!(cost(&app.person("aForm1", 2, |_| {}).await.unwrap(), 2).as_deref(), Some("3000"));
    let run = app.run(agreement, Run::Saved { checked: true }, |_| {}).await.unwrap();
    assert_eq!(run.files.len(), 3);
    let person = app.person("aForm1", 1, |_| {}).await.unwrap();
    assert_eq!((person.texts.written["@1|अनुदान प्रतिशत"].as_str(), person.files.len()), ("40", 1));

    // A day for all of them comes first. Without one, everybody has their own.
    let mut design = app.report(board).unwrap().design;
    design.word.as_mut().unwrap().per_file.retain(|n| n != "सम्झौता मिति");
    app.save_design(board, &design).unwrap();
    let boards = async || app.run(board, Run::Saved { checked: true }, |_| {}).await.unwrap().files;
    let of_second = boards().await.iter().map(|f| text(f.id)).find(|t| t.starts_with("व्यक्ति २")).unwrap();
    assert!(of_second.ends_with("सम्झौता २०८३/९/१\n"), "{of_second}");
    design.word.as_mut().unwrap().written.insert("सम्झौता मिति".into(), "2083/10/5".into());
    app.save_design(board, &design).unwrap();
    assert!(boards().await.iter().all(|f| text(f.id).ends_with("सम्झौता २०८३/१०/५\n")));

    // Of two people with one name, neither file replaces the other.
    server.rows.lock().unwrap()[2]["name"] = json!("व्यक्ति 2");
    app.form("aForm1", true, |_| {}).await.unwrap();
    let made = app.make_documents("aForm1", 3, &[board], |_| {}).await.unwrap();
    let of_second = app.person("aForm1", 2, |_| {}).await.unwrap().files;
    assert!(of_second.iter().all(|f| f.id != made.files[0].id && !f.missing));
    assert!(text(made.files[0].id).starts_with("व्यक्ति २"));
    assert!(made.outcome.warnings[0].contains("still open"));

    // All of it is in a backup, and gone with the account.
    let path = dir.path().join("b.kobobackup");
    assert!(app.save_backup(&path).unwrap().facts >= 5);
    app.disconnect().await.unwrap();
    app.connect(&address, TOKEN).await.unwrap();
    assert_eq!(cost(&app.person("aForm1", 2, |_| {}).await.unwrap(), 2), None);
    app.restore_backup(&path).unwrap();
    assert_eq!(cost(&app.person("aForm1", 2, |_| {}).await.unwrap(), 2).as_deref(), Some("3000"));

    app.leave_out("aForm1", 2, true).unwrap();
    assert!(app.person("aForm1", 2, |_| {}).await.unwrap_err().to_string().contains("left out"));
    assert_eq!(app.people("aForm1", |_| {}).await.unwrap().people.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_excel_report_asks_for_its_fields() {
    let (_server, address) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path());
    app.connect(&address, TOKEN).await.unwrap();
    let excel = |name: &str, bytes: Vec<u8>| {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        TemplateSource::Path { path: path.to_string_lossy().into() }
    };
    let plain = app.create_report("plain", "aForm1", &template(), |_| {}).await.unwrap();
    assert!(!app.report(plain).unwrap().info.asks);
    let id = app.create_report("सूची", "aForm1", &excel("a.xlsx", office::with_fields()), |_| {}).await.unwrap();
    let report = app.report(id).unwrap();
    assert!(report.info.asks && !report.info.word);
    let mut design = report.design;
    assert_eq!(design.blank_names(), ["स्थान", "मिति", "कार्यक्रम", "कर्मचारी", "दर रु."]);
    for (name, text) in [("स्थान", "यहाँ"), ("मिति", "आज"), ("कर्मचारी", "क"), ("दर रु.", "5")]
    {
        design.blanks.written.insert(name.into(), text.into());
    }
    app.save_design(id, &design).unwrap();
    let made = app.run(id, Run::Saved { checked: true }, |_| {}).await.unwrap();
    assert!(made.outcome.warnings[0].starts_with("“कार्यक्रम” is not written yet."), "{:?}", made.outcome.warnings);
    let shown = app.preview(id, design.clone(), |_| {}).await.unwrap();
    assert_eq!((shown.sheets[0].text(3, 1), shown.sheets[0].text(6, 1)), ("स्थान: यहाँ", "(क) [कार्यक्रम]"));

    // What was written stays with its writer, but is in a backup.
    let path = dir.path().join("a.koboreport");
    app.share_report(id, &path).unwrap();
    let forms = HashMap::from([("aForm1".to_string(), "aForm1".to_string())]);
    let copy = app.add_shared(&path, "copy", &forms, |_| {}).await.unwrap();
    let copied = app.report(copy).unwrap().design;
    assert!(copied.blanks.written.is_empty());
    assert_eq!(copied.blank_names(), design.blank_names());
    let backup = dir.path().join("a.kobobackup");
    app.save_backup(&backup).unwrap();
    app.delete_report(id).unwrap();
    assert_eq!(app.restore_backup(&backup).unwrap().reports, ["सूची"]);
    let id = app.reports().unwrap().into_iter().find(|r| r.name == "सूची").unwrap().id;
    assert_eq!(app.report(id).unwrap().design.blanks, design.blanks);

    // Other marks: what the old ones found goes, and comes back with them.
    let marks = |open: &str, close: &str| (open.to_owned(), close.to_owned());
    let other = app.find_fields(id, design.clone(), marks("%", " % "), None).unwrap();
    assert!(other.blank_names().is_empty() && other.blanks.written == design.blanks.written);
    let json = |design: &Design| serde_json::to_value(design).unwrap();
    assert_eq!(json(&app.find_fields(id, other, marks("[", "]"), None).unwrap()), json(&design));
    assert!(app.find_fields(id, design.clone(), marks("[", " "), None).is_err());
    let heading = app.find_fields(id, design.clone(), marks("[", "]"), Some(("चेकलिस्ट", "C5"))).unwrap();
    assert!(heading.blank_names().contains(&"वडा") && heading.blank_names().len() == 6);

    // A newer file.
    let newer = excel("b.xlsx", office::office(&[("स्थान:", "[स्थान], [जिल्ला]")]));
    let design = app.replace_template(id, &newer).unwrap();
    assert_eq!(design.blank_names(), ["स्थान", "जिल्ला"]);
    assert_eq!(json(&app.report(id).unwrap().design), json(&design));
    assert_eq!(app.preview(id, design, |_| {}).await.unwrap().sheets[0].text(3, 1), "यहाँ, [जिल्ला]");
    app.replace_template(id, &template()).unwrap();
    assert!(!app.report(id).unwrap().info.asks);
}
