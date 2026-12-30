//! Help from Claude, against a small stand-in for Anthropic's server: what is sent, and what is
//! made of the answers.
#![cfg(target_os = "linux")]

use std::sync::{Arc, Mutex};

use kobo_bifrost_reports_lib::core::{Core, DraftWish, TemplateSource, WantedField};
use kobo_bifrost_reports_lib::db::{Db, FormRow};
use kobo_bifrost_reports_lib::error::Error;
use kobo_bifrost_reports_lib::kobo::form::FormSchema;
use kobo_bifrost_reports_lib::report::model::{CellContent, DateStyle, Design, Digits, Part, SheetDesign, WriteAs};
use kobo_bifrost_reports_lib::secrets::Secrets;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

mod docx;

const KEY: &str = "sk-ant-secret";

#[derive(Default)]
struct Claude {
    /// What it was asked, and what it says next: a status and an answer.
    asked: Mutex<Vec<Value>>,
    next: Mutex<Vec<(u16, Value)>>,
}

impl Claude {
    fn say(&self, answer: Value) {
        self.reply("end_turn", &answer.to_string());
    }

    fn reply(&self, why: &str, text: &str) {
        let message = json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6",
            "content": [{"type": "text", "text": text}], "stop_reason": why, "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1}});
        self.next.lock().unwrap().push((200, message));
    }

    fn fail(&self, status: u16, kind: &str) {
        let error = json!({"type": "error", "error": {"type": kind, "message": "no"}, "request_id": "req_1"});
        self.next.lock().unwrap().push((status, error));
    }

    /// The words of the last question, and all of it.
    fn asked(&self) -> (String, Value) {
        let body = self.asked.lock().unwrap().pop().unwrap();
        let content = body["messages"][0]["content"].as_array().unwrap().last().unwrap()["text"].as_str().unwrap();
        (content.to_owned(), body)
    }

    fn answer(&self, head: &str, body: &[u8]) -> (u16, Value) {
        if !head.to_lowercase().contains(&format!("authorization: bearer {KEY}\r\n")) {
            return (401, json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid"}}));
        }
        if head.starts_with("GET /v1/models/claude-opus-5-6") {
            return (
                200,
                json!({"id": "claude-opus-5-6", "type": "model", "display_name": "Claude Opus 5.6",
                "created_at": "2026-12-01T00:00:00Z"}),
            );
        }
        assert!(head.starts_with("POST /v1/messages"), "{head}");
        self.asked.lock().unwrap().push(serde_json::from_slice(body).unwrap());
        let mut next = self.next.lock().unwrap();
        if next.is_empty() { (500, json!({})) } else { next.remove(0) }
    }
}

async fn claude() -> (Arc<Claude>, String) {
    let claude = Arc::new(Claude::default());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let shared = claude.clone();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let claude = shared.clone();
            tokio::spawn(async move {
                let mut all = Vec::new();
                let mut part = vec![0; 65536];
                let end = loop {
                    if let Some(at) = all.windows(4).position(|w| w == b"\r\n\r\n") {
                        break at + 4;
                    }
                    match socket.read(&mut part).await {
                        Ok(n) if n > 0 => all.extend(&part[..n]),
                        _ => return,
                    }
                };
                let head = String::from_utf8_lossy(&all[..end]).to_string();
                let length = head.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ")?.parse().ok());
                while all.len() < end + length.unwrap_or(0) {
                    let n = socket.read(&mut part).await.unwrap();
                    all.extend(&part[..n]);
                }
                let (status, body) = claude.answer(&head, &all[end..]);
                let body = body.to_string();
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\nretry-after: 0\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all((head + &body).as_bytes()).await;
            });
        }
    });
    (claude, address)
}

fn schema() -> FormSchema {
    let choice = |name: &str, label: &str| json!({"list_name": "item", "name": name, "label": [label]});
    FormSchema::from_content(&json!({
        "translations": [null],
        "survey": [
            {"type": "start", "name": "start"},
            {"type": "text", "name": "applicant_name", "label": ["आवेदकको नाम"]},
            {"type": "text", "name": "phone", "label": ["सम्पर्क नम्बर"]},
            {"type": "integer", "name": "ropani", "label": ["खेती गरेको जग्गा"]},
            {"type": "date", "name": "visit_date", "label": ["निरीक्षण मिति"]},
            {"type": "decimal", "name": "cost", "label": ["लागत"]},
            {"type": "select_multiple", "select_from_list_name": "item", "name": "items", "label": ["माग"]},
            {"type": "text", "name": "problem", "label": ["देखिएका समस्या"]},
            {"type": "geopoint", "name": "place", "label": ["स्थान"]},
        ],
        "choices": [choice("pump", "पम्प"), choice("pipe", "पाइप")],
    }))
}

fn submissions(n: i64) -> Vec<Value> {
    let long = "सिँचाइको कुलो भत्किएको छ र पानी खेतसम्म पुग्दैन, मर्मत गर्न धेरै खर्च लाग्छ";
    let one = |id: i64| {
        json!({"_id": id, "_submission_time": format!("2026-12-{id:02}T00:00:00"), "start": "2026-12-01T10:00:00",
            "applicant_name": format!("व्यक्ति {id}"), "phone": "9800000000", "ropani": (id * 10).to_string(),
            "visit_date": format!("2026-12-{id:02}"), "cost": "1000", "items": if id % 2 == 0 { "pump" } else { "pump pipe" },
            "problem": format!("{long} ({id})"), "place": "28.05 81.61 150 5"})
    };
    (1..=n).map(one).collect()
}

fn app(dir: &std::path::Path, server: &str, people: i64) -> Core {
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent") };
    let mut db = Db::open(&dir.join("data.db")).unwrap();
    let form = FormRow {
        uid: "aForm1".into(),
        name: "नमुना फारम".into(),
        owner: "office".into(),
        submissions: people as u32,
        last_submission: None,
        active: true,
        synced_at: None,
    };
    db.save_submissions(&form, &schema(), &submissions(people), "2026-12-29T10:00:00+05:45").unwrap();
    let core = Core::new(db, Secrets::new(dir), dir.join("out")).with_claude_at(server.to_owned());
    // Else the clock of the computer decides how dates and numbers are written.
    core.set_nepal(true).unwrap();
    core
}

fn word(dir: &std::path::Path, body: &str) -> TemplateSource {
    let path = dir.join("letter.docx");
    std::fs::write(&path, docx::docx(body)).unwrap();
    TemplateSource::Path { path: path.to_string_lossy().into() }
}

fn wish(report: i64, path: &str) -> DraftWish {
    DraftWish { report, design: None, person: None, path: path.into(), so_far: String::new(), note: String::new() }
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_sent_without_a_key() {
    let (claude, address) = claude().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path(), &address, 2);
    let id = app.create_report("पत्र", "aForm1", &word(dir.path(), &docx::p("[खेत]")), |_| {}).await.unwrap();
    let design = app.report(id).unwrap().design;
    assert!(app.status().unwrap().claude.is_none());
    assert!(matches!(app.propose(id, design.clone(), None).await, Err(Error::NoKey)));

    for wrong in ["", "नेपाली", "a b", "sk-ant-other"] {
        assert!(matches!(app.set_key(wrong).await, Err(Error::BadKey)), "{wrong}");
    }
    assert!(app.status().unwrap().claude.is_none() && !dir.path().join("claude-key").exists());

    assert!(!app.set_key(&format!(" {KEY}\n")).await.unwrap().in_password_store);
    use std::os::unix::fs::PermissionsExt;
    let kept = dir.path().join("claude-key");
    assert_eq!(std::fs::metadata(&kept).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(app.status().unwrap().claude.is_some());
    // Leaving KoboToolbox does not turn it off.
    app.disconnect().await.unwrap();
    assert!(kept.exists());
    app.forget_key().await.unwrap();
    assert!(!kept.exists() && app.status().unwrap().claude.is_none());
    assert!(matches!(app.propose(id, design, None).await, Err(Error::NoKey)));
    assert!(claude.asked.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn finds_questions_for_open_places() {
    let (claude, address) = claude().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path(), &address, 2);
    app.set_key(KEY).await.unwrap();
    let body = docx::p("श्री [आवेदकको नाम], [कृषि भूमि] रोपनी") + &docx::p("[खटिएको दिन] मा [अनुमानित रकम], [प.सं.]");
    let id = app.create_report("पत्र", "aForm1", &word(dir.path(), &body), |_| {}).await.unwrap();
    let design = app.report(id).unwrap().design;
    // Its number is no question, one place is no place, and one question is not in the form.
    claude
        .say(json!({"matches": [{"place": 1, "question": 4}, {"place": 2, "question": 5}, {"place": 3, "question": 6},
        {"place": 9, "question": 1}, {"place": 4, "question": 99}, {"place": 1, "question": 2}]}));
    let proposed = app.propose(id, design, None).await.unwrap();
    assert_eq!(proposed.open, 4);
    let key = |c: &CellContent| match &c.parts[0] {
        Part::Field { key, format } => (key.clone(), format.clone()),
        other => panic!("{other:?}"),
    };
    let found: Vec<(&str, String)> = proposed.found.iter().map(|p| (p.id.as_str(), key(&p.content).0)).collect();
    let expected = [("कृषि भूमि", "ropani"), ("खटिएको दिन", "visit_date"), ("अनुमानित रकम", "cost")];
    assert_eq!(found, expected.map(|(id, key)| (id, key.to_string())));
    let (_, day) = key(&proposed.found[1].content);
    assert_eq!((day.date, day.digits), (DateStyle::BsFull, Digits::Nepali));
    assert_eq!(key(&proposed.found[2].content).1.write_as, WriteAs::Money);

    let (text, body) = claude.asked();
    assert!(text.contains("4. खेती गरेको जग्गा (number)") && text.contains("1. कृषि भूमि\n"), "{text}");
    assert!(text.contains("श्री [आवेदकको नाम], [कृषि भूमि] रोपनी"), "{text}");
    assert!(!text.contains("व्यक्ति 1") && !text.contains("98000"), "no answers go along");
    assert_eq!((&body["model"], &body["fallbacks"]), (&json!("claude-opus-5-6"), &json!("default")));

    // The columns of a sheet.
    let office =
        TemplateSource::Path { path: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/office.xlsx").into() };
    let id = app.create_report("x", "aForm1", &office, |_| {}).await.unwrap();
    let mut report = app.report(id).unwrap();
    let sheet = report.design.sheets[0].name.clone();
    report.design.sheets[0].cells.clear();
    claude.say(json!({"matches": [{"place": 1, "question": 2}]}));
    let proposed = app.propose(id, report.design, Some(&sheet)).await.unwrap();
    assert!(proposed.open > 1 && proposed.found.len() == 1);
    assert!(proposed.found[0].id.ends_with('7') && key(&proposed.found[0].content).0 == "applicant_name");

    // The rows of a list that grows to the right. Those with a formula or something in them are not open.
    let list = app.suggest_across(id, "Right", 5, None).unwrap();
    let cells = [("B6".to_owned(), CellContent::of(vec![Part::Text { text: "x".into() }]))].into();
    let design = Design { sheets: vec![SheetDesign { cells, ..list }], ..Default::default() };
    claude.say(json!({"matches": [{"place": 2, "question": 2}]}));
    let proposed = app.propose(id, design, Some("Right")).await.unwrap();
    assert_eq!((proposed.open, proposed.found.len()), (3, 1));
    assert_eq!((proposed.found[0].id.as_str(), proposed.found[0].name.as_str()), ("B4", "Name"));
}

#[tokio::test(flavor = "multi_thread")]
async fn makes_a_template_of_a_finished_letter() {
    let (claude, address) = claude().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path(), &address, 2);
    app.set_key(KEY).await.unwrap();
    let split = "<w:p><w:r><w:t>श्री राम </w:t></w:r><w:r><w:t>थापालाई १० रोपनी</w:t></w:r><w:r><w:tab/><w:t>2083/09/12</w:t></w:r></w:p>";
    let letter = word(dir.path(), &(docx::p("सामुदायिक कार्यालय") + "<w:p/>" + split + &docx::p("राम थापा")));
    let refused = app.create_report("पत्र", "aForm1", &letter, |_| {}).await.unwrap_err();
    assert!(matches!(refused, Error::NoBlanks));

    let name = "आवेदकको नाम";
    claude.say(json!({"blanks": [
        {"paragraph": 2, "text": "2083/09/12", "name": "पत्र मिति"}, {"paragraph": 2, "text": "राम थापा", "name": name},
        {"paragraph": 2, "text": "१०", "name": "खेती गरेको जग्गा"}, {"paragraph": 3, "text": "राम थापा", "name": name},
        {"paragraph": 1, "text": "यो छैन", "name": "x y"}, {"paragraph": 0, "text": "कृषि", "name": "x y"},
    ]}));
    let found = app.find_blanks(&letter, "aForm1", |_| {}).await.unwrap();
    let texts: Vec<&str> = found.iter().map(|b| b.text.as_str()).collect();
    assert_eq!(texts, ["राम थापा", "१०", "2083/09/12", "राम थापा"]);
    assert_eq!(found[0].line, "श्री राम थापालाई १० रोपनी\t2083/09/12");
    let (text, _) = claude.asked();
    assert!(text.contains("1. सामुदायिक कार्यालय\n2. श्री राम थापालाई"), "{text}");

    let made = Core::put_blanks(&letter, found).unwrap();
    let id = app.create_report("पत्र", "aForm1", &made, |_| {}).await.unwrap();
    let report = app.report(id).unwrap();
    let mut blanks: Vec<&str> = report.design.word.as_ref().unwrap().blanks.keys().map(String::as_str).collect();
    blanks.sort_unstable();
    assert_eq!(blanks, [name, "खेती गरेको जग्गा"], "the names are the form's, so they are filled");
    let asked = app.asks(id, report.design, false, |_| {}).await.unwrap();
    assert_eq!(asked.files.len(), 2, "one letter for each");
    assert_eq!(asked.asks[0].name, "पत्र मिति");
    assert!(matches!(Core::put_blanks(&letter, vec![]), Err(Error::NoBlanks)));
}

#[tokio::test(flavor = "multi_thread")]
async fn drafts_from_the_answers() {
    let (claude, address) = claude().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path(), &address, 6);
    app.set_key(KEY).await.unwrap();
    let ask = "[यस भ्रमणको मुख्य निष्कर्ष लेख्नुहोस्]";
    let report = word(dir.path(), &(docx::p("प्रतिवेदन मिति [अन्तिम मिति]") + &docx::p(&format!("निष्कर्ष: {ask}।"))));
    let id = app.create_report("प्रतिवेदन", "aForm1", &report, |_| {}).await.unwrap();
    let path = ask.trim_matches(['[', ']']);
    claude.say(json!({"text": " कुलो मर्मत गर्नुपर्छ। "}));
    let note = DraftWish { note: "छोटो".into(), so_far: "कुलो".into(), ..wish(id, path) };
    let draft = app.draft(note).await.unwrap();
    assert_eq!((draft.text.as_str(), draft.read, draft.all), ("कुलो मर्मत गर्नुपर्छ।", 6, 6));
    let (text, _) = claude.asked();
    for part in [
        "Submissions: ६",
        "खेती गरेको जग्गा: together २१०, on average ३५, from १० to ६० (६ answers)",
        "माग: पम्प ६, पाइप ३ (६ answers)",
        "देखिएका समस्या:\n- सिँचाइको कुलो",
        "<wishes>\nछोटो",
        "<written_so_far>\nकुलो",
        &format!("निष्कर्ष: {ask}।"),
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }
    for private in ["9800000000", "28.05", "व्यक्ति", "सम्पर्क"] {
        assert!(!text.contains(private), "{private} is in {text}");
    }

    // In a letter only its own person's answers.
    let body = docx::p("श्री [आवेदकको नाम]") + &docx::p(ask);
    let letter = app.create_report("पत्र", "aForm1", &word(dir.path(), &body), |_| {}).await.unwrap();
    let person = app.person("aForm1", 4, |_| {}).await.unwrap();
    let path = person.asks.iter().map(|a| &a.ask).chain(person.documents.iter().flat_map(|d| &d.asks)).next().unwrap();
    claude.say(json!({"text": "ठीक छ"}));
    app.draft(DraftWish { person: Some(4), ..wish(letter, &path.path) }).await.unwrap();
    let (text, _) = claude.asked();
    assert!(text.contains("आवेदकको नाम: व्यक्ति ४\n") && !text.contains("व्यक्ति ३"), "{text}");

    // What goes wrong is said in plain words, and one odd answer is asked for again.
    let problem = async || app.draft(wish(id, ask.trim_matches(['[', ']']))).await.unwrap_err().to_string();
    claude.reply("refusal", "");
    assert!(problem().await.contains("did not want to"));
    claude.fail(400, "invalid_request_error");
    assert!(problem().await.starts_with("Claude could not do this"));
    claude.fail(401, "authentication_error");
    assert!(matches!(app.draft(wish(id, ask.trim_matches(['[', ']']))).await, Err(Error::BadKey)));
    claude.say(json!({"text": ""}));
    assert!(problem().await.contains("too little"));
    claude.reply("schema_enforcement_failed", "{\"te");
    claude.say(json!({"text": "अब ठीक"}));
    assert_eq!(app.draft(wish(id, ask.trim_matches(['[', ']']))).await.unwrap().text, "अब ठीक");
    assert!(app.draft(wish(id, "other")).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn reads_papers() {
    let (claude, address) = claude().await;
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path(), &address, 1);
    app.set_key(KEY).await.unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_string_lossy().into_owned()
    };
    let mut photo = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(4000, 3000).write_to(&mut photo, image::ImageFormat::Jpeg).unwrap();
    let files = [file("a.pdf", b"%PDF-1.7 x"), file("b.jpg", photo.get_ref())];
    let field = |name: &str, choices: &[&str]| WantedField {
        path: format!("@1|{name}"),
        name: name.into(),
        hint: "row “x”".into(),
        choices: choices.iter().map(|c| (*c).to_owned()).collect(),
    };
    let fields = || vec![field("दर्ता नं.", &[]), field("Kind", &["Firm", "Group"]), field("Bank", &["A"])];
    let read =
        |field: u32, text: &str, sure: bool| json!({"field": field, "text": text, "quote": "near", "sure": sure});
    claude
        .say(json!({"fields": [read(1, " १२३ ", true), read(2, "group", true), read(3, "B", true), read(4, "x", true),
        read(1, "१२४", true)]}));
    let found = app.read_papers(&files, fields()).await.unwrap();
    let found: Vec<(&str, &str, bool)> = found.iter().map(|f| (f.path.as_str(), f.text.as_str(), f.sure)).collect();
    assert_eq!(found, [("@1|दर्ता नं.", "१२३", false), ("@1|Kind", "Group", true)]);
    let (text, body) = claude.asked();
    assert!(text.contains("2. Kind\n   row “x”. One of: Firm | Group"), "{text}");
    let kinds: Vec<&Value> = body["messages"][0]["content"].as_array().unwrap().iter().map(|c| &c["type"]).collect();
    assert_eq!(kinds, ["document", "image", "text"]);

    let not = file("c.docx", b"PK");
    assert!(app.read_papers(&[not], fields()).await.unwrap_err().to_string().contains("c.docx"));
    assert!(app.read_papers(&vec![files[0].clone(); 6], fields()).await.is_err());
    assert!(app.read_papers(&[dir.path().join("gone.pdf").to_string_lossy().into()], fields()).await.is_err());
}
