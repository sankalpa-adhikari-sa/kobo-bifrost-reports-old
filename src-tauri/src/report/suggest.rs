//! First guesses for a new report: where the list is on a sheet, and which answer belongs in
//! which column. People correct them; a good guess leaves little to correct.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;

use super::model::{Across, Auto, CellContent, Digits, Format, ListDesign, Part, SheetDesign};
use crate::kobo::form::{Field, FieldKind, FormSchema};
use crate::xlsx::refs::cell_name;
use crate::xlsx::view::{CellStyle, CellView, RowView, SheetView};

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

/// The tables of a sheet, from top to bottom.
pub fn find_layouts(sheet: &SheetView) -> Vec<Layout> {
    let mut out: Vec<Layout> = find_layout(sheet).into_iter().collect();
    while let Some(last) = out.last().map(|l| l.last_row) {
        let Some(header) = sheet.rows.iter().find(|r| r.row > last && is_heading(sheet, r)) else { break };
        out.push(table_under(sheet, header));
    }
    out
}

/// The first of them.
pub fn find_layout(sheet: &SheetView) -> Option<Layout> {
    let rows: Vec<&RowView> = sheet.rows.iter().take(80).collect();
    let words = |r: &RowView| titles(r).filter(|c| c.span.is_none_or(|(cols, _)| cols <= 3)).count();
    let most = rows.iter().map(|r| words(r)).max().filter(|n| *n >= 2)?;
    // The first row that is about as full of words as any: headings come before entries.
    let header = rows.iter().find(|r| words(r) * 10 >= most * 6)?;
    Some(table_under(sheet, header))
}

fn titles(row: &RowView) -> impl Iterator<Item = &CellView> {
    filled(row).filter(|c| !is_number(&c.text))
}

fn row_at(sheet: &SheetView, row: u32) -> Option<&RowView> {
    sheet.rows.iter().find(|r| r.row == row)
}

fn look<'a>(sheet: &'a SheetView, cell: &CellView) -> Option<&'a CellStyle> {
    sheet.styles.get(cell.style as usize)
}

/// Whether most of a row's cells have lines around them.
fn is_drawn(sheet: &SheetView, row: &RowView) -> bool {
    let lines = |c: &&CellView| look(sheet, c).is_some_and(|s| s.borders.contains(&true));
    !row.cells.is_empty() && row.cells.iter().filter(lines).count() * 2 > row.cells.len()
}

/// Headings of a table further down. Names under signatures stand next to each other too, and so
/// do old entries, so these have lines and look different from the row under them.
pub(super) fn is_heading(sheet: &SheetView, row: &RowView) -> bool {
    if titles(row).count() < 2 || filled(row).any(|c| is_number(&c.text)) || is_total(row) || !is_drawn(sheet, row) {
        return false;
    }
    let depth = filled(row).filter_map(|c| c.span).map(|(_, rows)| rows).max().unwrap_or(1);
    let Some(under) = row_at(sheet, row.row + depth).filter(|r| is_drawn(sheet, r)) else { return false };
    let wide = |c: &CellView| c.span.map_or(1, |(cols, _)| cols);
    let (named, drawn): (u32, u32) = (titles(row).map(wide).sum(), under.cells.iter().map(wide).sum());
    let stands_out = titles(row).any(|c| {
        let below = under.cells.iter().find(|b| b.col == c.col).and_then(|b| look(sheet, b));
        look(sheet, c).zip(below).is_some_and(|(a, b)| (a.bold && !b.bold) || (a.fill.is_some() && a.fill != b.fill))
    });
    named * 10 >= drawn * 6 && stands_out
}

fn table_under(sheet: &SheetView, header: &RowView) -> Layout {
    // Headings in two levels: `A5:A6` merged next to a wide one over smaller ones.
    let depth = filled(header).filter_map(|c| c.span).map(|(_, rows)| rows).max().unwrap_or(1).min(4);
    let bottom = header.row + depth - 1;

    let mut row = bottom + 1;
    // Some forms number their columns: 1, 2, 3…
    if row_at(sheet, row).is_some_and(|r| {
        let n: Vec<String> = filled(r).map(|c| crate::bs_date::to_ascii_digits(c.text.trim())).collect();
        n.len() >= 3 && n.iter().enumerate().all(|(i, t)| *t == (i + 1).to_string())
    }) {
        row += 1;
    }
    let mut head_row = None;
    if let Some(r) = row_at(sheet, row) {
        let cells: Vec<&CellView> = filled(r).collect();
        let wide = |c: &CellView| c.span.is_some_and(|(cols, _)| cols as usize * 2 >= sheet.columns.len());
        if cells.len() == 1 && wide(cells[0]) {
            head_row = Some(row);
            row += 1;
        }
    }

    let mut last = row;
    let pattern = row_at(sheet, row);
    let drawn = pattern.is_some_and(|r| is_drawn(sheet, r));
    let pattern_merges: HashSet<u32> =
        pattern.iter().flat_map(|r| &r.cells).filter(|c| c.span.is_some()).map(|c| c.col).collect();
    for r in sheet.rows.iter().filter(|r| r.row > row) {
        let ends = r.row != last + 1
            || r.cells.is_empty()
            || is_total(r)
            || r.cells.iter().any(|c| c.span.is_some_and(|(cols, _)| cols > 1) && !pattern_merges.contains(&c.col))
            || (drawn && !is_drawn(sheet, r))
            || is_heading(sheet, r);
        if ends {
            break;
        }
        last = r.row;
    }
    Layout { header: (header.row, bottom), row, last_row: last, head_row }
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

/// A sheet with its first list found and its columns matched, ready to be checked.
pub fn suggest_sheet(sheet: &SheetView, schema: &FormSchema) -> SheetDesign {
    match find_layout(sheet).filter(|_| !sheet.hidden) {
        Some(layout) => suggest_list(sheet, &layout, schema),
        None => SheetDesign { name: sheet.name.clone(), ..Default::default() },
    }
}

/// The same for one of its tables.
pub fn suggest_list(sheet: &SheetView, layout: &Layout, schema: &FormSchema) -> SheetDesign {
    SheetDesign {
        name: sheet.name.clone(),
        lists: vec![ListDesign { row: layout.row, last_row: layout.last_row, grow_rows: true, ..Default::default() }],
        cells: suggest_cells(sheet, layout, schema),
        ..Default::default()
    }
}

pub fn suggest_cells(sheet: &SheetView, layout: &Layout, schema: &FormSchema) -> BTreeMap<String, CellContent> {
    let rows = (layout.row, layout.last_row);
    let mut titles: Vec<(u32, String)> = Vec::new();
    for col in 1..=sheet.columns.len() as u32 {
        // Formulas in the row keep working by themselves.
        if sheet.cell(layout.row, col).is_some_and(|c| c.formula) {
            continue;
        }
        titles.push((col, heading(sheet, layout, col)));
    }
    let found = matching(&titles, schema).into_iter();
    found.map(|(col, what)| (cell_name(layout.row, col), content_for(what, sheet, rows, (col, col)))).collect()
}

/// What goes beside or under titles, each known by its number: a question, or the row number.
fn matching<'a>(titles: &[(u32, String)], schema: &'a FormSchema) -> Vec<(u32, Option<&'a Field>)> {
    let mut out: Vec<(u32, Option<&Field>)> = Vec::new();
    let mut scored: Vec<(f64, u32, &Field)> = Vec::new();
    for (n, title) in titles.iter().filter(|(_, title)| !title.is_empty()) {
        if is_serial(title) {
            out.push((*n, None));
            continue;
        }
        for field in schema.fields.iter().filter(|f| f.repeat.is_none() && !f.name.starts_with('_')) {
            let score = similarity(title, field);
            if score >= 0.55 {
                scored.push((score, *n, field));
            }
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut taken, mut keys) = (HashSet::new(), HashSet::new());
    for (_, n, field) in scored {
        if !taken.contains(&n) && !keys.contains(&field.key) {
            taken.insert(n);
            keys.insert(&field.key);
            out.push((n, Some(field)));
        }
    }
    out
}

/// `rows` and `cols`: where the old entries are.
fn content_for(field: Option<&Field>, sheet: &SheetView, rows: (u32, u32), cols: (u32, u32)) -> CellContent {
    let format = format_for(field, sheet, rows, cols);
    CellContent::of(vec![match field {
        Some(field) => Part::Field { key: field.key.clone(), format },
        None => Part::Auto { what: Auto::RowNumber, format },
    }])
}

// ---- lists that grow to the right: their titles stand in a column, one under the other ----

/// The cells that a row shows, also those merged from above, from left to right.
fn shown(sheet: &SheetView, row: u32) -> Vec<&CellView> {
    let rows = sheet.rows.iter().take_while(|r| r.row <= row);
    let mut cells: Vec<&CellView> =
        rows.flat_map(|r| r.cells.iter().filter(move |c| row < r.row + c.span.map_or(1, |s| s.1))).collect();
    cells.sort_by_key(|c| c.col);
    cells
}

const fn end_of(cell: &CellView) -> u32 {
    match cell.span {
        Some((cols, _)) => cell.col + cols,
        None => cell.col + 1,
    }
}

/// The titles of a row, for the entries in a column. More than one when a title for several rows is
/// merged over them.
fn titles_beside(sheet: &SheetView, row: u32, col: u32) -> Vec<&str> {
    let cells = shown(sheet, row).into_iter().filter(|c| end_of(c) <= col && !is_number(&c.text));
    let mut texts: Vec<&str> = cells.map(|c| c.text.trim()).filter(|t| !t.is_empty()).collect();
    texts.dedup();
    texts
}

/// All of them: "Applicant Name".
pub fn title_beside(sheet: &SheetView, row: u32, col: u32) -> String {
    titles_beside(sheet, row, col).join(" ")
}

/// Whether a wide cell goes over the title of a row and its entries, such as a heading for the rows
/// under it.
pub fn is_wide(sheet: &SheetView, row: u32, col: u32) -> bool {
    shown(sheet, row).iter().any(|c| c.col < col && end_of(c) > col)
}

/// "Person 1" -> ("Person ", 1)
fn counted(text: &str) -> Option<(&str, u32)> {
    let text = text.trim();
    let start = text.trim_end_matches(|c: char| c.is_ascii_digit() || ('०'..='९').contains(&c));
    let number = crate::bs_date::to_ascii_digits(&text[start.len()..]).parse().ok()?;
    Some((start, number))
}

/// A list that grows to the right and has this row, with its rows matched. `col`: the column of its
/// entries; without it the first one after the titles. Nothing when the row has no title.
pub fn suggest_across(sheet: &SheetView, row: u32, col: Option<u32>, schema: &FormSchema) -> SheetDesign {
    let nothing = SheetDesign { name: sheet.name.clone(), ..Default::default() };
    let cells = shown(sheet, row);
    let mut titles = cells.iter().filter(|c| !c.text.trim().is_empty() && !is_number(&c.text));
    let Some(mut title) = titles.next() else { return nothing };
    // The title of several rows has one of their own next to it.
    while title.span.is_some_and(|(_, rows)| rows > 1) {
        let Some(next) = titles.next().filter(|c| c.col == end_of(title)) else { break };
        title = next;
    }
    let col = col.filter(|c| *c >= end_of(title)).unwrap_or_else(|| end_of(title));

    let lines = |r: u32, c: u32| {
        shown(sheet, r)
            .iter()
            .find(|x| x.col <= c && c < end_of(x))
            .and_then(|x| look(sheet, x))
            .is_some_and(|s| s.borders.contains(&true))
    };
    let drawn = lines(row, col);
    let belongs = |r: &u32| {
        let wide = is_wide(sheet, *r, col);
        (wide || !title_beside(sheet, *r, col).is_empty()) && (!drawn || wide || lines(*r, col))
    };
    let from = (1..=row).rev().take_while(belongs).filter(|r| !is_wide(sheet, *r, col)).last().unwrap_or(row);
    let to = (row..=sheet.total_rows).take_while(belongs).filter(|r| !is_wide(sheet, *r, col)).last().unwrap_or(row);
    let own: Vec<u32> = (from..=to).filter(|r| !is_wide(sheet, *r, col)).collect();
    let formula = |r: u32, c: u32| sheet.cell(r, c).is_some_and(|x| x.formula);

    let mut titles: Vec<(u32, String)> = Vec::new();
    for r in own.iter().filter(|r| !formula(**r, col)) {
        let beside = titles_beside(sheet, *r, col);
        titles.push((*r, beside.join(" ")));
        // The question may be called "Name" where the file has "Applicant" over it.
        titles.extend(beside.last().filter(|_| beside.len() > 1).map(|own| (*r, (*own).to_owned())));
    }
    let found = matching(&titles, schema);
    // Headings that count the entries: "1", or "Person 1".
    let numbers = own.first().filter(|r| !formula(**r, col) && found.iter().all(|(f, _)| f != *r)).and_then(|r| {
        let (start, _) = counted(sheet.text(*r, col)).filter(|(_, n)| *n == 1)?;
        let next = counted(sheet.text(*r, col + 1)) == Some((start, 2));
        (next || !start.is_empty()).then_some((*r, start))
    });
    let is_entry = |c: &u32| {
        let total = own.iter().any(|r| {
            let t = sheet.text(*r, *c).trim().trim_end_matches([':', '।', '-', ' ']).to_lowercase();
            TOTALS.contains(&t.as_str()) || (formula(*r, *c) && !formula(*r, col))
        });
        let follows = numbers.is_none_or(|(r, start)| {
            let text = sheet.text(r, *c);
            text.is_empty() || counted(text) == Some((start, c - col + 1))
        });
        let there = if drawn {
            own.iter().filter(|r| lines(**r, *c)).count() * 2 > own.len()
        } else {
            own.iter().any(|r| !sheet.text(*r, *c).is_empty())
        };
        there && !total && follows
    };
    let last_col = (col + 1..=sheet.columns.len() as u32).take_while(is_entry).last().unwrap_or(col);

    let mut cells: BTreeMap<String, CellContent> = found
        .into_iter()
        .map(|(r, what)| (cell_name(r, col), content_for(what, sheet, (r, r), (col, last_col))))
        .collect();
    if let Some((r, start)) = numbers {
        let mut content = content_for(None, sheet, (r, r), (col, last_col));
        if !start.is_empty() {
            content.parts.insert(0, Part::Text { text: start.to_owned() });
        }
        cells.insert(cell_name(r, col), content);
    }
    let across = Some(Across { col, last_col, ..Default::default() });
    let list = ListDesign { row: from, last_row: to, across, grow_rows: true, ..Default::default() };
    SheetDesign { lists: vec![list], cells, ..nothing }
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

/// How to write a question, judging by the old entries in these rows and columns.
pub fn format_for(field: Option<&Field>, sheet: &SheetView, rows: (u32, u32), cols: (u32, u32)) -> Format {
    // Where the old entries have words, such as "attached", the column is not for the photo itself.
    let mut format = Format::default();
    let old: Vec<&CellView> = sheet
        .rows
        .iter()
        .filter(|r| (rows.0..=rows.1.max(rows.0)).contains(&r.row))
        .flat_map(|r| r.cells.iter().filter(|c| (cols.0..=cols.1.max(cols.0)).contains(&c.col)))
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
    fn finds_a_second_table_but_no_signatures() {
        let plain = CellStyle::default();
        let lines = CellStyle { borders: [true; 4], ..plain.clone() };
        let bold = CellStyle { bold: true, ..lines.clone() };
        let mut s = sheet(
            &[
                (1, &[(1, "No", None), (2, "Name", None), (3, "Land", None)]),
                (2, &[(1, "1", None), (2, "Old", None), (3, "Entry", None)]),
                (3, &[(1, "2", None), (2, "Older", None), (3, "Entry", None)]),
                (4, &[(1, "Not suitable", None)]),
                (5, &[(1, "No", None), (2, "Name", None), (3, "Reason", None)]),
                (6, &[(1, "", None), (2, "", None), (3, "", None)]),
                (7, &[(1, "", None), (2, "Total", None), (3, "0", None)]),
                (9, &[(1, "Made by", None), (2, "Checked by", None), (3, "Approved by", None)]),
                (10, &[(1, "Officer", None), (2, "Officer", None), (3, "Chief", None)]),
            ],
            3,
        );
        s.styles = vec![plain, lines, bold];
        for r in &mut s.rows {
            let style = match r.row {
                1 | 5 | 7 => 2,
                2 | 3 | 6 => 1,
                _ => 0,
            };
            r.cells.iter_mut().for_each(|c| c.style = style);
        }
        let found: Vec<_> = find_layouts(&s).iter().map(|l| (l.header, l.row, l.last_row)).collect();
        assert_eq!(found, [((1, 1), 2, 3), ((5, 5), 6, 6)]);
    }

    fn field(name: &str, label: Option<&str>) -> Field {
        Field {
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
        }
    }

    /// The rows and columns of the list that grows to the right, and what goes into which cell.
    type Found = ((u32, u32), (u32, u32), Vec<String>);

    fn across(s: &SheetView, row: u32, col: Option<u32>) -> Option<Found> {
        let schema = FormSchema {
            fields: vec![field("name", Some("Name")), field("phone", Some("Phone")), field("village", Some("Village"))],
            ..Default::default()
        };
        let found = suggest_across(s, row, col, &schema);
        let list = found.lists.first()?;
        let a = list.across?;
        let text = |p: &Part| match p {
            Part::Text { text } => text.clone(),
            Part::Field { key, .. } => key.clone(),
            _ => "#".into(),
        };
        let cells = found.cells.iter().map(|(at, c)| format!("{at} {}", c.parts.iter().map(text).collect::<String>()));
        Some(((list.row, list.last_row), (a.col, a.last_col), cells.collect()))
    }

    #[test]
    fn finds_titles_in_a_column_for_a_list_to_the_right() {
        let mut s = sheet(
            &[
                (1, &[(1, "Visitors", Some((5, 1)))]),
                (2, &[(1, "Details", None), (2, "Person 1", None), (3, "Person 2", None), (4, "Total", None)]),
                (3, &[(1, "Name", None), (2, "old", None)]),
                (4, &[(1, "How to reach them", Some((4, 1)))]),
                (5, &[(1, "Phone", None), (2, "", None)]),
                (6, &[(1, "Village", None)]),
                (8, &[(1, "Made by", None)]),
            ],
            5,
        );
        let cells = ["B2 Person #", "B3 name", "B5 phone", "B6 village"].map(String::from).to_vec();
        // Without lines, by what is written: the title over everything and the signature are not in it.
        for (row, col) in [(3, None), (5, None), (3, Some(1)), (6, Some(2))] {
            assert_eq!(across(&s, row, col), Some(((2, 6), (2, 3), cells.clone())), "{row}");
        }
        assert_eq!(across(&s, 7, Some(2)), None);
        // A formula that the first entry does not have is a total.
        s.rows[1].cells[2] = CellView { text: "0".into(), formula: true, ..s.rows[1].cells[2].clone() };
        assert_eq!(across(&s, 3, None).unwrap().1, (2, 2));
    }

    #[test]
    fn finds_a_list_to_the_right_with_titles_in_two_levels() {
        let lines = CellStyle { borders: [true; 4], ..Default::default() };
        let mut s = sheet(
            &[
                (1, &[(1, "Visits", None)]),
                (2, &[(1, "1", None), (2, "Person", Some((1, 2))), (3, "Name", None), (4, "", None), (5, "", None)]),
                (3, &[(1, "2", None), (3, "Phone", None), (4, "", None), (5, "", None)]),
                (4, &[(1, "3", None), (2, "Village", Some((2, 1))), (4, "", None), (5, "", None)]),
                (5, &[(2, "Made by", None)]),
            ],
            6,
        );
        s.styles.push(lines);
        s.rows[1..4].iter_mut().flat_map(|r| &mut r.cells).for_each(|c| c.style = 1);
        assert_eq!(title_beside(&s, 3, 4), "Person Phone");
        let cells = ["D2 name", "D3 phone", "D4 village"].map(String::from).to_vec();
        assert_eq!(across(&s, 3, None), Some(((2, 4), (4, 5), cells)));
        // From another column on, when someone chooses it.
        assert_eq!(across(&s, 3, Some(5)).unwrap().1, (5, 5));
    }

    #[test]
    fn matches_headings_despite_spelling() {
        let citizenship = field("d_citizenship", Some("प्रस्तावक को नागरिकता प्रतिलिपि"));
        assert!(similarity("प्रस्तावकको नागरिकता प्रतिलिपी ", &citizenship) > 0.9);
        assert!(similarity("मोबाईल नं.", &field("phone", None)) > 0.55);
        assert!(similarity("बजेट", &citizenship) < 0.3);
        assert!(is_serial("क्र.सं.") && is_serial("S. N.") && !is_serial("दर्ता नं."));
    }

    #[test]
    fn a_bare_name_is_the_persons() {
        let field = |name: &str| field(name, None);
        for title in ["Name", "नाम थर"] {
            assert!(similarity(title, &field("applicant_name")) > similarity(title, &field("program_name")), "{title}");
            assert!(similarity(title, &field("applicant_name")) >= 0.55, "{title}");
        }
    }
}
