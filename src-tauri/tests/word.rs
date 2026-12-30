//! Word files made from a made-up template: what is asked, what is filled, and what stays.

mod docx;

use std::collections::BTreeMap;

use chrono::NaiveDate;
use docx::{docx, p, row, sum, table, text_of};
use kobo_bifrost_reports_lib::docx::Template;
use kobo_bifrost_reports_lib::kobo::form::FormSchema;
use kobo_bifrost_reports_lib::photo::Photo;
use kobo_bifrost_reports_lib::report::build::{Built, Outcome, Source, build};
use kobo_bifrost_reports_lib::report::model::*;
use kobo_bifrost_reports_lib::report::suggest_word::{one_person, suggest_word};
use kobo_bifrost_reports_lib::report::values::records;
use kobo_bifrost_reports_lib::report::word::{Ask, AskFile, asks};
use kobo_bifrost_reports_lib::xlsx::Package;
use serde_json::{Value, json};

fn schema() -> FormSchema {
    let choice = |list: &str, name: &str, label: &str| json!({"list_name": list, "name": name, "label": [label]});
    FormSchema::from_content(&json!({
        "translations": [null],
        "survey": [
            {"type": "text", "name": "applicant_name", "label": ["आवेदकको नाम"]},
            {"type": "text", "name": "org_name", "label": ["फर्मको नाम"]},
            {"type": "text", "name": "palika", "label": ["पालिका"]},
            {"type": "integer", "name": "ward", "label": ["वडा नं."]},
            {"type": "select_one", "select_from_list_name": "programme", "name": "program_name", "label": ["कार्यक्रम"]},
            {"type": "select_multiple", "select_from_list_name": "item", "name": "items", "label": ["माग गरेका सामग्री"]},
            {"type": "date", "name": "visit_date", "label": ["निरीक्षण मिति"]},
            {"type": "decimal", "name": "cost", "label": ["कुल लागत"]},
            {"type": "image", "name": "photo", "label": ["फोटो"]},
        ],
        "choices": [
            choice("programme", "seed", "बीउ"), choice("programme", "tools", "औजार"),
            choice("item", "pump", "पम्प"), choice("item", "pipe", "पाइप"),
        ],
    }))
}

fn submissions() -> Vec<Value> {
    let one = |id: i64, program: &str, firm: Option<&str>, items: &str, day: u32| {
        let mut r = json!({"_id": id, "_submission_time": format!("2026-12-{:02}T00:00:00", id),
            "applicant_name": format!("व्यक्ति {id}"), "palika": if id == 2 { "खजुरा" } else { "नरैनापुर" }, "ward": id.to_string(),
            "program_name": program, "items": items, "visit_date": format!("2026-12-{day:02}"), "cost": "149589",
            "photo": format!("{id}.jpg"), "_attachments": [{"uid": format!("att{id}"), "question_xpath": "photo",
            "media_file_basename": format!("{id}.jpg"), "mimetype": "image/jpeg", "download_url": "https://x/1"}]});
        if let Some(firm) = firm {
            r["org_name"] = json!(firm);
        }
        r
    };
    vec![
        one(1, "tools", Some("हरियाली फर्म"), "pump pipe", 8),
        one(2, "tools", None, "pump", 6),
        one(3, "seed", Some("प्रगति समूह"), "pipe", 10),
    ]
}

/// Two sections, a list of things over all of them, staff, and a photo with its words.
fn report() -> Vec<u8> {
    let section = |n: &str| {
        let rows: String = ["१", "२", "३"].iter().map(|i| row(&[i, "[नाम]", "[पालिका–वडा]"])).collect();
        let head = row(&["क्र.सं.", "कृषक/फर्मको नाम", "ठेगाना"]);
        [
            p(&format!("५.{n} [कार्यक्रम {n} को नाम]")),
            p(&format!("तालिका ३.{n}: मागकर्ता")),
            table(&format!("{head}{rows}")),
            p("[यस कार्यक्रममा देखिएका मुख्य समस्या लेख्नुहोस्]"),
        ]
        .concat()
    };
    let items: String = ["१", "२"].iter().map(|i| row(&[i, "[सामग्री]", "[संख्या]", "[क्र.सं.]"])).collect();
    let staff: String = ["१", "२", "३"].iter().map(|i| row(&[i, "श्री [कर्मचारीको नाम]", "[पद]"])).collect();
    let body = [
        p("[प्रतिवेदनको शीर्षक]"),
        p("मिति [सुरु मिति] देखि [अन्तिम मिति] सम्म [अनुगमन क्षेत्र] मा भ्रमण गरियो।"),
        p("(क) पहिलो बुँदा"),
        p("(ख) [थप उद्देश्य भए लेख्नुहोस्, नभए हटाउनुहोस्]"),
        p("(ग) अन्तिम बुँदा"),
        section("१"),
        section("२"),
        section("३"),
        p("५.४ सारांश"),
        table(&format!("{}{items}", row(&["क्र.सं.", "सामग्री", "मागकर्ता संख्या", "तालिका: क्र.सं."]))),
        table(&format!("{}{staff}", row(&["क्र.सं.", "नाम", "पद"]))),
        docx::picture() + &p("तस्बिर १: [तस्बिरको विवरण]"),
        docx::picture() + &p("तस्बिर २: [तस्बिरको विवरण]"),
    ];
    docx(&body.concat())
}

fn photo(_: &Photo) -> Option<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(400, 300, image::Rgb([9, 90, 9])).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    Some(out.into_inner())
}

struct Made {
    files: Vec<Built>,
    outcome: Outcome,
    asks: Vec<Ask>,
    /// What each file's own answers start with, and its name.
    letters: Vec<AskFile>,
}

impl Made {
    fn text(&self, n: usize) -> String {
        text_of(&self.files[n].bytes)
    }
}

fn make(template: &[u8], design: &Design) -> Made {
    make_for(template, design, schema(), submissions(), true)
}

fn make_for(template: &[u8], design: &Design, schema: FormSchema, submissions: Vec<Value>, nepal: bool) -> Made {
    let source = Source {
        template,
        report_name: "नमुना",
        design,
        schema: &schema,
        submissions: &submissions,
        linked: &[],
        today: NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
        nepal,
        photos: &photo,
    };
    let mut files = Vec::new();
    let outcome = build(&source, |f, _| {
        files.push(f);
        Ok(true)
    })
    .unwrap();
    let (asks, letters) = asks(&source, design.word.as_ref().unwrap()).unwrap();
    Made { files, outcome, asks, letters }
}

fn suggested(template: &[u8]) -> Design {
    let schema = schema();
    let word = suggest_word(&Template::open(template).unwrap(), &schema, &records(&schema, &submissions()), true);
    Design { word: Some(word), ..Default::default() }
}

fn word(design: &mut Design) -> &mut WordDesign {
    design.word.as_mut().unwrap()
}

#[test]
fn a_report_fills_itself() {
    let template = report();
    let made = make(&template, &suggested(&template));
    let text = made.text(0);
    assert_eq!((made.files.len(), made.files[0].extension, made.outcome.used), (1, "docx", 3));
    assert!(text.contains("मिति २०८३/०८/२० देखि २०८३/०८/२४ सम्म खजुरा तथा नरैनापुर मा"), "{text}");
    // The programme with most applicants comes first, and there are two instead of three.
    assert!(text.contains("५.१ औजार\nतालिका ३.१: मागकर्ता"), "{text}");
    assert!(text.contains("५.२ बीउ") && text.contains("५.३ सारांश") && !text.contains("५.४"), "{text}");
    // By visit; the person where there is no firm.
    assert!(text.contains("१|व्यक्ति २|खजुरा–२\n२|हरियाली फर्म|नरैनापुर–१\n"), "{text}");
    assert!(text.contains("१|पम्प|२|३.१: १, २\n२|पाइप|२|३.१: २; ३.२: १\n"), "{text}");
    // Nobody wrote these yet, so they stay as in the template.
    assert!(text.contains("[प्रतिवेदनको शीर्षक]") && text.contains("३|श्री [कर्मचारीको नाम]|[पद]"), "{text}");
    assert_eq!(made.outcome.warnings.len(), 1);
    assert!(made.outcome.warnings[0].contains("still open"));
    assert!(text.contains("तस्बिर २: ") && !text.contains("तस्बिर ३"), "{text}");
}

#[test]
fn people_write_the_rest() {
    let template = report();
    let mut design = suggested(&template);
    let find = |asks: &[Ask], name: &str| asks.iter().filter(|a| a.name.contains(name)).cloned().collect::<Vec<_>>();

    let first = make(&template, &design).asks;
    let title = &find(&first, "शीर्षक")[0];
    let problems = find(&first, "समस्या");
    assert_eq!(problems.iter().map(|a| a.about.as_str()).collect::<Vec<_>>(), ["औजार", "बीउ"]);
    assert!(problems[0].long && problems[0].line && !problems[0].outside);
    let staff = first.iter().find(|a| !a.rows.is_empty()).unwrap();
    assert_eq!(staff.rows.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["नाम", "पद"]);
    let photos = first.iter().find(|a| !a.photos.is_empty()).unwrap();
    assert_eq!(
        photos.photos.iter().map(|p| (p.tag.as_str(), p.chosen)).collect::<Vec<_>>(),
        [("2", true), ("1", true), ("3", false)]
    );
    assert_eq!(find(&first, "तस्बिरको विवरण").len(), 2, "only for the chosen photos");
    assert_eq!(
        photos.photos.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(),
        ["व्यक्ति 2", "हरियाली फर्म", "प्रगति समूह"]
    );

    let w = word(&mut design);
    w.written = BTreeMap::from([
        (title.path.clone(), "पुस प्रतिवेदन".into()),
        (problems[1].path.clone(), "पहिलो\nदोस्रो".into()),
        (format!("{}1|{}", staff.path, staff.rows[0].name), "राम".into()),
        (format!("{}1|{}", staff.path, staff.rows[1].name), "अधिकृत".into()),
        (format!("{}2|{}", staff.path, staff.rows[0].name), "सीता".into()),
    ]);
    w.without = vec![find(&first, "थप उद्देश्य")[0].path.clone()];
    w.chosen = BTreeMap::from([(photos.path.clone(), vec!["3".into()])]);
    let made = make(&template, &design);
    let text = made.text(0);
    assert!(text.starts_with("पुस प्रतिवेदन\n"), "{text}");
    assert!(text.contains("(क) पहिलो बुँदा\n(ख) अन्तिम बुँदा"), "the letters move up: {text}");
    assert!(text.contains("पहिलो\nदोस्रो\n५.३"), "two lines are two paragraphs: {text}");
    assert!(text.contains("१|श्री राम|अधिकृत\n२|श्री सीता|[पद]\n") && !text.contains("३|श्री"), "{text}");
    assert!(text.contains("तस्बिर १: ") && !text.contains("तस्बिर २"), "{text}");
    assert_eq!(find(&made.asks, "शीर्षक").len(), 1, "it can still be changed");
}

#[test]
fn one_letter_for_everyone_with_its_sums() {
    let body = [
        p("[आवेदकको नाम]"),
        p("[पत्र संख्या]"),
        p("कुल रु. [कुल लागत], अनुदान रु. [अनुदान] ([अनुदान अक्षरमा]), कट्टी [कट्टी], बाँकी [बाँकी]।"),
    ];
    let template = docx(&body.concat());
    let mut design = suggested(&template);
    design.split = Split::PerSubmission;
    let sum = |formula: &str, write_as| {
        let format = Format { write_as, digits: Digits::Nepali, ..Default::default() };
        CellContent::of(vec![Part::Sum { formula: formula.into(), format }])
    };
    let w = word(&mut design);
    w.blanks.insert("अनुदान".into(), sum("[कुल लागत] * 50%", WriteAs::Money));
    w.blanks.insert("अनुदान अक्षरमा".into(), sum("[अनुदान]", WriteAs::Words));
    w.blanks.insert("कट्टी".into(), sum("[अनुदान] * 2.5%", WriteAs::Money));
    w.blanks.insert("बाँकी".into(), sum("[अनुदान] - [कट्टी]", WriteAs::Money));
    w.per_file = vec!["पत्र संख्या".into()];
    let asked = make(&template, &design).asks;
    assert_eq!(asked.iter().map(|a| a.file.as_str()).collect::<Vec<_>>(), ["व्यक्ति 1", "व्यक्ति 2", "व्यक्ति 3"]);
    word(&mut design).written.insert(asked[1].path.clone(), "७".into());

    let made = make(&template, &design);
    assert_eq!(made.files.len(), 3);
    let text = made.text(1);
    assert!(text.starts_with("व्यक्ति 2\n७\n") || text.starts_with("व्यक्ति २\n७\n"), "{text}");
    assert!(
        text.contains("कुल रु. १,४९,५८९.००, अनुदान रु. ७४,७९४.५० (चौहत्तर हजार सात सय चौरान्नब्बे रुपैया पचास पैसा)"),
        "{text}"
    );
    assert!(text.contains("कट्टी १,८६९.८६, बाँकी ७२,९२४.६४।"), "{text}");
    assert!(made.text(0).contains("[पत्र संख्या]"));

    // A sum that needs itself ends too.
    word(&mut design).blanks.insert("अनुदान".into(), sum("[बाँकी] + 1", WriteAs::Money));
    assert!(make(&template, &design).text(0).contains("अनुदान रु. [अनुदान] ([अनुदान अक्षरमा]), कट्टी [कट्टी]"));
}

/// A clinic anywhere: nothing of Nepal, whatever the language of the letter.
#[test]
fn an_office_in_another_country() {
    let schema = FormSchema::from_content(&json!({"translations": [null], "survey": [
        {"type": "text", "name": "patient_name", "label": ["Name of the patient"]},
        {"type": "text", "name": "village", "label": ["Village"]},
        {"type": "date", "name": "visit_date", "label": ["Date of the visit"]},
        {"type": "decimal", "name": "cost", "label": ["Total cost"]},
    ]}));
    let submissions = vec![json!({"_id": 1, "_submission_time": "2026-12-08T00:00:00", "patient_name": "Amina",
        "village": "Kisumu", "visit_date": "2026-12-06", "cost": "1149589.5"})];
    let written = |body: &str, nepal: bool| {
        let template = docx(body);
        let word = suggest_word(&Template::open(&template).unwrap(), &schema, &records(&schema, &submissions), nepal);
        let mut design = Design { word: Some(word), ..Default::default() };
        let asked = make_for(&template, &design, schema.clone(), submissions.clone(), nepal).asks;
        if let Some(fee) = asked.iter().find(|a| a.name == "Extra amount") {
            design.word.as_mut().unwrap().written.insert(fee.path.clone(), "2500000".into());
        }
        make_for(&template, &design, schema.clone(), submissions.clone(), nepal).text(0)
    };
    let letter = p("To [Name of the patient] of [Village], seen on [Visit date], report of [Month], [Fiscal year]")
        + &p("The total is [Total cost] ([Total cost in words]) and [Extra amount].");
    let text = written(&letter, false);
    assert!(
        text.starts_with("To Amina of Kisumu, seen on 06/12/2026, report of December 2026, [Fiscal year]\n"),
        "{text}"
    );
    let words = "one million one hundred forty-nine thousand five hundred eighty-nine and 50/100";
    assert!(text.contains(&format!("The total is 1,149,589.50 ({words}) and 2,500,000.00.")), "{text}");
    // The same letter from an office in Nepal.
    assert!(written(&letter, true).contains("11,49,589.50"));
    // Hindi has the script of Nepali, but another calendar.
    let hindi = written(&p("श्री [Name of the patient], दिनांक [Visit date] को [Total cost] का भुगतान"), false);
    assert_eq!(hindi, "श्री Amina, दिनांक 06/12/2026 को 1,149,589.50 का भुगतान\n");
}

#[test]
fn chapters_are_about_what_their_heading_names() {
    let schema = FormSchema::from_content(&json!({"translations": [null], "survey": [
        {"type": "text", "name": "client", "label": ["Name of the client"]},
        {"type": "text", "name": "village", "label": ["Village"]},
        {"type": "select_one", "select_from_list_name": "p", "name": "q7", "label": ["Project"]},
    ], "choices": [
        {"list_name": "p", "name": "w", "label": ["Water"]}, {"list_name": "p", "name": "g", "label": ["Gardens"]},
    ]}));
    let one = |id: i64, client: &str, project: &str| json!({"_id": id, "client": client, "village": "Reedham", "q7": project});
    let submissions = vec![one(1, "Rosa", "w"), one(2, "Omar", "g"), one(3, "Mei", "w")];
    let chapter = |n: &str| {
        let rows: String = ["1", "2", "3"].iter().map(|i| row(&[i, "[Name of the client]", "[Village]"])).collect();
        p(&format!("{n}. [Name of project {n}]"))
            + &table(&(row(&["No.", "Client", "Village"]) + &rows))
            + &p("[Write the main problems seen in this project]")
    };
    let template = docx(&["1", "2", "3"].map(chapter).concat());
    let word = suggest_word(&Template::open(&template).unwrap(), &schema, &records(&schema, &submissions), false);
    let made = make_for(&template, &Design { word: Some(word), ..Default::default() }, schema, submissions, false);
    let text = made.text(0);
    assert!(text.starts_with("1. Water\n") && text.contains("\n2. Gardens\n") && !text.contains("3. "), "{text}");
    assert!(text.find("Mei") < text.find("Gardens") && text.find("Gardens") < text.find("Omar"), "{text}");
}

#[test]
fn what_the_form_asks_in_the_same_words_is_not_asked_again() {
    let schema = FormSchema::from_content(&json!({"translations": [null], "survey": [
        {"type": "text", "name": "head", "label": ["कार्यालय प्रमुखको नाम"]},
        {"type": "text", "name": "learnt", "label": ["भ्रमणबाट प्राप्त मुख्य सिकाइ"]},
        {"type": "begin_repeat", "name": "staff", "label": ["टोली"]},
        {"type": "text", "name": "staff_name", "label": ["कर्मचारीको नाम"]},
        {"type": "text", "name": "post", "label": ["पद"]},
        {"type": "end_repeat"},
    ]}));
    let submissions = vec![json!({"_id": 1, "head": "राम", "learnt": "पानी चाहिन्छ", "staff": [
        {"staff/staff_name": "सीता", "staff/post": "अधिकृत"}, {"staff/staff_name": "हरि", "staff/post": "प्राविधिक"},
    ]})];
    let staff: String = ["१", "२", "३"].iter().map(|i| row(&[i, "श्री [कर्मचारीको नाम]", "[पद]"])).collect();
    let body = p("[कार्यालय प्रमुखको नाम] [टोली प्रमुखको नाम]")
        + &p("[भ्रमणबाट प्राप्त मुख्य सिकाइ लेख्नुहोस्]")
        + &p("[अनुगमनको समग्र निष्कर्ष लेख्नुहोस्]")
        + &table(&(row(&["क्र.सं.", "नाम", "पद"]) + &staff));
    let template = docx(&body);
    let word = suggest_word(&Template::open(&template).unwrap(), &schema, &records(&schema, &submissions), true);
    let made = make_for(&template, &Design { word: Some(word), ..Default::default() }, schema, submissions, true);
    let text = made.text(0);
    assert!(text.starts_with("राम [टोली प्रमुखको नाम]\nपानी चाहिन्छ\n[अनुगमनको समग्र निष्कर्ष लेख्नुहोस्]\n"), "{text}");
    assert!(text.contains("श्री सीता|अधिकृत\n") && text.contains("श्री हरि|प्राविधिक\n"), "{text}");
}

#[test]
fn more_lines_stay_under_the_first() {
    let hanging = "<w:p><w:pPr><w:ind w:left=\"600\" w:hanging=\"500\"/></w:pPr>";
    let template = docx(&(p("(क) पहिलो") + &p("(ख) [थप काम लेख्नुहोस्]").replacen("<w:p>", hanging, 1)));
    let mut design = suggested(&template);
    let ask = make(&template, &design).asks.remove(0);
    word(&mut design).written.insert(ask.path, "एक\nदुई\nतीन".into());

    let made = make(&template, &design);
    assert_eq!(made.text(0), "(क) पहिलो\n(ख) एक\nदुई\nतीन\n");
    let xml = Package::open(&made.files[0].bytes).unwrap().get("word/document.xml").unwrap().to_vec();
    let xml = String::from_utf8(xml).unwrap();
    assert_eq!((xml.matches("w:left=\"600\"").count(), xml.matches("w:hanging").count()), (3, 1), "{xml}");
}

#[test]
fn a_letter_is_set_up_by_its_template() {
    let grant = sum("अनुदान रकम", "[जम्मा रकम]*[अनुदान प्रतिशत]/100");
    let sign = table(&row(&["[सम्झौता मिति]", "[सम्झौता मिति]"]));
    let body = [
        p("श्री [आवेदकको नाम], मिति [सम्झौता मिति]"),
        p("खर्च [जम्मा रकम] ([जम्मा रकम अक्षरमा]) को [अनुदान प्रतिशत]% ले X")
            .replace("X</w:t></w:r>", &format!("</w:t></w:r>{grant}")),
        sign,
    ];
    let template = docx(&body.concat());
    let mut design = suggested(&template);
    let person = one_person(&Template::open(&template).unwrap(), word(&mut design)).unwrap();
    assert!(matches!(&person, Part::Field { key, .. } if key.ends_with("name")), "the letter is to one person");
    assert!(one_person(&Template::open(&report()).unwrap(), &suggested(&report()).word.unwrap()).is_none());
    assert_eq!(word(&mut design).per_file, ["सम्झौता मिति", "जम्मा रकम"], "the percentage is the same for all");
    assert!(!word(&mut design).blanks.contains_key("सम्झौता मिति"), "a visit is another day");

    design.split = Split::PerSubmission;
    let made = make(&template, &design);
    let names = |asks: &[Ask]| asks.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
    let own = ["सम्झौता मिति", "जम्मा रकम"];
    assert_eq!(names(&made.asks), [&own[..], &["अनुदान प्रतिशत"], &own, &own].concat());
    assert!(made.text(0).contains("[अनुदान रकम]"), "an amount nobody can work out yet stays open");

    design.file_name = vec![Part::Text { text: "पत्र ".into() }, person];
    let letters = make(&template, &design).letters;
    assert_eq!(letters.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["व्यक्ति १", "व्यक्ति २", "व्यक्ति ३"]);

    // The second one gets no letter.
    let second = made.letters[1].path.clone();
    assert_eq!((made.letters.len(), made.asks[4].path.as_str()), (3, format!("{second}जम्मा रकम").as_str()));
    let w = word(&mut design);
    w.without.push(second.clone());
    w.written.insert("अनुदान प्रतिशत".into(), "50".into());
    w.written.insert(made.asks[0].path.clone(), "2083/09/14".into());
    w.written.insert(made.asks[1].path.clone(), "132957".into());
    let made = make(&template, &design);
    assert_eq!((made.files.len(), made.outcome.used, made.letters.len()), (2, 2, 3), "it can be put back");
    let text = made.text(0);
    assert!(text.contains("मिति २०८३/०९/१४") && text.contains("खर्च १,३२,९५७.०० "), "as a Nepali file has it: {text}");
    assert!(text.contains("(एक लाख बत्तीस हजार नौ सय सन्ताउन्न रुपैया) को ५०% ले ६६,४७८.५०"), "{text}");
}

#[test]
fn every_table_has_conditions_of_its_own() {
    let schema = FormSchema::from_content(&json!({"translations": [null], "survey": [
        {"type": "text", "name": "client", "label": ["Name of the client"]},
        {"type": "text", "name": "village", "label": ["Village"]},
        {"type": "integer", "name": "score", "label": ["Score"]},
    ]}));
    let one =
        |id: i64, client: &str, score: u32| json!({"_id": id, "client": client, "village": "Reedham", "score": score});
    let all = vec![one(1, "Rosa", 80), one(2, "Omar", 30), one(3, "Mei", 60)];
    let list = |title: &str| {
        let rows: String = ["1", "2"].iter().map(|i| row(&[i, "[Name of the client]", "[Village]"])).collect();
        p(title) + &table(&(row(&["No.", "Client", "Village"]) + &rows))
    };
    let template = docx(&[list("Suitable"), list("Not suitable"), p("Made by")].concat());
    let mut word = suggest_word(&Template::open(&template).unwrap(), &schema, &records(&schema, &all), false);
    let ids: Vec<String> = word.parts.keys().cloned().collect();
    assert_eq!(ids, ["Name of the client", "Name of the client#2"]);
    let score = |op, value: &str| vec![Filter { key: "score".into(), op, value: value.into() }];
    word.parts.get_mut(&ids[0]).unwrap().filters = score(FilterOp::AtLeast, "50");
    word.parts.get_mut(&ids[1]).unwrap().filters = score(FilterOp::AtMost, "49");
    let mut design = Design { word: Some(word), ..Default::default() };
    let made = make_for(&template, &design, schema.clone(), all.clone(), false);
    let expected = "Suitable\nNo.|Client|Village\n1|Rosa|Reedham\n2|Mei|Reedham\n\
                    Not suitable\nNo.|Client|Village\n1|Omar|Reedham\nMade by\n";
    assert_eq!((made.text(0).as_str(), made.outcome.used), (expected, 3));

    // Nobody is left for the second table: its headings stay.
    design.word.as_mut().unwrap().filters = score(FilterOp::AtLeast, "50");
    let made = make_for(&template, &design, schema, all, false);
    assert!(made.text(0).ends_with("Not suitable\nNo.|Client|Village\nMade by\n"), "{}", made.text(0));
}
