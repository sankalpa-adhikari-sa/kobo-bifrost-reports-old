//! Fills a made-up office form (fixtures/make.py) and reads it back.

use kobo_excel_builder_lib::kobo::form::FormSchema;
use kobo_excel_builder_lib::photo::Photo;
use kobo_excel_builder_lib::report::build::{Built, Outcome, Source, build};
use kobo_excel_builder_lib::report::check::{Finding, FindingKind, check};
use kobo_excel_builder_lib::report::model::*;
use kobo_excel_builder_lib::report::suggest::{find_layout, suggest_sheet};
use kobo_excel_builder_lib::xlsx::Package;
use kobo_excel_builder_lib::xlsx::view::{SheetView, Viewer};
use serde_json::{Value, json};

const TEMPLATE: &[u8] = include_bytes!("fixtures/office.xlsx");

fn schema() -> FormSchema {
    let yn = |name: &str, label: &str| json!({"type": "select_one", "select_from_list_name": "yn", "name": name, "label": [label]});
    FormSchema::from_content(&json!({
        "translations": [null],
        "survey": [
            {"type": "begin_group", "name": "who", "label": ["विवरण"]},
            {"type": "text", "name": "name", "label": ["आवेदकको नाम"]},
            {"type": "text", "name": "address", "label": ["ठेगाना"]},
            {"type": "calculate", "name": "phone"},
            {"type": "select_one", "select_from_list_name": "prog", "name": "program", "label": ["कार्यक्रम"]},
            {"type": "end_group"},
            {"type": "integer", "name": "budget", "label": ["बजेट"]},
            yn("citizenship", "नागरिकता प्रतिलिपि"),
            {"type": "integer", "name": "marks", "label": ["अङ्क"]},
            {"type": "text", "name": "remarks", "label": ["कैफियत"]},
            {"type": "date", "name": "visit", "label": ["भ्रमण"]},
            {"type": "image", "name": "photo", "label": ["फोटो"]},
            {"type": "begin_repeat", "name": "member", "label": ["सदस्य"]},
            {"type": "text", "name": "called", "label": ["सदस्यको नाम"]},
            {"type": "integer", "name": "age", "label": ["उमेर"]},
            {"type": "image", "name": "face", "label": ["अनुहार"]},
            {"type": "end_repeat"},
        ],
        "choices": [
            {"list_name": "yn", "name": "yes", "label": ["छ"]}, {"list_name": "yn", "name": "no", "label": ["छैन"]},
            {"list_name": "prog", "name": "water", "label": ["सिंचाई"]}, {"list_name": "prog", "name": "seed", "label": ["बीउ"]},
        ],
    }))
}

fn submission(i: u32, name: &str, program: &str, budget: u32, marks: u32) -> Value {
    json!({
        "_id": i, "_submission_time": format!("2026-12-{:02}T08:00:00", i),
        "who/name": name, "who/address": "कोहलपुर १४", "who/phone": format!("98480246{i:02}"), "who/program": program,
        "budget": budget.to_string(), "citizenship": if i.is_multiple_of(2) { "no" } else { "yes" }, "marks": marks.to_string(),
        "remarks": if i == 2 { "=1+1" } else { "ठीक छ" }, "visit": format!("2026-12-{:02}", 20 + i),
    })
}

fn submissions() -> Vec<Value> {
    vec![
        submission(1, "राम", "water", 1000, 40),
        submission(2, "सीता", "seed", 2000, 60),
        submission(3, "हरि & छोरा <प्रा.लि.>", "water", 3000, 80),
        submission(4, "गीता", "seed", 4000, 100),
        submission(5, "श्याम", "water", 5000, 20),
    ]
}

fn sheets(bytes: &[u8]) -> Vec<SheetView> {
    let package = Package::open(bytes).unwrap();
    Viewer::new(&package).unwrap().sheets(&package).unwrap()
}

fn run(design: &Design, rows: &[Value]) -> (Vec<Built>, Outcome) {
    run_with(design, rows, &|_| None)
}

fn run_with(design: &Design, rows: &[Value], photos: &dyn Fn(&Photo) -> Option<Vec<u8>>) -> (Vec<Built>, Outcome) {
    let schema = schema();
    let mut files = Vec::new();
    let outcome = build(
        &Source {
            template: TEMPLATE,
            report_name: "Office",
            design,
            schema: &schema,
            submissions: rows,
            linked: &[],
            today: "2026-12-29".parse().unwrap(),
            nepal: true,
            photos,
        },
        |file, _| {
            files.push(file);
            Ok(true)
        },
    )
    .unwrap();
    // For looking at in Excel: KEEP=/some/folder cargo test
    if let Ok(dir) = std::env::var("KEEP") {
        let test = std::thread::current().name().unwrap_or("test").to_owned();
        for f in &files {
            std::fs::write(format!("{dir}/{test}-{}.{}", f.name, f.extension), &f.bytes).unwrap();
        }
    }
    (files, outcome)
}

fn field(key: &str, format: Format) -> Part {
    Part::Field { key: key.into(), format }
}

fn cell(parts: Vec<Part>) -> CellContent {
    CellContent { parts }
}

/// The design the app proposes for the first sheet.
fn proposed() -> Design {
    let views = sheets(TEMPLATE);
    Design { sheets: vec![suggest_sheet(&views[0], &schema())], ..Default::default() }
}

fn part_text(bytes: &[u8], name: &str) -> String {
    String::from_utf8(Package::open(bytes).unwrap().get(name).unwrap().to_vec()).unwrap()
}

#[test]
fn proposes_the_whole_list() {
    let views = sheets(TEMPLATE);
    let layout = find_layout(&views[0]).unwrap();
    assert_eq!((layout.header, layout.head_row, layout.row, layout.last_row), ((5, 5), Some(6), 7, 9));
    let design = proposed();
    let keys: Vec<(&str, String)> = design.sheets[0]
        .cells
        .iter()
        .map(|(at, c)| {
            (
                at.as_str(),
                match &c.parts[0] {
                    Part::Field { key, .. } => key.clone(),
                    other => format!("{other:?}").chars().take(4).collect(),
                },
            )
        })
        .collect();
    let expected = [
        ("A7", "Auto"),
        ("B7", "who/name"),
        ("C7", "who/address"),
        ("D7", "who/phone"),
        ("E7", "budget"),
        ("F7", "citizenship"),
        ("G7", "marks"),
        ("I7", "remarks"),
    ];
    assert_eq!(keys, expected.map(|(a, k)| (a, k.to_owned())));
}

#[test]
fn a_longer_list_moves_everything_under_it() {
    let (files, outcome) = run(&proposed(), &submissions());
    assert_eq!(outcome, Outcome { used: 5, total: 5, ..Default::default() });
    let views = sheets(&files[0].bytes);
    let s = &views[0];
    // Rows 7-11 replace 7-9: what was in row 10 is in 12.
    assert_eq!(s.text(7, 2), "राम");
    assert_eq!(s.text(9, 2), "हरि & छोरा <प्रा.लि.>");
    assert_eq!(s.text(11, 1), "5");
    assert_eq!((s.text(7, 6), s.text(8, 6)), ("✓", "✗"));
    assert_eq!(s.text(8, 9), "=1+1", "typed text is never a formula");
    assert!(!s.cell(8, 9).unwrap().formula);
    assert_eq!((s.text(12, 4), s.text(12, 5)), ("जम्मा", "15000"));
    assert_eq!(s.text(12, 7), "60", "an average of one cell of the list is of the whole list");
    assert_eq!((s.text(7, 8), s.text(10, 8)), ("40.0", "100.0"), "shared formulas follow their row");
    assert_eq!(s.text(14, 1), "तयार गर्ने");
    assert_eq!(s.cell(14, 1).unwrap().span, Some((3, 1)));
    assert_eq!((views[1].text(1, 2), views[1].text(2, 2)), ("15000", "5"), "other sheets follow");

    let sheet = part_text(&files[0].bytes, "xl/worksheets/sheet1.xml");
    for wanted in [r#"sqref="I7:I11""#, r#"sqref="G7:G11""#, r#"<autoFilter ref="A5:I11""#, "$G7&lt;50"] {
        assert!(sheet.contains(wanted), "{wanted}");
    }
    assert!(part_text(&files[0].bytes, "xl/workbook.xml").contains("$A$1:$I$16"), "print area");
    let drawing = part_text(&files[0].bytes, "xl/drawings/drawing1.xml");
    assert!(drawing.contains("<xdr:row>13</xdr:row>") || drawing.contains("<row>13</row>"), "picture: {drawing}");
    let chart = part_text(&files[0].bytes, "xl/charts/chart1.xml");
    assert!(chart.contains("$E$7:$E$11"), "{chart}");
    let names: Vec<String> = Package::open(&files[0].bytes).unwrap().names().map(str::to_owned).collect();
    let notes = names.iter().find(|n| n.contains("comment") && n.ends_with(".xml")).unwrap();
    assert!(part_text(&files[0].bytes, notes).contains(r#"ref="A14""#));
}

#[test]
fn a_shorter_list_leaves_no_old_entries() {
    let (files, _) = run(&proposed(), &submissions()[..1]);
    let s = &sheets(&files[0].bytes)[0];
    assert_eq!(s.text(7, 2), "राम");
    assert_eq!((s.text(8, 4), s.text(8, 5)), ("जम्मा", "1000"));
    assert!(!part_text(&files[0].bytes, "xl/worksheets/sheet1.xml").contains("पुरानो"));
}

#[test]
fn groups_repeat_their_heading_and_total() {
    let mut design = proposed();
    let sheet = &mut design.sheets[0];
    let list = sheet.list.as_mut().unwrap();
    list.group = Some(GroupDesign { by: "who/program".into(), head_row: Some(6), foot_row: Some(10) });
    list.sort = vec![Sort { key: "marks".into(), descending: true }];
    let text = |t: &str| Part::Text { text: t.into() };
    let auto = |what| Part::Auto { what, format: Format::default() };
    sheet.cells.insert(
        "A6".into(),
        cell(vec![text("("), auto(Auto::GroupLetter), text(") "), field("who/program", Format::default())]),
    );
    let bs = |pick| Format { date: DateStyle::Bs, digits: Digits::Nepali, pick, ..Default::default() };
    sheet.cells.insert(
        "A4".into(),
        cell(vec![text("मिति "), field("visit", bs(Pick::Smallest)), text(" देखि "), field("visit", bs(Pick::Largest))]),
    );
    let (files, _) = run(&design, &submissions());
    let s = &sheets(&files[0].bytes)[0];
    assert_eq!(s.text(4, 1), "मिति २०८३/९/६ देखि २०८३/९/१०");
    // In the order of the form's choices: water (3 people), then seed (2).
    assert_eq!((s.text(6, 1), s.text(11, 1)), ("(क) सिंचाई", "(ख) बीउ"));
    assert_eq!(s.cell(11, 1).unwrap().span, Some((9, 1)));
    let names: Vec<&str> = [7, 8, 9, 12, 13].iter().map(|r| s.text(*r, 2)).collect();
    assert_eq!(names, ["हरि & छोरा <प्रा.लि.>", "राम", "श्याम", "गीता", "सीता"]);
    assert_eq!((s.text(10, 5), s.text(14, 5)), ("9000", "6000"), "each group adds up its own");
    assert_eq!(s.text(12, 1), "4", "numbers run on");
    assert_eq!(s.text(16, 1), "तयार गर्ने");
}

#[test]
fn one_file_per_person_and_a_real_date() {
    let design = Design {
        split: Split::PerSubmission,
        file_name: vec![field("who/name", Format::default())],
        sheets: vec![SheetDesign {
            name: "Card".into(),
            list: None,
            cells: [
                ("B1".to_owned(), cell(vec![field("who/name", Format::default())])),
                ("B2".to_owned(), cell(vec![field("visit", Format::default())])),
            ]
            .into(),
        }],
        ..Default::default()
    };
    let mut rows = submissions();
    rows.push(submission(6, "राम", "seed", 1, 1));
    let (files, _) = run(&design, &rows);
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["राम", "सीता", "हरि & छोरा -प्रा.लि", "गीता", "श्याम", "राम"]);
    let card = &sheets(&files[1].bytes)[3];
    assert_eq!((card.text(1, 2), card.text(2, 2)), ("सीता", "2026-12-22"));
}

#[test]
fn an_excel_table_grows_with_its_rows() {
    let design = Design {
        sheets: vec![SheetDesign {
            name: "Table".into(),
            list: Some(ListDesign { row: 2, last_row: 3, ..Default::default() }),
            cells: [
                ("A2".to_owned(), cell(vec![field("who/name", Format::default())])),
                ("C2".to_owned(), cell(vec![field("marks", Format::default())])),
            ]
            .into(),
        }],
        ..Default::default()
    };
    let (files, _) = run(&design, &submissions());
    assert!(part_text(&files[0].bytes, "xl/tables/table1.xml").contains(r#"ref="A1:C6""#));
    let s = &sheets(&files[0].bytes)[2];
    assert_eq!((s.text(6, 1), s.text(1, 5)), ("श्याम", "300"));
}

#[test]
fn filters_and_newest_only() {
    let mut design = proposed();
    let list = design.sheets[0].list.as_mut().unwrap();
    list.filters = vec![
        Filter { key: "who/program".into(), op: FilterOp::Is, value: "water".into() },
        Filter { key: "_submission_time".into(), op: FilterOp::AtMost, value: "2026-12-05".into() },
    ];
    list.newest_per = Some("who/name".into());
    let mut rows = submissions();
    let mut again = submission(4, "राम", "water", 7, 7);
    again["_id"] = json!(99);
    rows.push(again);
    rows.push(submission(9, "ढिलो", "water", 1, 1));
    let (files, outcome) = run(&design, &rows);
    let s = &sheets(&files[0].bytes)[0];
    assert_eq!((outcome.used, outcome.total), (4, 7));
    let names: Vec<&str> = (7..=9).map(|r| s.text(r, 2)).collect();
    assert_eq!(names, ["हरि & छोरा <प्रा.लि.>", "राम", "श्याम"]);
    assert_eq!(s.text(8, 5), "7", "the newest of the two");
}

#[test]
fn nothing_matches_and_a_question_is_gone() {
    let mut design = proposed();
    design.sheets[0].list.as_mut().unwrap().filters =
        vec![Filter { key: "budget".into(), op: FilterOp::AtLeast, value: "999999".into() }];
    let (files, outcome) = run(&design, &submissions());
    assert!(files.is_empty());
    assert_eq!(outcome.used, 0);

    let mut design = proposed();
    design.sheets[0].cells.insert("I7".into(), cell(vec![field("gone/away", Format::default())]));
    let (files, outcome) = run(&design, &submissions());
    assert_eq!(files.len(), 1);
    assert!(outcome.warnings[0].contains("away"), "{:?}", outcome.warnings);
}

#[test]
fn a_household_in_one_cell_or_one_row_each() {
    let mut rows = submissions()[..3].to_vec();
    rows[0]["member"] =
        json!([{"member/called": "माया", "member/age": "40"}, {"member/called": "राजु", "member/age": "9"}]);
    rows[1]["member"] = json!([{"member/called": "सानु", "member/age": "9"}]);
    let mut design = proposed();
    let sheet = &mut design.sheets[0];
    sheet.cells.insert("C7".into(), cell(vec![field("member/called", Format::default())]));
    sheet.cells.insert("H7".into(), cell(vec![field("member/age", Format::default())]));
    let sum = Format { pick: Pick::Sum, ..Default::default() };
    sheet.cells.insert("A3".into(), cell(vec![field("member/age", sum)]));
    let (files, _) = run(&design, &rows);
    let s = &sheets(&files[0].bytes)[0];
    let column = |c: u32| (7..=9).map(|r| s.text(r, c)).collect::<Vec<_>>();
    assert_eq!(column(3), ["माया, राजु", "सानु", ""]);
    // The template shows one digit after the point here.
    assert_eq!(column(8), ["40, 9", "9.0", ""]);
    assert_eq!(s.text(3, 1), "58");

    design.sheets[0].list.as_mut().unwrap().repeat = Some("member".into());
    let (files, _) = run(&design, &rows);
    let s = &sheets(&files[0].bytes)[0];
    let column = |c: u32| (7..=9).map(|r| s.text(r, c)).collect::<Vec<_>>();
    assert_eq!((column(2), column(3)), (vec!["राम", "राम", "सीता"], vec!["माया", "राजु", "सानु"]));
    assert_eq!((column(8), s.text(3, 1)), (vec!["40.0", "9.0", "9.0"], "58"));
}

#[test]
fn a_list_without_entries_has_one_blank_row() {
    let mut design = proposed();
    let sheet = &mut design.sheets[0];
    let list = sheet.list.as_mut().unwrap();
    list.repeat = Some("member".into());
    list.group = Some(GroupDesign { by: "who/program".into(), head_row: Some(6), foot_row: Some(10) });
    sheet.cells.insert("A6".into(), cell(vec![field("who/program", Format::default())]));
    // The template has a formula here.
    sheet.cells.insert("H7".into(), cell(vec![field("member/age", Format::default())]));
    let (files, _) = run(&design, &submissions()[..1]);
    let s = &sheets(&files[0].bytes)[0];
    assert_eq!((s.text(6, 1), s.text(7, 2), s.text(7, 8)), ("", "", ""));
    assert_eq!((s.text(8, 4), s.text(10, 1)), ("जम्मा", "तयार गर्ने"));
}

#[test]
fn ticks_suit_the_font_of_the_cell() {
    let mut design = proposed();
    let Part::Field { format, .. } = &design.sheets[0].cells["F7"].parts[0] else { panic!() };
    assert_eq!(format.replace["yes"], "✓");
    // The same answer in a cell with an ordinary font.
    let same = design.sheets[0].cells["F7"].clone();
    design.sheets[0].cells.insert("I7".into(), same);
    let (files, _) = run(&design, &submissions());
    let sheet = part_text(&files[0].bytes, "xl/worksheets/sheet1.xml");
    assert!(sheet.contains(">Ö</t>") && sheet.contains(">´</t>") && sheet.contains(">✓</t>"));
}

fn attached(row: &mut Value, name: &str, xpath: &str) {
    if row["_attachments"].is_null() {
        row["_attachments"] = json!([]);
    }
    row["_attachments"].as_array_mut().unwrap().push(json!({
        "uid": format!("att-{name}"), "question_xpath": xpath, "mimetype": "image/jpeg", "is_deleted": false,
        "media_file_basename": name, "download_url": format!("https://x.org/{name}"),
    }));
}

fn photo_format() -> Format {
    Format { photo: true, ..Default::default() }
}

/// 400 by 300, or upright.
fn picture(photo: &Photo) -> Option<Vec<u8>> {
    let (w, h) = if photo.name.starts_with("tall") { (300, 400) } else { (400, 300) };
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 30])).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    (!photo.name.starts_with("lost")).then(|| out.into_inner())
}

#[test]
fn puts_photos_in_their_cells() {
    let mut rows = submissions();
    for (i, name) in ["wide1.jpg", "tall2.jpg", "lost3.jpg", "wide4.jpg"].iter().enumerate() {
        rows[i]["photo"] = json!(name);
        attached(&mut rows[i], name, "photo");
    }
    // Two members with a photo each, and one that never arrived.
    rows[0]["member"] =
        json!([{"member/face": "wideA.jpg"}, {"member/face": "tallB.jpg"}, {"member/face": "never.jpg"}]);
    attached(&mut rows[0], "wideA.jpg", "member[1]/face");
    attached(&mut rows[0], "tallB.jpg", "member[2]/face");
    let mut design = proposed();
    design.sheets[0].cells.insert("I7".into(), cell(vec![field("photo", photo_format())]));
    design.sheets[0].cells.insert("C7".into(), cell(vec![field("member/face", photo_format())]));
    // Next to text there is only room for the name.
    let text = Part::Text { text: "फोटो: ".into() };
    design.sheets[0].cells.insert("D7".into(), cell(vec![text, field("photo", photo_format())]));
    // On a sheet without any drawing, in a cell of its own.
    let card = SheetDesign {
        name: "Card".into(),
        cells: [("B2".to_owned(), cell(vec![field("photo", photo_format())]))].into(),
        list: None,
    };
    design.sheets.push(card);
    let (files, outcome) = run_with(&design, &rows, &picture);
    assert_eq!(outcome.missing_photos, 1);
    let package = Package::open(&files[0].bytes).unwrap();
    let views = Viewer::new(&package).unwrap().sheets_with_pictures(&package).unwrap();
    let sheet = &views[0];
    let mut at: Vec<(u32, u32)> = sheet.pictures.iter().map(|p| (p.row, p.col)).collect();
    at.sort_unstable();
    // The template's own green picture went down from row 12 to 14 with the list.
    assert_eq!(at, [(7, 3), (7, 3), (7, 9), (8, 9), (10, 9), (14, 4)]);
    assert_eq!((sheet.text(9, 9), sheet.text(7, 9), sheet.text(11, 9)), ("lost3.jpg", "", ""));
    assert_eq!((sheet.text(7, 4), sheet.text(7, 3)), ("फोटो: wide1.jpg", ""));
    let height = |r: u32| sheet.rows.iter().find(|x| x.row == r).unwrap().height;
    assert_eq!((height(7), height(11)), (100.0, 20.0 * 4.0 / 3.0), "only rows with a photo get taller");
    for p in &sheet.pictures[1..] {
        let width = sheet.columns[p.col as usize - 1];
        assert!(p.left >= 0.0 && p.left + p.width <= width + 1.0 && p.top + p.height <= 100.0, "{p:?}");
        let ratio = p.width / p.height;
        assert!((ratio - 4.0 / 3.0).abs() < 0.02 || (ratio - 0.75).abs() < 0.02, "{ratio}");
    }
    // One submission's photo is written once a sheet, and the workbook still says what everything is.
    assert_eq!(package.names().filter(|n| n.starts_with("xl/media/photo")).count(), 6);
    assert_eq!(views.iter().find(|v| v.name == "Card").unwrap().pictures.len(), 1);
    let types = part_text(&files[0].bytes, "[Content_Types].xml");
    assert_eq!(types.matches("Extension=\"jpeg\"").count(), 1);
}

fn found(design: &Design, rows: &[Value]) -> Vec<Finding> {
    let schema = schema();
    check(&Source {
        template: TEMPLATE,
        report_name: "Office",
        design,
        schema: &schema,
        submissions: rows,
        linked: &[],
        today: "2026-12-29".parse().unwrap(),
        nepal: true,
        photos: &|_| None,
    })
}

#[test]
fn points_out_what_is_odd() {
    let names = ["राम", "सीता", "हरि", "गीता", "श्याम", "मीना", "विष्णु", "लक्ष्मी", "गोपाल", "सरिता"];
    let mut rows: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(i, n)| submission(i as u32 + 1, n, "water", 1000 + 100 * i as u32, 50))
        .collect();
    let mut design = proposed();
    design.sheets[0].cells.insert("I7".into(), cell(vec![field("visit", Format::default())]));
    assert!(found(&design, &rows).is_empty(), "{:?}", found(&design, &rows));

    rows[1].as_object_mut().unwrap().remove("who/address");
    rows[2]["budget"] = json!("150000");
    rows[3]["visit"] = json!("2083-09-14");
    // The same person again, typed a little differently.
    rows[9]["who/name"] = json!(" राम ");
    rows[9]["who/phone"] = json!("९८४८०२४६०१");
    let all = found(&design, &rows);
    let seen: Vec<_> = all.iter().map(|f| (f.kind, f.submission, f.who.as_str())).collect();
    assert_eq!(seen.len(), 4, "{all:?}");
    assert!(seen.contains(&(FindingKind::Missing, 2, "सीता")));
    assert!(seen.contains(&(FindingKind::Number, 3, "हरि")));
    assert!(seen.contains(&(FindingKind::Date, 4, "गीता")));
    assert!(seen.contains(&(FindingKind::Duplicate, 10, "राम")));
    let number = all.iter().find(|f| f.kind == FindingKind::Number).unwrap();
    assert_eq!((number.label.as_str(), number.answer.as_str()), ("बजेट", "150000"));
    assert!(number.why.contains("Most are between 1,300 and 1,800"), "{}", number.why);

    // An answer that stays the same keeps its mark, a new one gets another.
    assert_eq!(found(&design, &rows).iter().find(|f| f.kind == FindingKind::Number).unwrap().mark, number.mark);
    rows[2]["budget"] = json!("160000");
    assert_ne!(found(&design, &rows).iter().find(|f| f.kind == FindingKind::Number).unwrap().mark, number.mark);

    // Someone who says what to write without an answer knows that some are missing.
    let expected = field("who/address", Format { empty: "—".into(), ..Default::default() });
    let address = design.sheets[0]
        .cells
        .iter()
        .find(|(_, c)| matches!(&c.parts[..], [Part::Field { key, .. }] if key == "who/address"));
    let address = address.unwrap().0.clone();
    design.sheets[0].cells.insert(address, cell(vec![expected]));
    design.sheets[0].list.as_mut().unwrap().newest_per = Some("who/phone".into());
    let kinds: Vec<_> = found(&design, &rows).iter().map(|f| f.kind).collect();
    assert_eq!(kinds, [FindingKind::Number, FindingKind::Date]);

    // Names that many have: the phone tells them apart, and both together do not happen twice.
    let common =
        |i: u32| submission(i, ["राम थापा", "सीता थापा", "हरि थापा", "गीता थापा"][i as usize % 4], "water", i, 50);
    let mut rows: Vec<Value> = (1..=12).map(common).collect();
    let twice =
        |rows: &[Value]| found(&proposed(), rows).into_iter().filter(|f| f.kind == FindingKind::Duplicate).count();
    rows[10]["who/phone"] = rows[1]["who/phone"].clone();
    assert_eq!(twice(&rows), 0, "a family's phone");
    rows[9]["who/phone"] = rows[1]["who/phone"].clone();
    assert_eq!(twice(&rows), 1);

    // Two that are the same in everything, however few there are.
    let two = [submission(1, "राम", "water", 1, 1), submission(1, "राम", "water", 1, 1)];
    assert_eq!(found(&proposed(), &two).iter().map(|f| f.kind).collect::<Vec<_>>(), [FindingKind::Duplicate]);
}
