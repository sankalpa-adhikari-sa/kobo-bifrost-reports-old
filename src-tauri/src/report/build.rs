//! Makes the finished files from a template, a design and submissions.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use chrono::{NaiveDate, NaiveTime};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::check::written_in;
use super::columns;
use super::model::{
    Auto, CellContent, Choice, Design, Filter, FilterOp, Format, ListDesign, Part, Pick, SheetDesign, Sort, Split, Spot,
};
use super::values::{
    self, Record, Written, as_amount, compare, plain_number, split_link, together, typed, write_answer, write_date,
};
use super::word;
use crate::bs_date::to_ascii_digits;
use crate::docx::Template;
use crate::error::{Error, Result};
use crate::kobo::form::{Field, FieldKind, FormSchema};
use crate::photo::Photo;
use crate::xlsx::refs::CellRef;
use crate::xlsx::view::Viewer;
use crate::xlsx::{CellOut, CellValue, GroupRows, ListFill, Package, SheetFill, fill_sheet, recalculate};

pub struct Source<'a> {
    pub template: &'a [u8],
    /// The name the template file had: the fallback for the output's name.
    pub report_name: &'a str,
    pub design: &'a Design,
    pub schema: &'a FormSchema,
    pub submissions: &'a [Value],
    /// The other forms of `design.links`, in the same order.
    pub linked: &'a [(FormSchema, Vec<Value>)],
    pub today: NaiveDate,
    /// Whether files are written as offices in Nepal do, where nothing else is set up.
    pub nepal: bool,
    /// Finds a photo that was downloaded before.
    pub photos: &'a dyn Fn(&Photo) -> Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct Built {
    /// Without folder or ending. Several files can have the same one.
    pub name: String,
    pub extension: &'static str,
    pub bytes: Vec<u8>,
    /// Submissions in it.
    pub submissions: usize,
    /// The one it is about, when every submission gets its own.
    pub about: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outcome {
    /// Submissions that matched, over all files.
    pub used: usize,
    pub total: usize,
    /// Photos that are not on this computer; the file has their names instead.
    pub missing_photos: usize,
    pub warnings: Vec<String>,
}

/// The letters offices number groups with.
pub const LETTERS: [&str; 33] = [
    "क", "ख", "ग", "घ", "ङ", "च", "छ", "ज", "झ", "ञ", "ट", "ठ", "ड", "ढ", "ण", "त", "थ", "द", "ध", "न", "प", "फ", "ब",
    "भ", "म", "य", "र", "ल", "व", "श", "ष", "स", "ह",
];

pub(super) struct Context<'a> {
    pub(super) source: &'a Source<'a>,
    pub(super) fields: HashMap<String, &'a Field>,
}

/// What the pieces of one cell are about.
#[derive(Clone, Copy)]
pub(super) struct Scope<'a> {
    /// The entry a list cell belongs to; none for cells about many submissions.
    pub one: Option<&'a Record>,
    pub many: &'a [&'a Record],
    pub row_number: usize,
    pub number_in_group: usize,
    pub group: usize,
}

/// Makes the files one after another. `each` gets every finished file and how many there will be,
/// and says whether to go on.
pub fn build(source: &Source, mut each: impl FnMut(Built, usize) -> Result<bool>) -> Result<Outcome> {
    let ctx = Context::new(source);
    let records = ctx.records();
    let mut outcome = Outcome { total: records.len(), ..Default::default() };

    for key in source.design.used_keys() {
        if !ctx.fields.contains_key(key) && !source.schema.repeats.iter().any(|r| r.key == key) {
            let name = split_link(key).1.rsplit('/').next().unwrap_or(key);
            outcome
                .warnings
                .push(format!("The question “{name}” is no longer in the form, so nothing is written for it."));
        }
    }

    let wanted = ctx.wanted(&records);
    if wanted.is_empty() {
        return Ok(outcome);
    }
    let parts = ctx.made(wanted);
    outcome.used = parts.iter().map(Vec::len).sum();

    if let Some(word) = &source.design.word {
        let template = Template::open(source.template)?;
        let mut open = false;
        for part in &parts {
            let about = ctx.about(part);
            let word::Made { package, missing, open: left } = word::file(&ctx, &template, word, part)?;
            outcome.missing_photos += missing;
            open |= left;
            let (name, extension) = (ctx.file_name(part), template.extension());
            if !each(Built { name, extension, bytes: package.save()?, submissions: part.len(), about }, parts.len())? {
                break;
            }
        }
        if open {
            let more = if parts.len() > 1 { "the files" } else { "the file" };
            outcome.warnings.push(format!("Some blanks are still open in {more}, for you to finish in Word."));
        }
        return Ok(outcome);
    }
    let mut template = Package::open(source.template)?;
    let fixed = columns::add(&mut template, source.design)?;
    let skips = |s: &SheetDesign| s.lists.iter().any(|l| l.skip_unasked);
    let views = match source.design.sheets.iter().any(skips) {
        true => Viewer::new(&template)?.sheets(&template)?,
        false => vec![],
    };
    let extension = if template.has_macros() { "xlsm" } else { "xlsx" };
    let mut calculated = true;
    for part in &parts {
        let mut package = template.clone();
        package.make_plain()?;
        for sheet in &source.design.sheets {
            if let Some(mut fill) = ctx.sheet(sheet, part)? {
                fill.fixed.retain(|at, _| !columns::is_fixed(&fixed, &sheet.name, *at));
                if let Some(view) = views.iter().find(|v| v.name == sheet.name) {
                    columns::leave_out(&mut package, view, &mut fill)?;
                }
                outcome.missing_photos += load_photos(&mut fill, source.photos);
                fill_sheet(&mut package, &fill)?;
            }
        }
        let (bytes, values) = recalculate(package)?;
        calculated &= values;
        let (name, about) = (ctx.file_name(part), ctx.about(part));
        if !each(Built { name, extension, bytes, submissions: part.len(), about }, parts.len())? {
            break;
        }
    }
    if !calculated {
        outcome.warnings.push("Some formulas are calculated when you open the file in Excel.".into());
    }
    outcome.warnings.extend(open_blanks(source.design, parts.len() > 1));
    Ok(outcome)
}

/// Says which fields nobody wrote into, when there are any.
fn open_blanks(design: &Design, several: bool) -> Option<String> {
    let open: Vec<&str> = design.blank_names().into_iter().filter(|n| design.blanks.said(n).is_none()).collect();
    let files = if several { "the files" } else { "the file" };
    Some(match open.as_slice() {
        [] => return None,
        [one] => format!("“{one}” is not written yet. It is still marked in {files}, for you to finish in Excel."),
        [first, more @ ..] => {
            let more = if more.len() == 1 { format!("“{}”", more[0]) } else { format!("{} more", more.len()) };
            format!(
                "“{first}” and {more} are not written yet. They are still marked in {files}, for you to finish in Excel."
            )
        }
    })
}

/// What a report writes: every question with the ways it is written.
pub fn written_by(design: &Design) -> Vec<(&str, Vec<&Format>)> {
    let mut cells: Vec<(CellRef, &CellContent)> = design
        .sheets
        .iter()
        .flat_map(|s| &s.cells)
        .filter_map(|(address, content)| Some((CellRef::parse(address)?, content)))
        .collect();
    cells.sort_by_key(|(at, _)| (at.row, at.col));
    let blanks = design.word.iter().flat_map(|w| w.blanks.values());
    written_in(cells.into_iter().map(|(_, c)| c).chain(blanks).flat_map(|c| &c.parts).chain(&design.file_name))
}

/// The submissions the report uses, oldest first.
pub fn used(source: &Source) -> Vec<i64> {
    let ctx = Context::new(source);
    ctx.wanted(&ctx.records()).iter().map(|r| word::id_of(r)).collect()
}

/// The photos the files will show, each once: all of them, or those of the first file.
pub fn photos_in(source: &Source, first_file: bool) -> Result<Vec<Photo>> {
    let mut out: Vec<Photo> = Vec::new();
    if !source.design.has_photos() {
        return Ok(out);
    }
    let ctx = Context::new(source);
    let records = ctx.records();
    let mut seen = HashSet::new();
    let files = ctx.made(ctx.wanted(&records));
    let word =
        source.design.word.as_ref().map(|w| Ok::<_, Error>((w, Template::open(source.template)?))).transpose()?;
    for part in files.iter().take(if first_file { 1 } else { usize::MAX }) {
        if let Some((word, template)) = &word {
            out.extend(word::photos(&ctx, template, word, part)?.into_iter().filter(|p| seen.insert(p.id.clone())));
            continue;
        }
        for sheet in source.design.sheets.iter().filter(|s| s.cells.values().any(CellContent::shows_photo)) {
            let Some(mut fill) = ctx.sheet(sheet, part)? else { continue };
            let mut found: Vec<(u32, Photo)> = Vec::new();
            each_cell(&mut fill, |row, cell| {
                if let CellValue::Photos(photos) = &cell.value {
                    found.extend(photos.iter().map(|p| (row, p.clone())));
                }
            });
            found.sort_by_key(|(row, _)| *row);
            out.extend(found.into_iter().map(|(_, p)| p).filter(|p| seen.insert(p.id.clone())));
        }
    }
    Ok(out)
}

/// Every value to write, with a number that puts them in the order they will have in the sheet.
fn each_cell(fill: &mut SheetFill, mut f: impl FnMut(u32, &mut CellOut)) {
    // The last row of each list in the template, and how many entries there are up to there.
    let mut ends: Vec<(u32, u32)> = Vec::new();
    let mut entries = 0;
    for list in &mut fill.lists {
        let (first, last) = list.rows();
        let down = list.across.is_none();
        let mut row = first + entries;
        for group in &mut list.groups {
            group.cells.values_mut().for_each(|cell| f(row, cell));
            for entry in &mut group.entries {
                if down {
                    row += 1;
                    entries += 1;
                }
                entry.values_mut().for_each(|cell| f(row, cell));
            }
        }
        ends.push((last, entries));
    }
    for ((r, _), cell) in &mut fill.fixed {
        let above = ends.iter().rev().find(|(end, _)| r > end).map_or(0, |(_, entries)| *entries);
        f(*r + above, cell);
    }
}

/// Gives the photos of a sheet along; where one is not there its file name is written. Returns
/// how many were not.
fn load_photos(fill: &mut SheetFill, find: &dyn Fn(&Photo) -> Option<Vec<u8>>) -> usize {
    let mut found: HashMap<String, Vec<u8>> = HashMap::new();
    let mut missing = 0;
    each_cell(fill, |_, cell| {
        let CellValue::Photos(photos) = &mut cell.value else { return };
        let names: Vec<String> = photos.iter().map(|p| p.name.clone()).collect();
        photos.retain(|p| {
            if found.contains_key(&p.id) {
                return true;
            }
            let bytes = find(p);
            let there = bytes.is_some();
            found.extend(bytes.map(|b| (p.id.clone(), b)));
            there
        });
        missing += names.len() - photos.len();
        if photos.is_empty() {
            *cell = CellOut::text(names.join(", "));
        }
    });
    fill.photos = found;
    missing
}

impl<'a> Context<'a> {
    pub(super) fn new(source: &'a Source<'a>) -> Self {
        let mut fields: HashMap<String, &Field> = source.schema.fields.iter().map(|f| (f.key.clone(), f)).collect();
        for (link, (schema, _)) in source.design.links.iter().zip(source.linked) {
            fields.extend(schema.fields.iter().map(|f| (format!("{}:{}", link.id, f.key), f)));
        }
        Context { source, fields }
    }

    /// The submissions that at least one sheet wants.
    pub(super) fn wanted<'r>(&self, records: &'r [Record]) -> Vec<&'r Record> {
        let design = self.source.design;
        if let Some(word) = &design.word {
            return records.iter().filter(|r| self.passes(r, &word.filters)).collect();
        }
        let wants = |s: &SheetDesign, r| s.lists.is_empty() || s.lists.iter().any(|l| self.passes(r, &l.filters));
        let sheets: Vec<&SheetDesign> = design.sheets.iter().filter(|s| s.is_about_submissions()).collect();
        records.iter().filter(|r| sheets.is_empty() || sheets.iter().any(|s| wants(s, r))).collect()
    }

    pub(super) fn written(&self) -> Vec<(&'a str, Vec<&'a Format>)> {
        written_by(self.source.design)
    }

    /// The files without the ones someone left out.
    pub(super) fn made<'r>(&self, wanted: Vec<&'r Record>) -> Vec<Vec<&'r Record>> {
        let mut files = self.files(wanted);
        if let Some(word) = &self.source.design.word {
            files.retain(|f| self.file_path(f).is_none_or(|p| !word.without.contains(&p)));
        }
        files
    }

    fn about(&self, records: &[&Record]) -> Option<i64> {
        records.first().filter(|_| self.source.design.split == Split::PerSubmission).map(|r| word::id_of(r))
    }

    /// What the names of everything written for one of several files start with: `@12|`.
    pub(super) fn file_path(&self, records: &[&Record]) -> Option<String> {
        let first = records.first()?;
        let id = match &self.source.design.split {
            Split::OneFile => return None,
            Split::PerSubmission => word::id_of(first).to_string(),
            Split::PerValue { key } => first.text(key).unwrap_or_default(),
        };
        Some(format!("@{}|", id.replace('|', "/")))
    }

    /// Which submissions go into which file.
    pub(super) fn files<'r>(&self, wanted: Vec<&'r Record>) -> Vec<Vec<&'r Record>> {
        match &self.source.design.split {
            Split::OneFile => vec![wanted],
            Split::PerSubmission => wanted.into_iter().map(|r| vec![r]).collect(),
            Split::PerValue { key } => {
                let mut parts: Vec<(Option<String>, Vec<&Record>)> = Vec::new();
                for r in wanted {
                    let value = r.text(key);
                    match parts.iter_mut().find(|(v, _)| *v == value) {
                        Some((_, list)) => list.push(r),
                        None => parts.push((value, vec![r])),
                    }
                }
                parts.into_iter().map(|(_, list)| list).collect()
            }
        }
    }

    /// Submissions, oldest first, with the answers of linked forms added.
    pub(super) fn records(&self) -> Vec<Record> {
        let mut records = values::records(self.source.schema, self.source.submissions);
        records.sort_by(|a, b| a.submitted.cmp(&b.submitted));
        for (link, (schema, rows)) in self.source.design.links.iter().zip(self.source.linked) {
            let mut others = values::records(schema, rows);
            others.sort_by(|a, b| a.submitted.cmp(&b.submitted));
            // Later ones replace earlier ones: the newest counts.
            let by_answer: HashMap<String, &Record> =
                others.iter().filter_map(|r| Some((r.text(&link.other_key)?, r))).collect();
            for record in &mut records {
                let Some(other) = record.text(&link.this_key).and_then(|v| by_answer.get(&v)) else { continue };
                let added: Vec<(String, Value)> =
                    other.answers.iter().map(|(k, v)| (format!("{}:{k}", link.id), v.clone())).collect();
                record.answers.extend(added);
            }
        }
        records
    }

    pub(super) fn passes(&self, record: &Record, filters: &[Filter]) -> bool {
        filters.iter().filter(|f| !f.key.is_empty()).all(|f| {
            let answer = record.text(&f.key);
            let kind = self.fields.get(&f.key).map(|x| x.kind);
            let value = f.value.trim();
            let same = |a: &str| match kind {
                Some(FieldKind::SelectMany) => a.split_whitespace().any(|c| c == value),
                Some(FieldKind::DateTime) => a.get(..value.len()) == Some(value),
                _ => a == value || compare(Some(a), Some(value)) == Ordering::Equal,
            };
            // A day includes all of its hours: up to the 5th means through its last minute.
            let day = |a: &str| match kind {
                Some(FieldKind::DateTime | FieldKind::Date) => a.chars().take(value.len().max(10)).collect(),
                _ => a.to_owned(),
            };
            match f.op {
                FilterOp::Answered => answer.is_some(),
                FilterOp::NotAnswered => answer.is_none(),
                // Not filled in yet: it filters nothing, instead of everything.
                _ if value.is_empty() => true,
                FilterOp::Is => answer.is_some_and(|a| same(&a)),
                FilterOp::IsNot => !answer.is_some_and(|a| same(&a)),
                FilterOp::Contains => answer.is_some_and(|a| {
                    let label = self.display(record, &f.key);
                    let value = value.to_lowercase();
                    a.to_lowercase().contains(&value) || label.to_lowercase().contains(&value)
                }),
                FilterOp::AtLeast => answer.is_some_and(|a| compare(Some(&day(&a)), Some(value)) != Ordering::Less),
                FilterOp::AtMost => answer.is_some_and(|a| compare(Some(&day(&a)), Some(value)) != Ordering::Greater),
            }
        })
    }

    pub(super) fn display(&self, record: &Record, key: &str) -> String {
        let field = self.fields.get(key).copied();
        write_answer(record, key, field, &Format::default(), self.source.design.language).into_text(Default::default())
    }

    fn sheet(&self, design: &SheetDesign, records: &[&Record]) -> Result<Option<SheetFill>> {
        if design.cells.is_empty() && design.lists.is_empty() {
            return Ok(None);
        }
        let mut cells: Vec<(CellRef, &CellContent)> = Vec::new();
        for (address, content) in &design.cells {
            let at = CellRef::parse(address).ok_or_else(|| Error::msg(format!("“{address}” is not a cell.")))?;
            cells.push((at, content));
        }
        let lists = design.in_order();
        let chosen: Vec<Vec<&Record>> = lists.iter().map(|l| self.chosen(records, (*l).into())).collect();
        let mut fill = SheetFill { sheet: design.name.clone(), ..Default::default() };
        fill.grow_rows = lists.is_empty() || lists.iter().any(|l| l.grow_rows);
        fill.lists = lists.iter().zip(&chosen).map(|(list, kept)| self.list(list, &cells, kept)).collect();

        // Around the lists a cell is about one of them, or about everybody in any of them.
        let all: Vec<&Record> = match chosen.as_slice() {
            [] => records.to_vec(),
            [one] => one.clone(),
            more => {
                let there: HashSet<*const Record> = more.iter().flatten().map(|r| *r as *const Record).collect();
                records.iter().copied().filter(|r| there.contains(&(*r as *const Record))).collect()
            }
        };
        for (at, content) in &cells {
            if lists.iter().any(|l| l.spot(*at) != Spot::Outside) {
                continue;
            }
            let one = content.of_list.and_then(|row| lists.iter().position(|l| l.row == row));
            let scope = Scope::about(one.map_or(&all, |n| &chosen[n]));
            fill.fixed.insert((at.row, at.col), self.cell(content, &scope));
        }
        Ok(Some(fill))
    }

    /// The rows of one list, or its columns. `kept`: the submissions in it.
    fn list(&self, list: &ListDesign, cells: &[(CellRef, &CellContent)], kept: &[&Record]) -> ListFill {
        let block = list.block();
        let mut around: Vec<(CellRef, &CellContent)> = Vec::new();
        let mut mine: Vec<(u32, &CellContent)> = Vec::new();
        for (at, content) in cells {
            match list.spot(*at) {
                Spot::Group => around.push((*at, content)),
                Spot::Entry(key) => mine.push((key, content)),
                Spot::Old | Spot::Outside => {}
            }
        }
        let entries: Vec<Record> = match list.repeat.as_deref().filter(|r| !r.is_empty()) {
            Some(repeat) => kept.iter().flat_map(|r| entries_of(r, repeat)).collect(),
            None => kept.iter().map(|r| (*r).clone()).collect(),
        };
        let mut rows: Vec<&Record> = entries.iter().collect();
        self.sort(&mut rows, &list.sort);
        let groups: Vec<Vec<&Record>> = match list.group.as_ref().filter(|g| !g.by.is_empty()) {
            None => vec![rows],
            Some(g) => self.groups(rows, &g.by).into_iter().map(|(_, list)| list).collect(),
        };

        let across = list.across.map(|_| list.rows());
        let mut fill = ListFill { block, across, groups: vec![], grow_rows: list.grow_rows, unasked: vec![] };
        let mut number = 0;
        for (g, rows) in groups.iter().enumerate() {
            let mut out = GroupRows::default();
            let scope = Scope { one: None, many: rows, row_number: 0, number_in_group: 0, group: g };
            for (at, content) in &around {
                out.cells.insert((at.row, at.col), self.cell(content, &scope));
            }
            for (i, record) in rows.iter().enumerate() {
                number += 1;
                let scope = Scope { one: Some(record), row_number: number, number_in_group: i + 1, ..scope };
                out.entries.push(mine.iter().map(|(key, c)| (*key, self.cell(c, &scope))).collect());
            }
            fill.groups.push(out);
        }
        if list.skip_unasked && across.is_none() && number > 0 {
            fill.unasked = self.unasked(cells, block.row, &fill.groups, &groups);
        }
        if number == 0 {
            // An empty list keeps one row, with nothing in the cells that would have had answers.
            fill.groups = vec![GroupRows {
                cells: around.iter().map(|(at, _)| ((at.row, at.col), CellOut::default())).collect(),
                entries: vec![mine.iter().map(|(key, _)| (*key, CellOut::default())).collect()],
            }];
        }
        fill
    }

    /// The columns of a list that stay empty because the form asked nobody in it. A question that
    /// everybody is asked is not one of them: without answers its column is there to be filled in.
    fn unasked(
        &self,
        cells: &[(CellRef, &CellContent)],
        row: u32,
        written: &[GroupRows],
        groups: &[Vec<&Record>],
    ) -> Vec<u32> {
        let entries = || written.iter().flat_map(|g| &g.entries);
        let asked = |key: &str| {
            let plain = Part::Field { key: key.to_owned(), format: Format::default() };
            !self.fields.get(key).is_some_and(|f| f.conditional)
                || groups.iter().flatten().any(|r| {
                    let scope = Scope { one: Some(r), many: &[], row_number: 0, number_in_group: 0, group: 0 };
                    self.part(&plain, &scope).0 != Written::Nothing
                })
        };
        let mut out: Vec<u32> = cells
            .iter()
            .filter(|(at, _)| at.row == row)
            .filter(|(at, content)| {
                let mut keys = content.parts.iter().flat_map(|p| match p {
                    Part::Field { key, format } => vec![Some(key.as_str()), format.otherwise.as_deref()],
                    _ => vec![],
                });
                let has_question = content.parts.iter().any(|p| matches!(p, Part::Field { .. }));
                has_question
                    && entries().all(|e| e.get(&at.col).is_none_or(columns::is_empty))
                    && !keys.any(|k| k.is_some_and(asked))
            })
            .map(|(at, _)| at.col)
            .collect();
        out.sort_unstable();
        out
    }

    /// The submissions a list writes, without the older ones of each person when it says so.
    pub(super) fn chosen<'r>(&self, records: &[&'r Record], choice: Choice) -> Vec<&'r Record> {
        let mut kept: Vec<&Record> = records.iter().copied().filter(|r| self.passes(r, choice.filters)).collect();
        if let Some(key) = choice.newest_per {
            // Records come oldest first, so the last one with an answer is the newest.
            let newest: HashMap<String, *const Record> =
                kept.iter().filter_map(|r| Some((r.text(key)?, *r as *const Record))).collect();
            kept.retain(|r| r.text(key).is_none_or(|v| newest.get(&v) == Some(&(*r as *const Record))));
        }
        kept
    }

    pub(super) fn sort(&self, rows: &mut [&Record], sort: &[Sort]) {
        rows.sort_by(|a, b| {
            for s in sort.iter().filter(|s| !s.key.is_empty()) {
                let (x, y) = (self.sort_value(a, &s.key), self.sort_value(b, &s.key));
                // No answer stays last in both directions.
                let order = match (s.descending, x.is_some() && y.is_some()) {
                    (true, true) => compare(y.as_deref(), x.as_deref()),
                    _ => compare(x.as_deref(), y.as_deref()),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
            Ordering::Equal
        });
    }

    /// Submissions with the same answer to a question together.
    pub(super) fn groups<'r>(&self, rows: Vec<&'r Record>, by: &str) -> Vec<(Option<String>, Vec<&'r Record>)> {
        let mut groups: Vec<(Option<String>, Vec<&Record>)> = Vec::new();
        for r in rows {
            let value = r.text(by);
            match groups.iter_mut().find(|(v, _)| *v == value) {
                Some((_, list)) => list.push(r),
                None => groups.push((value, vec![r])),
            }
        }
        // In the order the form lists its choices, else by value.
        let choices = self.fields.get(by).map(|f| f.choices.as_slice()).unwrap_or_default();
        let place = |v: &Option<String>| {
            v.as_ref().and_then(|v| choices.iter().position(|c| c.name == *v)).unwrap_or(usize::MAX)
        };
        groups.sort_by(|(a, _), (b, _)| place(a).cmp(&place(b)).then_with(|| compare(a.as_deref(), b.as_deref())));
        groups
    }

    /// Choices sort as the form lists them; everything else by the answer.
    fn sort_value(&self, record: &Record, key: &str) -> Option<String> {
        let answer = record.text(key)?;
        let place = self.fields.get(key).and_then(|f| f.choices.iter().position(|c| c.name == answer));
        Some(place.map_or(answer, |p| p.to_string()))
    }

    fn cell(&self, content: &CellContent, scope: &Scope) -> CellOut {
        match content.parts.as_slice() {
            [] => CellOut::default(),
            // On its own an answer keeps its type: a number can be added up.
            [part] => {
                let (written, digits) = self.part(part, scope);
                written.into_cell(digits)
            }
            parts => {
                let texts: Vec<String> = parts
                    .iter()
                    .map(|p| {
                        let (written, digits) = self.part(p, scope);
                        written.into_text(digits)
                    })
                    .collect();
                // Only the words around missing answers would be left: leave the cell empty. Around a
                // field that someone left empty they stay, as "Signed by:" does.
                let answered = parts.iter().zip(&texts).any(|(p, t)| !matches!(p, Part::Text { .. }) && !t.is_empty());
                let has_answers = parts.iter().any(|p| !matches!(p, Part::Text { .. } | Part::Blank { .. }));
                if has_answers && !answered {
                    return CellOut::default();
                }
                CellOut::text(texts.concat().trim_matches([' ', '\n', '\r', '\t']))
            }
        }
    }

    pub(super) fn part(&self, part: &Part, scope: &Scope) -> (Written, super::model::Digits) {
        match part {
            Part::Text { text } => (Written::Text(text.clone()), Default::default()),
            Part::Field { key, format: format @ Format { otherwise: Some(other), .. } } => {
                let own = Format { otherwise: None, empty: String::new(), ..format.clone() };
                let (written, digits) = self.part(&Part::Field { key: key.clone(), format: own }, scope);
                if written != Written::Nothing && written != Written::Text(String::new()) {
                    return (written, digits);
                }
                // What is said about choices or units is about the first question only.
                let format = Format {
                    otherwise: None,
                    code: false,
                    replace: Default::default(),
                    picked: None,
                    area: None,
                    ..format.clone()
                };
                self.part(&Part::Field { key: other.clone(), format }, scope)
            }
            Part::Field { key, format } => {
                let field = self.fields.get(key).copied();
                let language = self.source.design.language;
                let records = scope.one.as_ref().map_or(scope.many, std::slice::from_ref);
                let written = match self.opened(key, records) {
                    Some((key, entries)) => {
                        let write = |r: &Record| write_answer(r, key, field, format, language);
                        match (scope.one, entries.as_slice()) {
                            (Some(_), [entry]) => write(entry),
                            // Two members of the same age are two answers.
                            (Some(_), [_, ..]) => {
                                let written: Vec<Written> = entries.iter().map(write).collect();
                                if let Some(photos) = all_photos(&written) {
                                    return (photos, format.digits);
                                }
                                let texts = written.into_iter().map(|w| w.into_text(format.digits));
                                let texts: Vec<String> = texts.filter(|t| !t.is_empty()).collect();
                                Written::Text(together(texts, format))
                            }
                            _ => self.pick(key, format, &entries.iter().collect::<Vec<_>>(), write),
                        }
                    }
                    None => {
                        let write = |r: &Record| write_answer(r, key, field, format, language);
                        match scope.one {
                            Some(record) => write(record),
                            None => self.pick(key, format, scope.many, write),
                        }
                    }
                };
                (as_amount(written, format), format.digits)
            }
            // Blanks of a Word file, which knows them (report/word.rs).
            Part::Sum { .. } => (Written::Nothing, Default::default()),
            Part::Blank { name, .. } => {
                let blanks = &self.source.design.blanks;
                let written = match blanks.said(name) {
                    Some(text) => typed(&text.replace("\r\n", "\n")),
                    // It stays marked, so it can be found and finished in Excel.
                    None => Written::Text(format!("{}{name}{}", blanks.marks.0, blanks.marks.1)),
                };
                (written, Default::default())
            }
            Part::Auto { what, format } => {
                let number = |n: usize| Written::Number(n as f64);
                let written = match what {
                    Auto::RowNumber => number(scope.row_number),
                    Auto::NumberInGroup => number(scope.number_in_group),
                    Auto::GroupNumber => number(scope.group + 1),
                    Auto::GroupLetter => match LETTERS.get(scope.group) {
                        Some(letter) => Written::Text((*letter).into()),
                        None => number(scope.group + 1),
                    },
                    Auto::GroupLatin => match u8::try_from(scope.group).ok().filter(|n| *n < 26) {
                        Some(n) => Written::Text(char::from(b'A' + n).into()),
                        None => number(scope.group + 1),
                    },
                    Auto::Count => number(scope.many.len()),
                    // Only a Word file has other lists to point at (report/word.rs).
                    Auto::InRows => Written::Nothing,
                    Auto::Today => write_date(self.source.today.and_time(NaiveTime::MIN), false, format),
                };
                (written, format.digits)
            }
        }
    }

    /// The entries that hold a question of a repeating group, when `records` are not entries of
    /// that group themselves, and the question's name in them.
    fn opened<'k>(&self, key: &'k str, records: &[&Record]) -> Option<(&'k str, Vec<Record>)> {
        let repeat = self.fields.get(key)?.repeat.as_deref()?;
        if records.iter().any(|r| r.get(key).is_some()) {
            return None;
        }
        // Inside a linked form's group the names have no link in front of them.
        let (link, name) = split_link(key);
        let repeat = link.map_or_else(|| repeat.to_owned(), |l| format!("{l}:{repeat}"));
        let entries: Vec<Record> = records.iter().flat_map(|r| entries_of(r, &repeat)).collect();
        (!entries.is_empty()).then_some((name, entries))
    }

    /// One value out of many submissions.
    fn pick(&self, key: &str, format: &Format, records: &[&Record], write: impl Fn(&Record) -> Written) -> Written {
        let answered = || records.iter().copied().filter(|r| r.get(key).is_some());
        let nothing = || match records.first() {
            Some(_) => write(&Record::default()),
            None => Written::Nothing,
        };
        let by_value = |a: &&Record, b: &&Record| compare(a.text(key).as_deref(), b.text(key).as_deref());
        match format.pick {
            Pick::Newest => answered().max_by(|a, b| a.submitted.cmp(&b.submitted)).map_or_else(nothing, &write),
            Pick::Oldest => answered().min_by(|a, b| a.submitted.cmp(&b.submitted)).map_or_else(nothing, &write),
            Pick::Smallest => answered().min_by(by_value).map_or_else(nothing, &write),
            Pick::Largest => answered().max_by(by_value).map_or_else(nothing, &write),
            Pick::Sum => {
                let numbers: Vec<f64> = answered()
                    .filter_map(|r| match write(r) {
                        Written::Number(n) => Some(n),
                        Written::Text(t) => plain_number(&to_ascii_digits(&t)),
                        _ => None,
                    })
                    .collect();
                if numbers.is_empty() { nothing() } else { Written::Number(numbers.iter().sum()) }
            }
            Pick::All => {
                let several = self.fields.get(key).is_some_and(|f| f.kind == FieldKind::SelectMany);
                let written: Vec<Written> = match several && format.picked.is_none() {
                    false => answered().map(&write).collect(),
                    // Two people who want a pump, one of them with a pipe, want two things.
                    true => {
                        let answers: Vec<String> = answered().filter_map(|r| r.text(key)).collect();
                        let mut codes: Vec<&str> = answers.iter().flat_map(|a| a.split_whitespace()).collect();
                        let mut seen = HashSet::new();
                        codes.retain(|c| seen.insert(*c));
                        let one = |c: &str| Record {
                            answers: [(key.to_owned(), Value::String(c.to_owned()))].into_iter().collect(),
                            ..Default::default()
                        };
                        codes.into_iter().map(|c| write(&one(c))).collect()
                    }
                };
                if let Some(photos) = all_photos(&written) {
                    return photos;
                }
                // One answer stays the number or the date it is.
                if let Some((first, others)) = written.split_first()
                    && others.iter().all(|w| w == first)
                {
                    return first.clone();
                }
                let mut texts: Vec<String> = Vec::new();
                for w in written {
                    let text = as_amount(w, format).into_text(format.digits);
                    if !text.is_empty() && !texts.contains(&text) {
                        texts.push(text);
                    }
                }
                if texts.is_empty() {
                    return nothing();
                }
                Written::Text(together(texts, format))
            }
        }
    }

    fn file_name(&self, records: &[&Record]) -> String {
        let scope = Scope::about(records);
        let text: String = self
            .source
            .design
            .file_name
            .iter()
            // A name of a field is no name for a file.
            .filter(|p| !matches!(p, Part::Blank { name, .. } if self.source.design.blanks.said(name).is_none()))
            .map(|p| {
                let (written, digits) = self.part(p, &scope);
                written.into_text(digits)
            })
            .collect();
        let name = safe_file_name(&text);
        if name.is_empty() { safe_file_name(self.source.report_name) } else { name }
    }
}

impl<'a> Scope<'a> {
    pub(super) fn about(records: &'a [&'a Record]) -> Self {
        Scope { one: None, many: records, row_number: 1, number_in_group: 1, group: 0 }
    }
}

/// The photos of several answers, to stand next to each other in one cell.
fn all_photos(written: &[Written]) -> Option<Written> {
    let photos: Vec<Photo> = written
        .iter()
        .filter_map(|w| if let Written::Photos(p) = w { Some(p.clone()) } else { None })
        .flatten()
        .collect();
    (!photos.is_empty()).then_some(Written::Photos(photos))
}

/// The entries of a repeating group, each with the answers of its submission around it.
/// A repeat inside a repeat gives one row per innermost entry.
pub(super) fn entries_of(record: &Record, repeat: &str) -> Vec<Record> {
    for (key, value) in &record.answers {
        let Value::Array(items) = value else { continue };
        if key != repeat && !repeat.starts_with(&format!("{key}/")) {
            continue;
        }
        let rows: Vec<Record> = items
            .iter()
            .filter_map(Value::as_object)
            .map(|item| {
                let mut entry = record.clone();
                entry.answers.remove(key);
                entry.answers.extend(item.clone());
                entry
            })
            .collect();
        return if key == repeat { rows } else { rows.iter().flat_map(|r| entries_of(r, repeat)).collect() };
    }
    vec![]
}

/// Works on Windows, macOS and Linux: no forbidden characters or names, not too long.
pub fn safe_file_name(text: &str) -> String {
    let cleaned: String =
        text.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let mut name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    // File systems count bytes, and a Devanagari letter is three of them.
    while name.len() > 180 {
        name.pop();
    }
    let name = name.trim_matches(['.', ' ', '-']).to_owned();
    let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if reserved { format!("{name}_") } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_files_safely() {
        assert_eq!(safe_file_name("सिंचाई 2083/84: सूची?"), "सिंचाई 2083-84- सूची");
        assert_eq!(safe_file_name("con"), "con_");
        assert_eq!(safe_file_name("  ../../etc  "), "etc");
        assert!(safe_file_name(&"क".repeat(200)).len() <= 180);
    }

    #[test]
    fn opens_repeats_inside_repeats() {
        let r = Record::of(&json!({
            "name": "x",
            "g/farm": [
                {"g/farm/no": 1, "g/farm/crop": [{"g/farm/crop/c": "a"}, {"g/farm/crop/c": "b"}]},
                {"g/farm/no": 2},
            ],
        }));
        assert_eq!(entries_of(&r, "g/farm").len(), 2);
        let crops = entries_of(&r, "g/farm/crop");
        assert_eq!(crops.len(), 2);
        assert_eq!(crops[1].text("g/farm/crop/c").as_deref(), Some("b"));
        assert_eq!(crops[1].text("g/farm/no").as_deref(), Some("1"));
        assert_eq!(crops[1].text("name").as_deref(), Some("x"));
    }
}
