//! Fills a made-up office form (fixtures/make.py) and reads it back.

use kobo_bifrost_reports_lib::kobo::form::FormSchema;
use kobo_bifrost_reports_lib::photo::Photo;
use kobo_bifrost_reports_lib::report::blanks;
use kobo_bifrost_reports_lib::report::build::{Built, Outcome, Source, build};
use kobo_bifrost_reports_lib::report::check::{Finding, FindingKind, check};
use kobo_bifrost_reports_lib::report::model::*;
use kobo_bifrost_reports_lib::report::suggest::{
    find_layout, find_layouts, suggest_across, suggest_list, suggest_sheet,
};
use kobo_bifrost_reports_lib::xlsx::Package;
use kobo_bifrost_reports_lib::xlsx::view::{SheetView, Viewer};
use serde_json::{Value, json};

mod office;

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
    run_form(&schema(), design, rows, photos)
}

fn run_form(
    schema: &FormSchema,
    design: &Design,
    rows: &[Value],
    photos: &dyn Fn(&Photo) -> Option<Vec<u8>>,
) -> (Vec<Built>, Outcome) {
    run_file(TEMPLATE, schema, design, rows, photos)
}

fn run_file(
    template: &[u8],
    schema: &FormSchema,
    design: &Design,
    rows: &[Value],
    photos: &dyn Fn(&Photo) -> Option<Vec<u8>>,
) -> (Vec<Built>, Outcome) {
    let mut files = Vec::new();
    let outcome = build(
        &Source {
            template,
            report_name: "Office",
            design,
            schema,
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
    CellContent::of(parts)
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
    let list = &mut sheet.lists[0];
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
            cells: [
                ("B1".to_owned(), cell(vec![field("who/name", Format::default())])),
                ("B2".to_owned(), cell(vec![field("visit", Format::default())])),
            ]
            .into(),
            ..Default::default()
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
            lists: vec![ListDesign { row: 2, last_row: 3, ..Default::default() }],
            cells: [
                ("A2".to_owned(), cell(vec![field("who/name", Format::default())])),
                ("C2".to_owned(), cell(vec![field("marks", Format::default())])),
            ]
            .into(),
            ..Default::default()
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
    let list = &mut design.sheets[0].lists[0];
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
    design.sheets[0].lists[0].filters =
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

    design.sheets[0].lists[0].repeat = Some("member".into());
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
    let list = &mut sheet.lists[0];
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
        ..Default::default()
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
    design.sheets[0].lists[0].newest_per = Some("who/phone".into());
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

/// Leaves out what nobody was asked, in a form that asks these questions only of some.
fn run_asked(design: &Design, conditional: &[&str], rows: &[Value]) -> Vec<Built> {
    let mut schema = schema();
    for field in schema.fields.iter_mut().filter(|f| conditional.contains(&f.key.as_str())) {
        field.conditional = true;
    }
    let mut design = design.clone();
    design.sheets.iter_mut().flat_map(|s| &mut s.lists).for_each(|l| l.skip_unasked = true);
    run_form(&schema, &design, rows, &|_| None).0
}

fn without(keys: &[&str], mut rows: Vec<Value>) -> Vec<Value> {
    for row in &mut rows {
        row.as_object_mut().unwrap().retain(|k, _| !keys.contains(&k.as_str()));
    }
    rows
}

fn widths(sheet: &SheetView) -> Vec<f64> {
    sheet.columns.iter().map(|w| ((w - 5.0) / 7.0).round()).collect()
}

#[test]
fn a_column_nobody_was_asked_for_is_left_out() {
    let rows = without(&["who/address", "remarks"], submissions());
    let files = run_asked(&proposed(), &["who/address", "remarks"], &rows);
    let views = sheets(&files[0].bytes);
    let s = &views[0];
    let heads: Vec<&str> = (1..=8).map(|c| s.text(5, c)).collect();
    assert_eq!(heads, ["क्र.सं.", "आवेदकको नाम", "मोबाईल नं.", "बजेट", "नागरिकता प्रतिलिपि", "अङ्क", "प्रतिशत", ""]);
    assert_eq!(widths(s), [6.0, 20.0, 13.0, 11.0, 12.0, 8.0, 9.0]);
    assert_eq!((s.text(7, 2), s.text(7, 3), s.text(7, 5)), ("राम", "9848024601", "✓"));
    // What was merged over the columns is merged over the ones that are left.
    let span = |r, c| s.cell(r, c).unwrap().span;
    assert_eq!(
        (span(1, 1), span(6, 1), span(14, 1), span(14, 6)),
        (Some((7, 1)), Some((7, 1)), Some((2, 1)), Some((2, 1)))
    );
    assert_eq!((s.text(12, 3), s.text(12, 4), s.text(12, 6), s.text(14, 6)), ("जम्मा", "15000", "60", "सदर गर्ने"));
    assert_eq!((s.text(7, 7), s.text(10, 7)), ("40.0", "100.0"), "formulas point at the same marks");
    assert_eq!((views[1].text(1, 2), views[1].text(2, 2)), ("15000", "5"), "other sheets follow");

    let sheet = part_text(&files[0].bytes, "xl/worksheets/sheet1.xml");
    assert!(sheet.contains(r#"<autoFilter ref="A5:G11""#) && sheet.contains(r#"sqref="F7:F11""#), "{sheet}");
    assert!(sheet.contains("$F7&lt;50") && !sheet.contains("dataValidation"), "its list of remarks went with it");
    assert!(part_text(&files[0].bytes, "xl/workbook.xml").contains("$A$1:$G$16"), "print area");
    assert!(part_text(&files[0].bytes, "xl/charts/chart1.xml").contains("$D$7:$D$11"));
    let drawing = part_text(&files[0].bytes, "xl/drawings/drawing1.xml");
    assert!(drawing.contains("<xdr:col>2</xdr:col>") || drawing.contains("<col>2</col>"), "{drawing}");
}

#[test]
fn a_column_stays_when_it_is_needed() {
    let all = ["who/address", "remarks"];
    let columns = |rows: &[Value], asked: &[&str], design: &Design| {
        let files = run_asked(design, asked, rows);
        let view = sheets(&files[0].bytes).swap_remove(0);
        (view.columns.len(), widths(&view), files)
    };
    let nobody = without(&all, submissions());
    // One answer is enough.
    let mut one = nobody.clone();
    one[3]["who/address"] = json!("ठाउँ");
    assert_eq!(columns(&one, &all, &proposed()).0, 8);
    // Everybody was asked, and nobody answered: the column is there to be filled in by hand.
    assert_eq!(columns(&nobody, &["remarks"], &proposed()).0, 8);
    // Something is written where there is no answer.
    let mut design = proposed();
    design.sheets[0]
        .cells
        .insert("C7".into(), cell(vec![field("who/address", Format { empty: "✗".into(), ..Default::default() })]));
    assert_eq!(columns(&nobody, &all, &design).0, 8);
    // Nobody asked for it: everything is as before.
    let (files, _) = run(&proposed(), &nobody);
    assert_eq!(sheets(&files[0].bytes)[0].columns.len(), 9);

    // "जम्मा" and "पूर्णाङ्क" stand in these columns under the list.
    let more = ["who/phone", "citizenship", "budget"];
    let rows = without(&more, submissions());
    let (count, wide, files) = columns(&rows, &more, &proposed());
    // Other sheets use the total of the budget, so that column is only hidden.
    assert_eq!((count, wide), (9, vec![6.0, 20.0, 22.0, 13.0, 0.0, 12.0, 8.0, 9.0, 18.0]));
    let sheet = part_text(&files[0].bytes, "xl/worksheets/sheet1.xml");
    assert_eq!(sheet.matches("hidden=\"1\"").count(), 1, "{sheet}");
    let all_text: String = files.iter().map(|f| part_text(&f.bytes, "xl/worksheets/sheet1.xml")).collect();
    assert!(!all_text.contains("#REF!"));
}

#[test]
fn every_file_has_its_own_columns() {
    let mut design = proposed();
    design.split = Split::PerValue { key: "who/program".into() };
    let mut rows = submissions();
    for row in rows.iter_mut().filter(|r| r["who/program"] == "seed") {
        row.as_object_mut().unwrap().remove("remarks");
    }
    let files = run_asked(&design, &["remarks"], &rows);
    let count: Vec<usize> = files.iter().map(|f| sheets(&f.bytes)[0].columns.len()).collect();
    assert_eq!((files.len(), count), (2, vec![9, 8]));
}

/// As the page does it: what is set up after the new column moves one to the right.
fn add_column(design: &mut Design, sheet: usize, new: AddedColumn, cells: &[(u32, CellContent)]) {
    use kobo_bifrost_reports_lib::xlsx::refs::{CellRef, cell_name};
    let sheet = &mut design.sheets[sheet];
    let moved = |col: u32| if col >= new.col { col + 1 } else { col };
    sheet.cells = std::mem::take(&mut sheet.cells)
        .into_iter()
        .map(|(at, content)| (CellRef::parse(&at).unwrap(), content))
        .map(|(at, content)| (cell_name(at.row, moved(at.col)), content))
        .collect();
    sheet.cells.extend(cells.iter().map(|(row, content)| (cell_name(*row, new.col), content.clone())));
    sheet.added.iter_mut().for_each(|a| a.col = moved(a.col));
    sheet.added.push(new);
}

fn words(text: &str) -> CellContent {
    cell(vec![Part::Text { text: text.into() }])
}

#[test]
fn an_added_column_looks_like_the_one_beside_it() {
    let mut design = proposed();
    let visit = Format { date: DateStyle::Iso, ..Default::default() };
    let answer = cell(vec![field("visit", visit)]);
    // After the last one, then in the middle, in front of the budget.
    add_column(&mut design, 0, AddedColumn { col: 10, like_next: false }, &[(5, words("भ्रमण")), (7, answer)]);
    let program = cell(vec![field("who/program", Format::default())]);
    add_column(&mut design, 0, AddedColumn { col: 5, like_next: true }, &[(5, words("कार्यक्रम")), (7, program)]);
    let (files, _) = run(&design, &submissions());
    let views = sheets(&files[0].bytes);
    let s = &views[0];
    assert_eq!(widths(s), [6.0, 20.0, 22.0, 13.0, 11.0, 11.0, 12.0, 8.0, 9.0, 18.0, 18.0]);
    assert_eq!((s.text(5, 5), s.text(7, 5), s.text(8, 5)), ("कार्यक्रम", "सिंचाई", "बीउ"));
    assert_eq!((s.text(5, 11), s.text(8, 11)), ("भ्रमण", "2026-12-22"));
    assert_eq!((s.text(5, 6), s.text(7, 6), s.text(12, 6)), ("बजेट", "1000", "15000"));
    let look = |r: u32, c: u32| s.styles[s.cell(r, c).unwrap().style as usize].clone();
    for (new, beside) in [(5, 6), (11, 10)] {
        for row in [5, 7, 11] {
            let (a, b) = (look(row, new), look(row, beside));
            assert_eq!((a.bold, a.size, &a.fill, a.borders, a.wrap), (b.bold, b.size, &b.fill, b.borders, b.wrap));
            assert!(a.borders == [true; 4], "row {row}");
        }
    }
    // Titles go over all of it; a signature in the middle only gets wider where it was.
    let span = |r, c| s.cell(r, c).unwrap().span;
    assert_eq!((span(1, 1), span(6, 1), span(14, 1)), (Some((11, 1)), Some((11, 1)), Some((3, 1))));
    assert_eq!((s.text(14, 8), span(14, 8)), ("सदर गर्ने", Some((4, 1))));
    assert_eq!((s.text(7, 9), views[1].text(1, 2)), ("40.0", "15000"));
    let sheet = part_text(&files[0].bytes, "xl/worksheets/sheet1.xml");
    assert!(sheet.contains(r#"<autoFilter ref="A5:K11""#) && sheet.contains(r#"sqref="J7:J11""#), "{sheet}");
    assert!(part_text(&files[0].bytes, "xl/workbook.xml").contains("$A$1:$K$16"), "print area");
}

#[test]
fn an_added_column_takes_no_dates_or_greek_letters_along() {
    let mut design = proposed();
    // Beside the percentages, and beside ticks in the Symbol font.
    let marks = cell(vec![field("marks", Format::default())]);
    add_column(&mut design, 0, AddedColumn { col: 9, like_next: false }, &[(7, marks)]);
    let name = cell(vec![field("remarks", Format::default())]);
    add_column(&mut design, 0, AddedColumn { col: 7, like_next: false }, &[(7, name)]);
    let tick = design.sheets[0].cells["F7"].clone();
    add_column(&mut design, 0, AddedColumn { col: 7, like_next: false }, &[(7, tick)]);
    let mut rows = submissions();
    rows[0]["remarks"] = json!("Needs a pump");
    let (files, _) = run(&design, &rows);
    let s = &sheets(&files[0].bytes)[0];
    assert_eq!((s.text(7, 10), s.text(7, 11)), ("40.0", "40"));
    assert_eq!((s.text(7, 6), s.text(7, 7)), ("✓", "✓"));
    assert_eq!(s.text(7, 8), "Needs a pump");
}

#[test]
fn an_excel_table_keeps_one_name_for_each_column() {
    let lists = vec![ListDesign { row: 2, last_row: 3, ..Default::default() }];
    let one = |at: &str, key: &str| (at.to_owned(), cell(vec![field(key, Format::default())]));
    let cells = [one("A2", "who/name"), one("B2", "who/address"), one("C2", "marks")].into();
    let mut design = Design {
        sheets: vec![SheetDesign { name: "Table".into(), lists, cells, ..Default::default() }],
        ..Default::default()
    };
    // Two columns called "Score" would be a damaged file to Excel.
    let budget = cell(vec![field("budget", Format::default())]);
    add_column(&mut design, 0, AddedColumn { col: 4, like_next: false }, &[(1, words("Score")), (2, budget.clone())]);
    let (files, _) = run(&design, &submissions());
    let table = part_text(&files[0].bytes, "xl/tables/table1.xml");
    assert!(table.contains(r#"ref="A1:D6""#) && table.contains(r#"<tableColumns count="4""#), "{table}");
    let s = &sheets(&files[0].bytes)[2];
    assert_eq!((s.text(1, 4), s.text(6, 4), s.text(1, 6)), ("Score2", "5000", "300"));
    assert!(table.contains(r#"name="Score2""#), "{table}");

    let nobody = without(&["who/address", "marks"], submissions());
    let files = run_asked(&design, &["who/address", "marks"], &nobody);
    let table = part_text(&files[0].bytes, "xl/tables/table1.xml");
    assert!(table.contains(r#"ref="A1:C6""#) && !table.contains("Village"), "{table}");
    let s = &sheets(&files[0].bytes)[2];
    // The sum beside the table names the score, so it is only hidden.
    assert_eq!((s.text(1, 2), widths(s)[1], s.text(1, 3), s.text(6, 3)), ("Score", 0.0, "Score2", "5000"));
}

/// The sheet with headings in two levels and numbered columns.
fn levels(keys: &[(&str, &str)]) -> Design {
    let one = |(at, key): &(&str, &str)| ((*at).to_owned(), cell(vec![field(key, Format::default())]));
    let lists = vec![ListDesign { row: 5, last_row: 5, ..Default::default() }];
    let cells = keys.iter().map(one).collect();
    Design {
        sheets: vec![SheetDesign { name: "Levels".into(), lists, cells, ..Default::default() }],
        ..Default::default()
    }
}

#[test]
fn headings_in_two_levels_and_numbers_close_up() {
    let keys = [("B5", "who/name"), ("C5", "who/address"), ("D5", "marks"), ("E5", "budget"), ("F5", "remarks")];
    let design = levels(&keys);
    let row = |s: &SheetView, r: u32| (1..=5).map(|c| s.text(r, c).to_owned()).collect::<Vec<_>>();
    let rows = without(&["who/address", "marks"], submissions()[..2].to_vec());
    let files = run_asked(&design, &["who/address", "marks"], &rows);
    let s = &sheets(&files[0].bytes)[4];
    // "Papers" was over three columns, and "Approved by" began in one that is gone.
    assert_eq!(row(s, 2), ["No", "Name", "Papers", "Remarks", ""]);
    assert_eq!((s.text(3, 3), s.text(5, 3), s.text(8, 3)), ("Land", "1000", "Approved by"));
    assert_eq!(row(s, 4), ["१", "२", "३", "४", ""]);
    assert_eq!((s.cell(2, 4).unwrap().span, s.cell(6, 4).unwrap().span), (Some((2, 2)), Some((2, 1))));

    // A column that is merged over two goes as a whole.
    let rows = without(&["remarks"], submissions()[..2].to_vec());
    let s = &sheets(&run_asked(&design, &["remarks"], &rows)[0].bytes)[4];
    assert_eq!((s.columns.len(), s.cell(1, 1).unwrap().span), (5, Some((5, 1))));
    assert_eq!(row(s, 4), ["१", "२", "३", "४", "५"]);

    // The last column with the signature under it stays, although nobody was asked.
    let all = ["who/address", "marks", "budget"];
    let s = &sheets(&run_asked(&design, &all, &without(&all, submissions()))[0].bytes)[4];
    assert_eq!((s.text(2, 3), s.text(3, 3), s.text(11, 3)), ("Papers", "Land", "Approved by"));
}

#[test]
fn an_added_column_has_a_heading_over_two_rows_and_a_number() {
    let mut design = levels(&[("B5", "who/name"), ("F5", "remarks")]);
    let marks = cell(vec![field("marks", Format::default())]);
    add_column(&mut design, 0, AddedColumn { col: 8, like_next: false }, &[(2, words("Marks")), (5, marks.clone())]);
    add_column(&mut design, 0, AddedColumn { col: 3, like_next: false }, &[(2, words("Phone")), (5, marks)]);
    let (files, _) = run(&design, &submissions()[..2]);
    let s = &sheets(&files[0].bytes)[4];
    let span = |r, c| s.cell(r, c).unwrap().span;
    assert_eq!((s.text(2, 3), span(2, 3), s.text(2, 9), span(2, 9)), ("Phone", Some((1, 2)), "Marks", Some((1, 2))));
    assert_eq!(
        (s.text(2, 4), span(2, 4), span(5, 7), span(1, 1)),
        ("Papers", Some((3, 1)), Some((2, 1)), Some((9, 1)))
    );
    let numbers: Vec<&str> = (1..=9).map(|c| s.text(4, c)).collect();
    assert_eq!(numbers, ["१", "२", "३", "४", "५", "६", "७", "", "८"]);
    assert_eq!((s.text(5, 3), s.text(5, 7), s.text(5, 9)), ("40", "ठीक छ", "40"));
}

fn only(key: &str, op: FilterOp, value: &str) -> Vec<Filter> {
    vec![Filter { key: key.into(), op, value: value.into() }]
}

/// The sheet with two tables: the first for one programme, the second for the other.
fn two_lists() -> Design {
    let view = sheets(TEMPLATE).swap_remove(5);
    let layouts = find_layouts(&view);
    assert_eq!(
        layouts.iter().map(|l| (l.header, l.row, l.last_row)).collect::<Vec<_>>(),
        [((5, 5), 6, 7), ((11, 11), 12, 12)]
    );
    let mut sheet = suggest_list(&view, &layouts[0], &schema());
    let second = suggest_list(&view, &layouts[1], &schema());
    assert_eq!(second.cells.keys().collect::<Vec<_>>(), ["A12", "B12", "C12"]);
    sheet.cells.extend(second.cells);
    sheet.lists.extend(second.lists);
    sheet.lists[0].filters = only("who/program", FilterOp::Is, "water");
    sheet.lists[1].filters = only("who/program", FilterOp::Is, "seed");
    Design { sheets: vec![sheet], ..Default::default() }
}

fn column(sheet: &SheetView, col: u32, rows: std::ops::RangeInclusive<u32>) -> Vec<&str> {
    rows.map(|r| sheet.text(r, col)).collect()
}

#[test]
fn several_lists_have_conditions_of_their_own() {
    let mut design = two_lists();
    let sheet = &mut design.sheets[0];
    let count = || vec![Part::Auto { what: Auto::Count, format: Format::default() }];
    // Next to both titles, and at the top for all.
    sheet.cells.insert("B2".into(), cell(count()));
    sheet.cells.insert("B4".into(), CellContent { of_list: Some(6), ..cell(count()) });
    sheet.cells.insert("B10".into(), CellContent { of_list: Some(12), ..cell(count()) });
    // The order in which they were made does not matter.
    sheet.lists.reverse();
    sheet.lists[0].sort = vec![Sort { key: "budget".into(), descending: true }];
    let mut rows = submissions();
    // In neither of the lists.
    rows[4]["who/program"] = json!("other");
    rows.push(submission(6, "मीना", "seed", 6000, 10));
    let (files, outcome) = run(&design, &rows);
    assert_eq!((outcome.used, outcome.total), (5, 6));
    let views = sheets(&files[0].bytes);
    let s = &views[5];
    // Two rows for two old ones; the second list has two more than the template.
    assert_eq!(column(s, 2, 4..=8), ["2", "Name", "राम", "हरि & छोरा <प्रा.लि.>", ""]);
    assert_eq!(column(s, 2, 10..=15), ["3", "Name", "मीना", "गीता", "सीता", ""]);
    assert_eq!((column(s, 1, 12..=15), s.text(2, 2)), (vec!["1", "2", "3", "Total"], "5"));
    // Each total is about its own list, and so is every share.
    assert_eq!((s.text(8, 3), s.text(15, 3), s.text(17, 3)), ("4000", "12000", "16000"));
    assert_eq!((column(s, 4, 6..=7), column(s, 4, 12..=12)), (vec!["0.25", "0.75"], vec!["0.5"]));
    assert_eq!((s.text(19, 1), s.cell(19, 1).unwrap().span), ("Made by", Some((2, 1))));
    assert_eq!(views[1].text(3, 2), "3", "other sheets count the second list");
    let sheet = part_text(&files[0].bytes, "xl/worksheets/sheet6.xml");
    for wanted in [r#"sqref="C6:C7""#, "$C6&gt;3000", r#"sqref="C12:C14""#, "$C12&gt;3000"] {
        assert!(sheet.contains(wanted), "{wanted}: {sheet}");
    }
    assert!(!sheet.contains("old one"));
    assert!(part_text(&files[0].bytes, "xl/workbook.xml").contains("$A$1:$D$19"), "print area");
}

#[test]
fn the_first_list_moves_the_second_one() {
    let mut design = two_lists();
    let sheet = &mut design.sheets[0];
    sheet.lists[0].filters.clear();
    sheet.lists[1].filters = only("budget", FilterOp::AtLeast, "4000");
    sheet.lists[1].group = Some(GroupDesign { by: "who/program".into(), head_row: None, foot_row: Some(13) });
    sheet.cells.insert("D12".into(), cell(vec![field("photo", photo_format())]));
    let mut rows = submissions();
    for (i, name) in [(3, "wide4.jpg"), (4, "tall5.jpg")] {
        rows[i]["photo"] = json!(name);
        attached(&mut rows[i], name, "photo");
    }
    let (files, _) = run_with(&design, &rows, &picture);
    let package = Package::open(&files[0].bytes).unwrap();
    let views = Viewer::new(&package).unwrap().sheets_with_pictures(&package).unwrap();
    let s = &views[5];
    // Rows 6-10 replace 6-7, so everything after them is three rows further down.
    assert_eq!((column(s, 1, 6..=11), s.text(11, 3)), (vec!["1", "2", "3", "4", "5", "Total"], "15000"));
    // One group for each programme, with its own total.
    assert_eq!(column(s, 2, 13..=19), ["", "Name", "श्याम", "", "गीता", "", ""]);
    assert_eq!(column(s, 3, 15..=18), ["5000", "5000", "4000", "4000"]);
    let mut at: Vec<(u32, u32)> = s.pictures.iter().map(|p| (p.row, p.col)).collect();
    at.sort_unstable();
    assert_eq!(at, [(15, 4), (17, 4)], "photos move along");
    assert_eq!(s.text(22, 1), "Made by");
}

#[test]
fn a_list_without_entries_leaves_the_other_alone() {
    let (files, outcome) = run(&two_lists(), &submissions()[..1]);
    let s = &sheets(&files[0].bytes)[5];
    assert_eq!(outcome.used, 1);
    assert_eq!((s.text(6, 2), s.text(7, 1), s.text(7, 3)), ("राम", "Total", "1000"));
    assert_eq!((s.text(10, 2), s.text(11, 2), s.text(12, 1), s.text(12, 3)), ("Name", "", "Total", "0"));
    // Nobody in either of them: there is no file.
    let mut design = two_lists();
    design.sheets[0].lists.iter_mut().for_each(|l| l.filters = only("budget", FilterOp::AtLeast, "99999"));
    assert!(run(&design, &submissions()).0.is_empty());
}

#[test]
fn lists_do_not_share_rows() {
    let mut design = two_lists();
    design.sheets[0].lists[0].last_row = 12;
    let schema = schema();
    let rows = submissions();
    let source = Source {
        template: TEMPLATE,
        report_name: "Office",
        design: &design,
        schema: &schema,
        submissions: &rows,
        linked: &[],
        today: "2026-12-29".parse().unwrap(),
        nepal: false,
        photos: &|_| None,
    };
    let error = build(&source, |_, _| Ok(true)).unwrap_err().to_string();
    assert!(error.contains("row 6 and row 12"), "{error}");
}

#[test]
fn a_column_is_left_out_when_no_list_needs_it() {
    let mut design = two_lists();
    let sheet = &mut design.sheets[0];
    // In place of the shares.
    let phone = cell(vec![field("who/phone", Format::default())]);
    for at in ["D6", "D12"] {
        sheet.cells.insert(at.into(), phone.clone());
    }
    let nobody = without(&["who/phone"], submissions());
    let columns = |design: &Design, rows: &[Value]| {
        let files = run_asked(design, &["who/phone"], rows);
        let view = sheets(&files[0].bytes).swap_remove(5);
        // Three rows in the first list instead of two, so the second heading is one further down.
        (view.columns.len(), view.text(5, 4).to_owned(), view.text(12, 4).to_owned())
    };
    assert_eq!(columns(&design, &nobody), (3, "".into(), "".into()));
    // Someone in the second list was asked, so both keep it.
    let mut one = nobody.clone();
    one[1]["who/phone"] = json!("9800000000");
    assert_eq!(columns(&design, &one), (4, "Share".into(), "Share".into()));
    // Nothing goes into it in the second list, where its heading waits for someone with a pen.
    design.sheets[0].cells.remove("D12");
    assert_eq!(columns(&design, &nobody).0, 4);
}

/// The sheet with tables that grow to the right: one for each programme, and one that grows down
/// between them.
fn to_the_right() -> Design {
    let view = sheets(TEMPLATE).swap_remove(6);
    let first = suggest_across(&view, 5, None, &schema());
    let last = suggest_across(&view, 17, Some(2), &schema());
    let down = find_layouts(&view).into_iter().find(|l| l.row == 12).expect("the table between them");
    let mut sheet = suggest_list(&view, &down, &schema());
    let places = |s: &SheetDesign| s.lists.iter().map(|l| (l.row, l.last_row, l.across.unwrap())).collect::<Vec<_>>();
    assert_eq!(places(&first), [(3, 7, Across { col: 2, last_col: 3, ..Default::default() })]);
    assert_eq!(places(&last), [(16, 18, Across { col: 2, last_col: 2, ..Default::default() })]);
    for (part, program) in [(first, "water"), (last, "seed")] {
        sheet.cells.extend(part.cells);
        sheet.lists.extend(part.lists);
        sheet.lists.last_mut().unwrap().filters = only("who/program", FilterOp::Is, program);
    }
    // The form has a longer name for it.
    sheet.cells.insert("B4".into(), cell(vec![field("who/name", Format::default())]));
    sheet.cells.insert("B17".into(), cell(vec![field("who/name", Format::default())]));
    for at in ["B5", "B18"] {
        sheet.cells.insert(at.into(), cell(vec![field("budget", Format::default())]));
    }
    sheet.cells.insert("B6".into(), cell(vec![field("marks", Format::default())]));
    let texts = |at: &str| sheet.cells[at].parts.clone();
    let number = Part::Auto { what: Auto::RowNumber, format: Format::default() };
    assert_eq!(texts("B3"), [Part::Text { text: "Person ".into() }, number.clone()]);
    assert_eq!(texts("B16"), texts("B3"));
    Design { sheets: vec![sheet], ..Default::default() }
}

fn row(sheet: &SheetView, row: u32, cols: std::ops::RangeInclusive<u32>) -> Vec<&str> {
    cols.map(|c| sheet.text(row, c)).collect()
}

#[test]
fn a_list_grows_to_the_right() {
    let mut design = to_the_right();
    let sheet = &mut design.sheets[0];
    sheet.lists.retain(|l| l.row == 3);
    sheet.cells.retain(|at, _| ["B3", "B4", "B5", "B6"].contains(&at.as_str()));
    // Under the old total: it moves along.
    sheet.cells.insert("D4".into(), cell(vec![Part::Auto { what: Auto::Count, format: Format::default() }]));
    sheet.lists[0].filters.clear();
    let (files, outcome) = run(&design, &submissions());
    assert_eq!(outcome.used, 5);
    let views = sheets(&files[0].bytes);
    let s = &views[6];
    assert_eq!(row(s, 3, 1..=8), ["Details", "Person 1", "Person 2", "Person 3", "Person 4", "Person 5", "Total", ""]);
    assert_eq!(row(s, 4, 1..=7), ["Name", "राम", "सीता", "हरि & छोरा <प्रा.लि.>", "गीता", "श्याम", "5"]);
    assert_eq!(row(s, 5, 1..=7), ["Budget", "1000", "2000", "3000", "4000", "5000", "15000"]);
    // The average, and a share that each has worked out of its own column.
    assert_eq!((s.text(6, 7), s.text(7, 4), s.text(7, 7)), ("60", "0.2", ""));
    assert!(s.cell(5, 6).unwrap().style == s.cell(5, 2).unwrap().style && s.cell(7, 6).unwrap().formula);
    // Only its own rows move; the title over it is as wide as the table.
    assert_eq!((s.text(9, 1), s.text(9, 4), s.text(13, 3)), ("Made by", "Approved by", "0"));
    assert_eq!(s.cell(1, 1).unwrap().span, Some((7, 1)));
    assert_eq!(views[1].text(4, 2), "5", "other sheets count it");
    let xml = part_text(&files[0].bytes, "xl/worksheets/sheet7.xml");
    for wanted in [r#"sqref="B5:F5""#, "B$5&gt;3000", r#"sqref="B6:F6""#] {
        assert!(xml.contains(wanted), "{wanted}: {xml}");
    }
    assert!(!xml.contains("old one"));
    assert!(part_text(&files[0].bytes, "xl/workbook.xml").contains("$A$1:$G$20"), "print area");
    let notes = Package::open(&files[0].bytes).unwrap();
    let notes: Vec<&str> = notes.names().filter(|n| n.contains("comment") && n.ends_with(".xml")).collect();
    assert!(notes.iter().any(|n| part_text(&files[0].bytes, n).contains(r#"ref="G5""#)), "{notes:?}");
    // Something else stands in these columns, so they get wide enough for a name and never narrower.
    let wide = widths(s);
    assert!((1..6).all(|c| wide[c] >= wide[1]), "{wide:?}");
}

#[test]
fn lists_to_the_right_share_a_sheet_with_others() {
    let mut design = to_the_right();
    let sheet = &mut design.sheets[0];
    sheet.cells.insert("B6".into(), cell(vec![field("photo", photo_format())]));
    sheet.cells.insert("B17".into(), cell(vec![field("photo", photo_format())]));
    // The order in which they were made does not matter.
    sheet.lists.reverse();
    let mut rows = submissions();
    for (i, name) in [(1, "wide2.jpg"), (4, "tall5.jpg")] {
        rows[i]["photo"] = json!(name);
        attached(&mut rows[i], name, "photo");
    }
    let (files, outcome) = run_with(&design, &rows, &picture);
    assert_eq!(outcome.used, 5);
    let package = Package::open(&files[0].bytes).unwrap();
    let views = Viewer::new(&package).unwrap().sheets_with_pictures(&package).unwrap();
    let s = &views[6];
    assert_eq!(row(s, 5, 1..=6), ["Budget", "1000", "3000", "5000", "9000", ""]);
    // The one between them has five rows instead of one, so the last is four rows further down.
    assert_eq!(column(s, 3, 11..=17), ["Budget", "1000", "2000", "3000", "4000", "5000", "15000"]);
    assert_eq!(
        (row(s, 20, 1..=3), row(s, 22, 1..=4)),
        (vec!["Details", "Person 1", "Person 2"], vec!["Budget", "2000", "4000", ""])
    );
    assert_eq!((s.text(24, 1), s.text(24, 2)), ("Together", "30000"));
    let mut at: Vec<(u32, u32)> = s.pictures.iter().map(|p| (p.row, p.col)).collect();
    at.sort_unstable();
    assert_eq!(at, [(6, 4), (21, 2)], "photos are where their people are");
    // The other tables keep their columns, so the title does too.
    assert_eq!((s.cell(1, 1).unwrap().span, s.text(9, 4)), (Some((4, 1)), "Approved by"));
}

#[test]
fn groups_next_to_each_other_have_their_own_total() {
    let mut design = to_the_right();
    let sheet = &mut design.sheets[0];
    sheet.lists.retain(|l| l.row == 3);
    let list = &mut sheet.lists[0];
    list.filters.clear();
    list.group = Some(GroupDesign { by: "who/program".into(), ..Default::default() });
    list.across.as_mut().unwrap().foot_col = Some(4);
    sheet.cells.retain(|at, _| ["B3", "B4", "B5"].contains(&at.as_str()));
    sheet.cells.insert("D3".into(), cell(vec![field("who/program", Format::default())]));
    let (files, _) = run(&design, &submissions());
    let s = &sheets(&files[0].bytes)[6];
    let heads = ["Person 1", "Person 2", "Person 3", "सिंचाई", "Person 4", "Person 5", "बीउ", ""];
    assert_eq!(row(s, 3, 2..=9), heads);
    assert_eq!(row(s, 5, 2..=8), ["1000", "3000", "5000", "9000", "2000", "4000", "6000"]);
}

#[test]
fn a_list_to_the_right_without_entries_or_lines() {
    let mut design = to_the_right();
    let sheet = &mut design.sheets[0];
    sheet.lists.retain(|l| l.row != 12);
    sheet.cells.retain(|at, _| !at.ends_with("12"));
    // The first ends in E now and the second in B, which a title over both goes by.
    let (files, _) = run(&design, &submissions());
    assert_eq!(sheets(&files[0].bytes)[6].cell(1, 1).unwrap().span, Some((5, 1)));
    assert!(part_text(&files[0].bytes, "xl/workbook.xml").contains("$A$1:$E$20"), "nothing empty is printed");
    let (files, _) = run(&design, &submissions()[..1]);
    let s = &sheets(&files[0].bytes)[6];
    // One entry for two old ones, and an empty column for nobody.
    assert_eq!((row(s, 4, 1..=3), s.text(5, 3)), (vec!["Name", "राम", ""], "1000"));
    assert_eq!((row(s, 16, 1..=3), row(s, 17, 1..=2)), (vec!["Details", "", ""], vec!["Name", ""]));
    // A sheet where nothing is drawn yet.
    let view = &sheets(TEMPLATE)[3];
    let mut plain = suggest_across(view, 1, Some(2), &schema());
    assert_eq!(plain.lists.iter().map(|l| (l.row, l.last_row)).collect::<Vec<_>>(), [(1, 2)]);
    plain.cells = [("B1".into(), cell(vec![field("who/name", Format::default())]))].into();
    let (files, _) = run(&Design { sheets: vec![plain], ..Default::default() }, &submissions()[..2]);
    assert_eq!(row(&sheets(&files[0].bytes)[3], 1, 1..=4), ["Name", "राम", "सीता", ""]);
}

#[test]
fn an_excel_table_does_not_grow_to_the_right() {
    let across = Across { col: 2, last_col: 2, ..Default::default() };
    let list = ListDesign { row: 1, last_row: 3, across: Some(across), ..Default::default() };
    let name = cell(vec![field("who/name", Format::default())]);
    let sheet =
        SheetDesign { name: "Table".into(), lists: vec![list], cells: [("B2".into(), name)].into(), added: vec![] };
    let design = Design { sheets: vec![sheet], ..Default::default() };
    let (schema, rows) = (schema(), submissions());
    let source = Source {
        template: TEMPLATE,
        report_name: "Office",
        design: &design,
        schema: &schema,
        submissions: &rows,
        linked: &[],
        today: "2026-12-29".parse().unwrap(),
        nepal: false,
        photos: &|_| None,
    };
    let error = build(&source, |_, _| Ok(true)).unwrap_err().to_string();
    assert!(error.contains("Convert to Range"), "{error}");
}

#[test]
fn a_list_to_the_right_follows_columns_that_come_and_go() {
    // A new column between the titles and the entries. All addresses count it.
    let mut design = to_the_right();
    let sheet = &mut design.sheets[0];
    sheet.lists.retain(|l| l.row == 3);
    let across = sheet.lists[0].across.as_mut().unwrap();
    (across.col, across.last_col) = (3, 4);
    sheet.added = vec![AddedColumn { col: 2, like_next: false }];
    let name = cell(vec![field("who/name", Format::default())]);
    sheet.cells = [("B4".into(), words("full")), ("C4".into(), name)].into();
    let (files, _) = run(&design, &submissions());
    let s = &sheets(&files[0].bytes)[6];
    assert_eq!(row(s, 4, 1..=6), ["Name", "full", "राम", "हरि & छोरा <प्रा.लि.>", "श्याम", ""]);
    assert_eq!((s.text(3, 6), s.cell(5, 6).unwrap().formula), ("Total", true));

    // The table between them leaves out its columns, but none that the others have entries in.
    let mut design = to_the_right();
    let sheet = &mut design.sheets[0];
    sheet.lists[0].skip_unasked = true;
    let phone = cell(vec![field("who/phone", Format::default())]);
    sheet.cells.insert("D12".into(), phone.clone());
    let left = |design: &Design| {
        let files = run_asked(design, &["who/phone"], &without(&["who/phone"], submissions()));
        let view = sheets(&files[0].bytes).swap_remove(6);
        (row(&view, 11, 1..=4).join(" "), row(&view, 5, 1..=5).join(" "))
    };
    assert_eq!(left(&design), ("No Name Budget Share".into(), "Budget 1000 3000 5000 9000".into()));
    // One before their entries goes, and they move along.
    let sheet = &mut design.sheets[0];
    sheet.cells.retain(|at, _| !["A12", "D12"].contains(&at.as_str()));
    sheet.added = vec![AddedColumn { col: 1, like_next: true }];
    let cells = std::mem::take(&mut sheet.cells).into_iter();
    let next = |at: String| at.replacen('C', "D", 1).replacen('B', "C", 1);
    sheet.cells = cells.map(|(at, content)| (next(at), content)).collect();
    sheet.cells.insert("A12".into(), phone);
    for across in sheet.lists.iter_mut().filter_map(|l| l.across.as_mut()) {
        (across.col, across.last_col) = (across.col + 1, across.last_col + 1);
    }
    assert_eq!(left(&design), ("No Name Budget Share".into(), "Budget 1000 3000 5000 9000".into()));
}

/// The design the app proposes for the first sheet of a form with fields.
fn with_fields(template: &[u8]) -> Design {
    let views = sheets(template);
    let mut design = Design { sheets: vec![suggest_sheet(&views[0], &schema())], ..Default::default() };
    design.blanks.marks = blanks::usual_marks(&design, &views).unwrap();
    blanks::find(&mut design, &views);
    design
}

fn fill_fields(template: &[u8], design: &Design) -> (Vec<SheetView>, Outcome) {
    let (files, outcome) = run_file(template, &schema(), design, &submissions(), &|_| None);
    (sheets(&files[0].bytes), outcome)
}

fn write(design: &mut Design, texts: &[(&str, &str)]) {
    design.blanks.written.extend(texts.iter().map(|(name, text)| ((*name).to_owned(), (*text).to_owned())));
}

#[test]
fn a_field_says_the_same_everywhere() {
    let template = office::with_fields();
    let mut design = with_fields(&template);
    // Not the heading "ठेगाना [वडा]", nor the sample of an entry.
    assert_eq!(design.blank_names(), ["स्थान", "मिति", "कार्यक्रम", "कर्मचारी", "दर रु."]);
    write(&mut design, &[("स्थान", " पहिलो गाउँ\n"), ("मिति", "२०८३/०९/१५"), ("कर्मचारी", "=1+1"), ("दर रु.", "1250")]);
    write(&mut design, &[("कार्यक्रम", "सिंचाई <क> & ख"), ("अरू", "कतै छैन")]);
    let (views, outcome) = fill_fields(&template, &design);
    assert_eq!(outcome, Outcome { used: 5, total: 5, ..Default::default() });
    let s = &views[0];
    assert_eq!((s.text(3, 1), s.text(4, 1)), ("स्थान: पहिलो गाउँ", "मिति २०८३/०९/१५ को सूची, पहिलो गाउँ"));
    assert_eq!((s.text(5, 3), s.text(6, 1)), ("ठेगाना [वडा]", "(क) सिंचाई <क> & ख"));
    assert_eq!((s.text(7, 2), s.text(11, 2)), ("राम", "श्याम"), "the list is as before");
    assert_eq!(s.text(14, 1), "तयार गर्ने: =1+1", "it moves with the cells under the list");
    assert_eq!(views[5].text(1, 1), "Decisions of पहिलो गाउँ");
    // A number alone in its cell can be calculated with.
    let bytes = run_file(&template, &schema(), &design, &submissions(), &|_| None).0.swap_remove(0).bytes;
    assert!(part_text(&bytes, "xl/worksheets/sheet4.xml").contains("<v>1250</v>"));
}

#[test]
fn a_field_nobody_wrote_stays_marked() {
    let template = office::with_fields();
    let mut design = with_fields(&template);
    write(&mut design, &[("मिति", "आज"), ("कार्यक्रम", "x"), ("दर रु.", "  ")]);
    design.blanks.without = vec!["कर्मचारी".into()];
    design.file_name = vec![
        Part::Text { text: "सूची ".into() },
        Part::Blank { name: "मिति".into(), was: None },
        Part::Blank { name: "स्थान".into(), was: None },
    ];
    let (views, outcome) = fill_fields(&template, &design);
    assert_eq!((views[0].text(3, 1), views[0].text(4, 1)), ("स्थान: [स्थान]", "मिति आज को सूची, [स्थान]"));
    assert_eq!(views[0].text(14, 1), "तयार गर्ने:", "left empty: the words around it stay");
    assert_eq!(views[3].text(2, 1), "[दर रु.]");
    assert_eq!(outcome.warnings.len(), 1);
    let said = &outcome.warnings[0];
    assert!(said.starts_with("“स्थान” and “दर रु.” are not written yet."), "{said}");
    let (files, _) = run_file(&template, &schema(), &design, &submissions(), &|_| None);
    assert_eq!(files[0].name, "सूची आज", "the file is not named after a field");

    write(&mut design, &[("स्थान", "यहाँ"), ("दर रु.", "-")]);
    assert_eq!(fill_fields(&template, &design).1.warnings, Vec::<String>::new());
}

#[test]
fn fields_have_the_marks_of_the_file() {
    for (open, close) in [("{{", "}}"), ("{", "}"), ("«", "»"), ("<", ">")] {
        let template = office::office(&[("स्थान:", &format!("स्थान: {open}स्थान{close}")), ("मिति:", "मिति: ( )")]);
        let mut design = with_fields(&template);
        assert_eq!(design.blanks.marks, (open.to_owned(), close.to_owned()));
        assert_eq!(design.blank_names(), ["स्थान"]);
        assert_eq!(fill_fields(&template, &design).0[0].text(3, 1), format!("स्थान: {open}स्थान{close}"));
        write(&mut design, &[("स्थान", "यहाँ")]);
        assert_eq!(fill_fields(&template, &design).0[0].text(3, 1), "स्थान: यहाँ");
    }
    // Other marks take the place of what was found with the old ones, but not of what someone set up.
    let template = office::office(&[("स्थान:", "[स्थान] %गाउँ%"), ("मिति:", "[मिति]")]);
    let (mut design, views) = (with_fields(&template), sheets(&template));
    design.sheets[0].cells.insert("A4".into(), cell(vec![Part::Blank { name: "दिन".into(), was: None }]));
    blanks::forget(&mut design, &views);
    design.blanks.marks = ("%".into(), "%".into());
    blanks::find(&mut design, &views);
    assert_eq!(design.blank_names(), ["गाउँ", "दिन"]);
    assert_eq!(sheets(TEMPLATE).len(), 7);
    assert!(blanks::usual_marks(&Design::default(), &sheets(TEMPLATE)).is_none(), "a file without fields");
}

#[test]
fn a_newer_file_brings_its_own_fields() {
    let (old, new) = (
        office::with_fields(),
        office::office(&[
            ("स्थान:", "स्थान: [स्थान], [जिल्ला]"),
            ("मिति:", "मिति [मिति] को सूची, [स्थान]"),
            ("तयार गर्ने", "तयार गर्ने: [कर्मचारी]"),
            ("Visit", "[भ्रमण]"),
        ]),
    );
    let mut design = with_fields(&old);
    // Taken out by hand, and changed by hand.
    design.sheets[0].cells.remove("A12");
    design.sheets[0].cells.insert("A4".into(), cell(vec![Part::Blank { name: "दिन".into(), was: None }]));
    write(&mut design, &[("स्थान", "यहाँ")]);
    let list: Vec<String> = design.sheets[0].cells.keys().filter(|a| a.ends_with('7')).cloned().collect();
    blanks::follow(&mut design, &sheets(&old), &sheets(&new));
    let sheet = |name: &str| design.sheets.iter().find(|s| s.name == name);
    let checklist = sheet("चेकलिस्ट").unwrap();
    assert!(!checklist.cells.contains_key("A12"), "taken out before, and the same in the new file");
    assert!(!checklist.cells.contains_key("A6"), "no longer in the file");
    assert_eq!(checklist.cells["A4"].parts, [Part::Blank { name: "दिन".into(), was: None }]);
    assert!(list.iter().all(|a| checklist.cells.contains_key(a)), "answers stay");
    assert!(sheet("Two").is_none(), "nothing is left on it");
    assert_eq!(design.blank_names(), ["स्थान", "जिल्ला", "दिन", "भ्रमण"]);
    assert_eq!(design.blanks.said("स्थान"), Some("यहाँ"));
}

#[test]
fn a_heading_has_a_field_when_asked() {
    let template = office::with_fields();
    let mut design = with_fields(&template);
    blanks::find_in(&mut design, &sheets(&template), "चेकलिस्ट", "C5");
    blanks::find_in(&mut design, &sheets(&template), "चेकलिस्ट", "B5");
    write(&mut design, &[("वडा", "५")]);
    let (views, _) = fill_fields(&template, &design);
    assert_eq!((views[0].text(5, 2), views[0].text(5, 3)), ("आवेदकको नाम", "ठेगाना ५"));
}

#[test]
fn a_page_with_only_fields_takes_what_the_lists_take() {
    let template = office::with_fields();
    let mut design = with_fields(&template);
    design.sheets[0].lists[0].filters = only("who/program", FilterOp::Is, "water");
    let (_, outcome) = fill_fields(&template, &design);
    assert_eq!((outcome.used, outcome.total), (3, 5), "the other sheets only have fields");
}
