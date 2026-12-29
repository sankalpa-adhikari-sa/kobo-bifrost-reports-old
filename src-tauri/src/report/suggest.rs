//! First guesses for a new report: where the list is on a sheet, and which answer belongs in
//! which column. People correct them; a good guess leaves little to correct.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;

use super::model::{Auto, CellContent, Digits, Format, ListDesign, Part, SheetDesign};
use crate::kobo::form::{Field, FieldKind, FormSchema};
use crate::xlsx::refs::cell_name;
use crate::xlsx::view::{CellView, RowView, SheetView};

/// Where the list of a sheet seems to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Layout {
    /// The column headings: first and last row.
    pub header: (u32, u32),
    pub row: u32,
    pub last_row: u32,
    /// A heading above the first entry that may repeat for every group.
    pub head_row: Option<u32>,
}

const TOTALS: &[&str] = &["जम्मा", "कुल", "total", "sum", "grand total"];

fn filled(row: &RowView) -> impl Iterator<Item = &CellView> {
    row.cells.iter().filter(|c| !c.text.trim().is_empty())
}

fn is_number(text: &str) -> bool {
    let t = crate::bs_date::to_ascii_digits(text.trim());
    !t.is_empty() && t.parse::<f64>().is_ok()
}

pub fn find_layout(sheet: &SheetView) -> Option<Layout> {
    let rows: Vec<&RowView> = sheet.rows.iter().take(80).collect();
    let words =
        |r: &RowView| filled(r).filter(|c| !is_number(&c.text) && c.span.is_none_or(|(cols, _)| cols <= 3)).count();
    let most = rows.iter().map(|r| words(r)).max().filter(|n| *n >= 2)?;
    // The first row that is about as full of words as any: headings come before entries.
    let header = rows.iter().find(|r| words(r) * 10 >= most * 6)?;
    // Headings in two levels: `A5:A6` merged next to a wide one over smaller ones.
    let depth = filled(header).filter_map(|c| c.span).map(|(_, rows)| rows).max().unwrap_or(1).min(4);
    let bottom = header.row + depth - 1;
    let find = |r: u32| rows.iter().find(|x| x.row == r).copied();

    let mut row = bottom + 1;
    // Some forms number their columns: 1, 2, 3…
    if find(row).is_some_and(|r| {
        let n: Vec<String> = filled(r).map(|c| crate::bs_date::to_ascii_digits(c.text.trim())).collect();
        n.len() >= 3 && n.iter().enumerate().all(|(i, t)| *t == (i + 1).to_string())
    }) {
        row += 1;
    }
    let mut head_row = None;
    if let Some(r) = find(row) {
        let cells: Vec<&CellView> = filled(r).collect();
        let wide = |c: &CellView| c.span.is_some_and(|(cols, _)| cols as usize * 2 >= sheet.columns.len());
        if cells.len() == 1 && wide(cells[0]) {
            head_row = Some(row);
            row += 1;
        }
    }

    let mut last = row;
    let pattern_merges: HashSet<u32> =
        find(row).iter().flat_map(|r| &r.cells).filter(|c| c.span.is_some()).map(|c| c.col).collect();
    for r in sheet.rows.iter().filter(|r| r.row > row) {
        let ends = r.row != last + 1
            || r.cells.is_empty()
            || is_total(r)
            || r.cells.iter().any(|c| c.span.is_some_and(|(cols, _)| cols > 1) && !pattern_merges.contains(&c.col));
        if ends {
            break;
        }
        last = r.row;
    }
    Some(Layout { header: (header.row, bottom), row, last_row: last, head_row })
}

fn is_total(row: &RowView) -> bool {
    filled(row).any(|c| {
        let t = c.text.trim().trim_end_matches([':', '।', '-', ' ']).to_lowercase();
        TOTALS.contains(&t.as_str())
    })
}

/// The heading of a column, with the wide heading above it when there are two levels.
pub fn heading(sheet: &SheetView, layout: &Layout, col: u32) -> String {
    let mut texts: Vec<&str> = Vec::new();
    for r in layout.header.0..=layout.header.1 {
        let Some(row) = sheet.rows.iter().find(|x| x.row == r) else { continue };
        let cell = row.cells.iter().find(|c| c.col <= col && col < c.col + c.span.map_or(1, |s| s.0));
        if let Some(text) = cell.map(|c| c.text.trim()).filter(|t| !t.is_empty()) {
            texts.push(text);
        }
    }
    texts.dedup();
    texts.join(" ")
}

/// A sheet with its list found and its columns matched, ready to be checked.
pub fn suggest_sheet(sheet: &SheetView, schema: &FormSchema) -> SheetDesign {
    let mut design = SheetDesign { name: sheet.name.clone(), ..Default::default() };
    let Some(layout) = find_layout(sheet).filter(|_| !sheet.hidden) else { return design };
    design.list =
        Some(ListDesign { row: layout.row, last_row: layout.last_row, grow_rows: true, ..Default::default() });
    design.cells = suggest_cells(sheet, &layout, schema);
    design
}

pub fn suggest_cells(sheet: &SheetView, layout: &Layout, schema: &FormSchema) -> BTreeMap<String, CellContent> {
    let mut out = BTreeMap::new();
    let mut scored: Vec<(f64, u32, &Field)> = Vec::new();
    for col in 1..=sheet.columns.len() as u32 {
        // Formulas in the row keep working by themselves.
        if sheet.cell(layout.row, col).is_some_and(|c| c.formula) {
            continue;
        }
        let title = heading(sheet, layout, col);
        if title.is_empty() {
            continue;
        }
        if is_serial(&title) {
            let part =
                Part::Auto { what: Auto::RowNumber, format: format_for(None, sheet, layout.row, layout.last_row, col) };
            out.insert(cell_name(layout.row, col), CellContent { parts: vec![part] });
            continue;
        }
        for field in schema.fields.iter().filter(|f| f.repeat.is_none() && !f.name.starts_with('_')) {
            let score = similarity(&title, field);
            if score >= 0.55 {
                scored.push((score, col, field));
            }
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut cols, mut keys) = (HashSet::new(), HashSet::new());
    for (_, col, field) in scored {
        if cols.contains(&col) || keys.contains(&field.key) {
            continue;
        }
        cols.insert(col);
        keys.insert(field.key.clone());
        let format = format_for(Some(field), sheet, layout.row, layout.last_row, col);
        let part = Part::Field { key: field.key.clone(), format };
        out.insert(cell_name(layout.row, col), CellContent { parts: vec![part] });
    }
    out
}

const YES: &[&str] =
    &["yes", "y", "1", "true", "ok", "cha", "ho", "छ", "हो", "available", "present", "oui", "si", "sí", "sim"];
const NO: &[&str] = &[
    "no",
    "n",
    "0",
    "false",
    "na",
    "n_a",
    "not_applicable",
    "chaina",
    "hoina",
    "छैन",
    "होइन",
    "absent",
    "non",
    "nao",
    "não",
];

/// Whether a question is answered with yes or no (or "not applicable").
fn is_yes_no(field: &Field) -> bool {
    let known = |list: &[&str], code: &str| list.contains(&code.to_lowercase().as_str());
    field.kind == FieldKind::SelectOne
        && field.choices.iter().any(|c| known(YES, &c.name))
        && field.choices.iter().all(|c| known(YES, &c.name) || known(NO, &c.name))
}

/// How to write a question in a column, judging by the old entries in it.
pub fn format_for(field: Option<&Field>, sheet: &SheetView, row: u32, last: u32, col: u32) -> Format {
    // Where the old entries have words, such as "attached", the column is not for the photo itself.
    let mut format = Format::default();
    let old: Vec<&CellView> = sheet
        .rows
        .iter()
        .filter(|r| (row..=last.max(row)).contains(&r.row))
        .filter_map(|r| r.cells.iter().find(|c| c.col == col))
        .collect();
    let samples: Vec<&str> = old.iter().map(|c| c.text.trim()).filter(|t| !t.is_empty()).collect();
    if let Some(field) = field.filter(|f| is_yes_no(f))
        && samples.iter().any(|t| ["✓", "✗", "✔", "✘", "√", "×"].contains(t))
    {
        for c in &field.choices {
            let yes = YES.contains(&c.name.to_lowercase().as_str());
            format.replace.insert(c.name.clone(), (if yes { "✓" } else { "✗" }).to_owned());
        }
    }
    format.photo = samples.is_empty() && field.is_some_and(|f| f.kind == FieldKind::Photo);
    let nepali = samples.iter().filter(|t| t.chars().any(|c| ('०'..='९').contains(&c))).count();
    if nepali * 2 > samples.len() {
        format.digits = Digits::Nepali;
    }
    format
}

pub fn is_serial(title: &str) -> bool {
    let t: String = title.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == '#' || is_sign(*c)).collect();
    [
        "क्रसं",
        "क्रस",
        "सिनं",
        "सिन",
        "sn",
        "sno",
        "sl",
        "slno",
        "srno",
        "serialno",
        "serialnumber",
        "no",
        "#",
        "क्रमसंख्या",
        "क्रमसङ्ख्या",
    ]
    .contains(&t.as_str())
}

fn is_sign(c: char) -> bool {
    ('\u{900}'..='\u{97f}').contains(&c)
}

/// Letters only, without the spelling differences people write Nepali with: ब/व, short and long
/// vowels, the three s-sounds, nasal marks.
pub(super) fn simplified(text: &str) -> Vec<char> {
    text.nfc()
        .flat_map(char::to_lowercase)
        .filter(|c| (c.is_alphanumeric() || is_sign(*c)) && !c.is_ascii_digit() && !('०'..='९').contains(c))
        .filter_map(|c| match c {
            'व' => Some('ब'),
            'ी' => Some('ि'),
            'ू' => Some('ु'),
            'ई' => Some('इ'),
            'ऊ' => Some('उ'),
            'श' | 'ष' => Some('स'),
            'ङ' | 'ञ' | 'ण' => Some('न'),
            'ं' | 'ँ' | '\u{93c}' | '।' | '॥' | '\u{94d}' => None,
            c => Some(c),
        })
        .collect()
}

/// Words that mean the same column, in headings and in the names forms give their questions.
const SAME: &[(&[&str], &[&str])] = &[
    (&["कार्यक्रमको नाम", "programme", "program"], &["program_name", "programme"]),
    (
        &["आवेदक", "आवेदको नाम", "प्रस्तावक", "applicant", "farmer name", "कृषकको नाम"],
        &["applicant_name", "farmer_name", "name"],
    ),
    (
        &["मोबाइल", "मोबाईल", "सम्पर्क", "फोन", "phone", "mobile", "contact"],
        &["phone", "mobile", "phone_number", "contact"],
    ),
    (&["ठेगाना", "address"], &["address"]),
    (&["गाउँ", "टोल", "village", "tole"], &["tole", "village"]),
    (&["वडा", "ward"], &["ward", "ward_no"]),
    (
        &["फर्म", "सहकारी", "समूह", "समुह", "firm", "group", "organisation", "organization"],
        &["org_name", "firm_name", "group_name"],
    ),
    (&["दर्ता नं", "द.नं", "registration no", "reg. no"], &["reg_no", "registration_no"]),
    (&["कैफियत", "remarks", "comments"], &["remarks", "comment", "comments"]),
    (&["उपयुक्त", "suitable", "suitability"], &["suitability"]),
    (&["क्षेत्रफल", "area"], &["land_area", "area"]),
    (&["मिति", "date"], &["visit_date", "date"]),
    (&["माग गरेको", "माग गरिएको", "माग विवरण", "प्रस्ताब गरिएको", "requested"], &["items", "requested"]),
    (&["कार्यक्रम कोड", "programme code", "program code"], &["program_code", "programme_code", "kra_sa"]),
    (&["आर्थिक वर्ष", "fiscal year"], &["fiscal_year", "fy"]),
];

/// A heading that is only "Name" means the person the form is about.
const NAME: &[&str] = &["name", "full name", "नाम", "नाम थर", "नामथर"];
const PERSON: &[&str] =
    &["applicant_name", "farmer_name", "name", "full_name", "beneficiary_name", "participant_name", "respondent_name"];

pub fn similarity(title: &str, field: &Field) -> f64 {
    let title_letters = simplified(title);
    let mut best: f64 = 0.0;
    for text in field.labels.iter().flatten() {
        best = best.max(alike(&title_letters, &simplified(text)));
    }
    best = best.max(alike(&title_letters, &simplified(&field.name.replace('_', " "))) * 0.95);
    let name = field.name.to_lowercase();
    if let Some(place) = PERSON.iter().position(|n| *n == name)
        && NAME.iter().any(|n| simplified(n) == title_letters)
    {
        best = best.max(0.7 - place as f64 * 0.02);
    }
    for (words, names) in SAME {
        // The first of the usual names is the likeliest.
        let Some(place) = names.iter().position(|n| *n == name) else { continue };
        let said = |w: &str| {
            let word = simplified(w);
            // Two letters, as in "द.नं.", are inside many other words.
            if word.len() < 3 { word == title_letters } else { contains(&title_letters, &word) }
        };
        if words.iter().any(|w| said(w)) {
            best = best.max(0.72 - place as f64 * 0.03);
        }
    }
    best
}

/// Whether a text has a word in it, however it is spelled.
pub fn has_word(text: &str, word: &str) -> bool {
    if word.is_ascii() {
        // "date" is not in "candidate", but "applicant" is in "applicants".
        let words: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
        return format!(" {words}").contains(&format!(" {word}"));
    }
    let word = simplified(word);
    if word.len() < 3 {
        // "आ.व." is not in "आवेदक".
        return text.split_whitespace().any(|t| simplified(t) == word);
    }
    contains(&simplified(text), &word)
}

fn contains(long: &[char], short: &[char]) -> bool {
    !short.is_empty() && long.windows(short.len()).any(|w| w == short)
}

/// 0 to 1: how many pairs of neighbouring letters two texts share.
pub(super) fn alike(a: &[char], b: &[char]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    if short.len() < 2 {
        return 0.0;
    }
    let mut pairs: Vec<&[char]> = long.windows(2).collect();
    let total = pairs.len() + short.len() - 1;
    let shared = short
        .windows(2)
        .filter(|w| match pairs.iter().position(|p| p == w) {
            Some(i) => {
                pairs.swap_remove(i);
                true
            }
            None => false,
        })
        .count();
    let dice = 2.0 * shared as f64 / total as f64;
    if short.len() >= 5 && contains(long, short) {
        dice.max(0.55 + 0.4 * short.len() as f64 / long.len() as f64)
    } else {
        dice
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::view::CellStyle;

    /// Column, text, and the columns and rows it covers.
    type Cell<'a> = (u32, &'a str, Option<(u32, u32)>);

    fn sheet(rows: &[(u32, &[Cell])], columns: usize) -> SheetView {
        SheetView {
            name: "S".into(),
            hidden: false,
            columns: vec![60.0; columns],
            styles: vec![CellStyle::default()],
            total_rows: rows.last().map_or(0, |r| r.0),
            pictures: vec![],
            rows: rows
                .iter()
                .map(|(row, cells)| RowView {
                    row: *row,
                    height: 20.0,
                    cells: cells
                        .iter()
                        .map(|(col, text, span)| CellView {
                            col: *col,
                            text: (*text).into(),
                            style: 0,
                            formula: false,
                            span: *span,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    #[test]
    fn finds_a_list_with_numbered_columns_and_old_entries() {
        let s = sheet(
            &[
                (1, &[(1, "नमुना कार्यालय", Some((5, 1)))]),
                (4, &[(1, "कार्यक्रम", Some((2, 1))), (4, "मिति", None)]),
                (6, &[(1, "क्र.सं.", None), (2, "नाम", None), (3, "ठेगाना", None), (4, "फोन", None), (5, "कैफियत", None)]),
                (7, &[(1, "1", None), (2, "2", None), (3, "3", None), (4, "4", None), (5, "5", None)]),
                (8, &[(1, "1", None), (2, "क", None), (3, "ख", None)]),
                (9, &[(1, "2", None), (2, "ग", None), (3, "घ", None)]),
                (10, &[(1, "तयार गर्ने", Some((3, 1)))]),
            ],
            5,
        );
        assert_eq!(find_layout(&s), Some(Layout { header: (6, 6), row: 8, last_row: 9, head_row: None }));
    }

    #[test]
    fn finds_a_group_heading_and_stops_at_the_total() {
        let s = sheet(
            &[
                (5, &[(1, "S.N.", None), (2, "Name", None), (3, "Phone", None), (4, "Budget", None)]),
                (6, &[(1, "(a) Irrigation", Some((4, 1)))]),
                (7, &[(1, "", None), (2, "", None)]),
                (8, &[(3, "Total", None), (4, "0", None)]),
            ],
            4,
        );
        assert_eq!(find_layout(&s), Some(Layout { header: (5, 5), row: 7, last_row: 7, head_row: Some(6) }));
    }

    #[test]
    fn finds_headings_in_two_levels() {
        let s = sheet(
            &[
                (3, &[(1, "क्र.सं.", Some((1, 2))), (2, "नाम", Some((1, 2))), (3, "दर्ता", Some((2, 1)))]),
                (4, &[(3, "मिति", None), (4, "नं.", None)]),
                (5, &[(1, "", None)]),
            ],
            4,
        );
        let layout = find_layout(&s).unwrap();
        assert_eq!((layout.header, layout.row), ((3, 4), 5));
        assert_eq!(heading(&s, &layout, 4), "दर्ता नं.");
    }

    #[test]
    fn matches_headings_despite_spelling() {
        let field = |name: &str, label: Option<&str>| Field {
            key: name.into(),
            name: name.into(),
            labels: vec![label.map(Into::into)],
            kind: FieldKind::Text,
            groups: vec![],
            repeat: None,
            choices: vec![],
            choice_file: None,
            required: false,
            conditional: false,
        };
        let citizenship = field("d_citizenship", Some("प्रस्तावक को नागरिकता प्रतिलिपि"));
        assert!(similarity("प्रस्तावकको नागरिकता प्रतिलिपी ", &citizenship) > 0.9);
        assert!(similarity("मोबाईल नं.", &field("phone", None)) > 0.55);
        assert!(similarity("बजेट", &citizenship) < 0.3);
        assert!(is_serial("क्र.सं.") && is_serial("S. N.") && !is_serial("दर्ता नं."));
    }

    #[test]
    fn a_bare_name_is_the_persons() {
        let field = |name: &str| Field {
            key: name.into(),
            name: name.into(),
            labels: vec![None],
            kind: FieldKind::Text,
            groups: vec![],
            repeat: None,
            choices: vec![],
            choice_file: None,
            required: false,
            conditional: false,
        };
        for title in ["Name", "नाम थर"] {
            assert!(similarity(title, &field("applicant_name")) > similarity(title, &field("program_name")), "{title}");
            assert!(similarity(title, &field("applicant_name")) >= 0.55, "{title}");
        }
    }
}
