//! Fills a Word template from submissions, and finds out what only a person can write into it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

use chrono::Local;
use regex::Regex;
use serde::Serialize;
use serde_json::Value as Json;
use ts_rs::TS;

use super::amounts::{calculate, is_amount, money, money_in_thousands, read_number};
use super::build::{Context, Scope, Source, entries_of};
use super::check::Names;
use super::facts::{Facts, facts};
use super::model::{Auto, CellContent, Digits, Each, Format, Part as Piece, PartDesign, Split, WordDesign, WriteAs};
use super::values::{Record, Written, as_amount, parse_date, rounded};
use super::writing::Writing;
use crate::docx::{Answers, Blank, Copies, Part, Place, Template, Value, fill};
use crate::error::Result;
use crate::kobo::form::FieldKind;
use crate::photo::Photo;
use crate::xlsx::Package;

/// Something to write by hand before a file is made.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Ask {
    /// Its name in `WordDesign::written`. For rows, what the names of their blanks start with:
    /// the row's number, `|` and the column's name follow.
    pub path: String,
    /// The blank of the template, or the part for rows.
    pub id: String,
    pub name: String,
    /// The heading it is under, and whom or what this copy of it is about.
    pub heading: String,
    pub about: String,
    /// Which file, when it is asked for every file.
    pub file: String,
    /// The words around it in its sentence.
    pub before: String,
    pub after: String,
    pub long: bool,
    pub choices: Vec<String>,
    /// Its line can be left out.
    pub line: bool,
    /// Outside of any part, so it can be asked for every file or once for all.
    pub outside: bool,
    /// For a table whose rows people write.
    pub rows: Vec<AskColumn>,
    /// For a part with photos: the ones there are. `path` is their name in `WordDesign::chosen`.
    pub photos: Vec<AskPhoto>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AskPhoto {
    /// Its name in the list of chosen ones.
    pub tag: String,
    pub title: String,
    /// Kobo's id of the photo.
    pub photo: String,
    pub chosen: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AskColumn {
    pub name: String,
    pub label: String,
    pub choices: Vec<String>,
}

/// One of several files a report makes.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AskFile {
    /// What the paths of its asks start with. In `WordDesign::without` it leaves the file out.
    pub path: String,
    /// What its file name says about it.
    pub name: String,
    /// More to tell it from others with the same name.
    pub about: String,
}

pub(super) struct Made {
    pub package: Package,
    /// Photos that are not on this computer.
    pub missing: usize,
    /// Some blanks are left for someone to fill in Word.
    pub open: bool,
}

pub(super) fn file(ctx: &Context, template: &Template, design: &WordDesign, records: &[&Record]) -> Result<Made> {
    let mut writer = Writer::new(ctx, template, design, records);
    let mut whole = writer.whole(records);
    let mut package = fill(template, &mut writer, &whole)?;
    if writer.points_at_rows {
        // Only a finished list says in which row each submission is.
        writer = Writer { rows: std::mem::take(&mut writer.found), ..Writer::new(ctx, template, design, records) };
        whole = writer.whole(records);
        package = fill(template, &mut writer, &whole)?;
    }
    Ok(Made { package, missing: writer.missing, open: writer.open })
}

pub(super) fn photos(
    ctx: &Context,
    template: &Template,
    design: &WordDesign,
    records: &[&Record],
) -> Result<Vec<Photo>> {
    let mut writer = Writer::new(ctx, template, design, records);
    let whole = writer.whole(records);
    fill(template, &mut writer, &whole)?;
    Ok(writer.photos)
}

/// What nobody said yet, in the order of the template, and the files there can be. `written`
/// answers are asked for too, so they can be changed.
pub fn asks(source: &Source, design: &WordDesign) -> Result<(Vec<Ask>, Vec<AskFile>)> {
    let template = Template::open(source.template)?;
    let ctx = Context::new(source);
    let records = ctx.records();
    let wanted = ctx.wanted(&records);
    let names = Names::new(source.schema, &ctx.written(), &wanted, source.design.language);
    let parts = ctx.files(wanted);
    let files = files_of(&ctx, &parts, &names);
    // Without parts about submissions every file asks the same.
    let alike = design.parts.values().all(|p| p.each == Each::Written);
    let mut out: Vec<Ask> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (n, records) in parts.iter().enumerate() {
        let asks = if alike && n > 0 {
            let first = files[0].path.as_str();
            let own = out.iter().filter_map(|a| Some((a.path.strip_prefix(first)?, a)));
            own.map(|(rest, a)| Ask { path: format!("{}{rest}", files[n].path), ..a.clone() }).collect()
        } else {
            let mut writer = Writer::new(&ctx, &template, design, records);
            let whole = writer.whole(records);
            fill(&template, &mut writer, &whole)?;
            writer.asks
        };
        for mut ask in asks {
            if let Some(file) = files.get(n).filter(|f| ask.path.starts_with(&f.path)) {
                ask.file = file.name.clone();
            }
            if seen.insert(ask.path.clone()) {
                out.push(ask);
            }
        }
    }
    Ok((out, files))
}

/// What a blank somebody writes into is about.
pub struct Behind {
    pub ask: Ask,
    pub facts: Facts,
    /// What the template says, with its blanks in brackets.
    pub document: String,
    /// Other long texts of the same file that are written already: their names and what they say.
    pub others: Vec<(String, String)>,
}

/// None when nobody is asked for this path any more.
pub fn behind(source: &Source, design: &WordDesign, path: &str) -> Result<Option<Behind>> {
    let template = Template::open(source.template)?;
    let ctx = Context::new(source);
    let records = ctx.records();
    let wanted = ctx.wanted(&records);
    let files = ctx.files(wanted.clone());
    let own = |f: &&Vec<&Record>| ctx.file_path(f).is_some_and(|p| path.starts_with(&p));
    let mine: Vec<&Vec<&Record>> = files.iter().find(own).map_or_else(|| files.iter().take(50).collect(), |f| vec![f]);
    for file in &mine {
        let mut writer = Writer::new(&ctx, &template, design, file);
        writer.behind = Some((path.to_owned(), None));
        let whole = writer.whole(file);
        fill(&template, &mut writer, &whole)?;
        let Some((_, Some(about))) = writer.behind.take() else { continue };
        let long = writer.asks.iter().filter(|a| a.long && a.path != path);
        let others = long.filter_map(|a| Some((a.name.clone(), writer.said(&a.path)?.to_owned()))).collect();
        let Some(ask) = writer.asks.iter().find(|a| a.path == path).cloned() else { continue };
        // Outside of any part, and the same in all files: about everybody.
        let all = about.around.is_none() && mine.len() > 1;
        let everybody: Vec<Record> = if all { wanted.iter().map(|r| (*r).clone()).collect() } else { vec![] };
        let records = if all { &everybody } else { about.records.as_ref() };
        let facts = facts(&ctx, records, &Writing::of(&template, source.nepal));
        return Ok(Some(Behind { ask, facts, document: template.words(), others }));
    }
    Ok(None)
}

fn files_of(ctx: &Context, parts: &[Vec<&Record>], names: &Names) -> Vec<AskFile> {
    let file = |records: &Vec<&Record>| {
        let first = records.first()?;
        let path = ctx.file_path(records)?;
        if let Split::PerValue { key } = &ctx.source.design.split {
            return Some(AskFile { path, name: ctx.display(first, key), about: String::new() });
        }
        let scope = Scope::about(records);
        let fields = ctx.source.design.file_name.iter().filter(|p| matches!(p, Piece::Field { .. }));
        let said = fields.map(|p| {
            let (written, digits) = ctx.part(p, &scope);
            written.into_text(digits)
        });
        let said = said.filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join(" ");
        let known = names.of(first);
        Some(match said.is_empty() || said == known {
            true => AskFile { path, name: known, about: String::new() },
            false => AskFile { path, name: said, about: known },
        })
    };
    let mut files: Vec<AskFile> = parts.iter().filter_map(file).collect();
    let mut count: HashMap<(String, String), usize> = HashMap::new();
    for f in &files {
        *count.entry((f.name.clone(), f.about.clone())).or_default() += 1;
    }
    for (f, records) in files.iter_mut().zip(parts) {
        if count.get(&(f.name.clone(), f.about.clone())).is_some_and(|n| *n > 1) {
            let sent = records[0].text("_submission_time").and_then(|t| parse_date(&t));
            let sent = sent.map(|(d, _)| format!("sent on {}", d.and_utc().with_timezone(&Local).format("%-d %b %Y")));
            f.about = [Some(f.about.clone()).filter(|a| !a.is_empty()), sent]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
        }
    }
    files
}

/// What a copy of a part is about, or the whole file.
#[derive(Clone)]
struct About {
    records: Rc<Vec<Record>>,
    /// It stands for one submission, not for one or more.
    one: bool,
    number: usize,
    /// What the ids of blanks here start with, and the names of what is written into them.
    within: String,
    path: String,
    title: String,
    /// A row somebody writes.
    by_hand: bool,
    around: Option<Rc<About>>,
}

struct Writer<'a> {
    ctx: &'a Context<'a>,
    template: &'a Template,
    design: &'a WordDesign,
    writing: Writing,
    names: Names,
    /// What the names of everything written for this file only start with.
    file: String,
    asks: Vec<Ask>,
    /// The table, the submission and its row there: what this run found, and what an earlier one did.
    found: Vec<(String, i64, usize)>,
    rows: Vec<(String, i64, usize)>,
    points_at_rows: bool,
    photos: Vec<Photo>,
    missing: usize,
    open: bool,
    /// Blanks being worked out.
    busy: RefCell<Vec<String>>,
    /// What sums need although the template has no blank for it.
    needed: RefCell<Vec<String>>,
    /// A path someone wants to know more about, and what it is about once it is found.
    behind: Option<(String, Option<About>)>,
}

static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:तालिका|table)\s*([0-9०-९.]*[0-9०-९])").unwrap());

impl<'a> Writer<'a> {
    fn new(ctx: &'a Context<'a>, template: &'a Template, design: &'a WordDesign, records: &[&Record]) -> Self {
        let names = Names::new(ctx.source.schema, &ctx.written(), records, ctx.source.design.language);
        let file = ctx.file_path(records).unwrap_or_default();
        let points_at_rows =
            design.blanks.values().flat_map(|c| &c.parts).any(|p| matches!(p, Piece::Auto { what: Auto::InRows, .. }));
        Self {
            ctx,
            template,
            design,
            writing: Writing::of(template, ctx.source.nepal),
            names,
            file,
            asks: vec![],
            found: vec![],
            rows: vec![],
            points_at_rows,
            photos: vec![],
            missing: 0,
            open: false,
            busy: RefCell::default(),
            needed: RefCell::default(),
            behind: None,
        }
    }

    fn whole(&self, records: &[&Record]) -> About {
        let mut kept = self.ctx.chosen(records, self.design.into());
        self.ctx.sort(&mut kept, &self.design.sort);
        About {
            records: Rc::new(kept.into_iter().cloned().collect()),
            one: false,
            number: 1,
            within: String::new(),
            path: String::new(),
            title: String::new(),
            by_hand: false,
            around: None,
        }
    }

    /// The name of what is written into a blank, or the start of it for a part.
    fn path(&self, id: &str, about: &About) -> String {
        let name = id.strip_prefix(about.within.as_str()).unwrap_or(id);
        if about.around.is_none() && self.design.per_file.iter().any(|p| p == id) {
            return format!("{}{name}", self.file);
        }
        format!("{}{name}", about.path)
    }

    fn said(&self, path: &str) -> Option<&'a str> {
        self.design.said(path, &self.file)
    }

    fn piece(&self, piece: &Piece, about: &About) -> (Written, Digits) {
        match piece {
            Piece::Auto { what: Auto::InRows, format } => {
                (Written::Text(format.digits.write(self.in_rows(about))), format.digits)
            }
            Piece::Sum { formula, format } => {
                let written = self.sum(formula, format, about).map_or(Written::Nothing, Written::Number);
                (as_amount(written, format), format.digits)
            }
            piece => {
                let records: Vec<&Record> = about.records.iter().collect();
                let scope = Scope {
                    one: records.first().copied().filter(|_| about.one),
                    many: &records,
                    row_number: about.number,
                    number_in_group: about.number,
                    group: about.number - 1,
                };
                self.ctx.part(piece, &scope)
            }
        }
    }

    fn text(&self, content: &CellContent, about: &About) -> String {
        let texts: Vec<String> = content
            .parts
            .iter()
            .map(|p| {
                let (written, digits) = self.piece(p, about);
                written.into_text(digits)
            })
            .collect();
        // Only the words around missing answers would be left.
        let is_text = |p: &Piece| matches!(p, Piece::Text { .. });
        let answered = content.parts.iter().zip(&texts).any(|(p, t)| !is_text(p) && !t.is_empty());
        if !answered && !content.parts.iter().all(is_text) {
            return String::new();
        }
        texts.concat()
    }

    fn sum(&self, formula: &str, format: &Format, about: &About) -> Option<f64> {
        // All names are looked at, also after one without a number: each of them may have to be asked.
        let mut whole = true;
        let n = calculate(formula, &mut |name| {
            let n = self.number_of(name, about);
            whole &= n.is_some();
            Some(n.unwrap_or(1.0))
        })?;
        whole.then(|| rounded(n, format.decimals.unwrap_or(2)))
    }

    /// The number of the nearest blank with this name.
    fn number_of(&self, name: &str, about: &About) -> Option<f64> {
        let mut here = Some(Rc::new(about.clone()));
        while let Some(a) = here {
            let id = format!("{}{name}", a.within);
            if let Some(content) = self.design.blanks.get(&id).filter(|c| !c.parts.is_empty()) {
                // A blank that needs itself would never end.
                if self.busy.borrow().contains(&id) {
                    return None;
                }
                self.busy.borrow_mut().push(id);
                let n = self.number(content, &a);
                self.busy.borrow_mut().pop();
                return n;
            }
            if self.template.blanks.iter().any(|b| b.id == id) {
                return self.said(&self.path(&id, &a)).and_then(read_number);
            }
            if a.around.is_none() {
                return self.number_elsewhere(name, &a);
            }
            here = a.around.clone();
        }
        None
    }

    /// What a sum needs that no blank here is for: as another letter works it out, else it is asked.
    fn number_elsewhere(&self, name: &str, whole: &About) -> Option<f64> {
        if let Some(content) = self.design.helpers.get(name) {
            if self.busy.borrow().iter().any(|b| b == name) {
                return None;
            }
            self.busy.borrow_mut().push(name.into());
            let n = self.number(content, whole);
            self.busy.borrow_mut().pop();
            return n;
        }
        if !self.needed.borrow().iter().any(|n| n == name) {
            self.needed.borrow_mut().push(name.into());
        }
        self.said(&self.path(name, whole)).and_then(read_number)
    }

    fn ask_needed(&mut self, whole: &About) {
        for name in self.needed.take() {
            let path = self.path(&name, whole);
            self.ask(Ask { path, id: name.clone(), name, outside: true, ..Default::default() });
        }
    }

    /// What a blank gets as a number, also when it is written in words.
    fn number(&self, content: &CellContent, about: &About) -> Option<f64> {
        match content.parts.as_slice() {
            [Piece::Sum { formula, format }] => self.sum(formula, format, about),
            [Piece::Field { key, format }] => {
                let format = Format { write_as: WriteAs::Number, ..format.clone() };
                let (written, digits) = self.piece(&Piece::Field { key: key.clone(), format }, about);
                read_number(&written.into_text(digits))
            }
            _ => read_number(&self.text(content, about)),
        }
    }

    /// What someone typed, in the digits of the file: most keyboards only have 1, 2, 3.
    fn typed(&self, blank: &Blank, text: &str) -> String {
        if !text.contains(char::is_numeric) || text.contains(char::is_alphabetic) {
            return text.to_owned();
        }
        let amount = is_amount(&blank.name) && text.chars().all(|c| c.is_numeric() || " .,".contains(c));
        let grouped = if self.writing.money == WriteAs::Money { money } else { money_in_thousands };
        let text = read_number(text).filter(|_| amount).map_or_else(|| text.to_owned(), grouped);
        self.writing.digits.write(text)
    }

    /// `1, 4, 5`, with the number of the table when there are several: `3.1: 1, 4; 3.3: 2`.
    fn in_rows(&self, about: &About) -> String {
        let mut tables: Vec<(&str, Vec<String>)> = Vec::new();
        for (table, id, row) in &self.rows {
            if tables.last().is_none_or(|(t, _)| t != table) {
                tables.push((table, vec![]));
            }
            if about.records.iter().any(|r| id_of(r) == *id)
                && let Some((_, rows)) = tables.last_mut()
            {
                rows.push(row.to_string());
            }
        }
        let several = tables.len() > 1;
        let named = tables.into_iter().filter(|(_, rows)| !rows.is_empty()).map(|(table, rows)| match several {
            true => format!("{table}: {}", rows.join(", ")),
            false => rows.join(", "),
        });
        named.collect::<Vec<_>>().join("; ")
    }

    fn each(&self, part: &Part) -> PartDesign {
        let simple = !part.nested && !self.blanks_of(part).any(|b| b.picture);
        let usual = if simple { Each::Written } else { Each::AsIs };
        let design =
            self.design.parts.get(&part.id).cloned().unwrap_or(PartDesign { each: usual, ..Default::default() });
        match design.each {
            Each::Written if !simple => PartDesign { each: Each::AsIs, ..design },
            _ => design,
        }
    }

    fn blanks_of<'b>(&'b self, part: &'b Part) -> impl Iterator<Item = &'b Blank> {
        self.template.blanks.iter().filter(|b| b.part.as_ref() == Some(&part.id))
    }

    /// The submissions of a part's copies, with the name and the title of each copy.
    fn copies_of(&self, part: &Part, design: &PartDesign, about: &About) -> Vec<(String, String, Vec<Record>, bool)> {
        let single = |r: &Record| (id_of(r).to_string(), self.names.of(r), vec![r.clone()], true);
        let records: Vec<&Record> = about.records.iter().filter(|r| self.ctx.passes(r, &design.filters)).collect();
        match &design.each {
            Each::Submission => records.into_iter().map(single).collect(),
            Each::Entry { repeat } => records
                .into_iter()
                .flat_map(|r| {
                    let entries = entries_of(r, repeat).into_iter().enumerate();
                    entries.map(|(n, e)| (format!("{}.{n}", id_of(r)), self.names.of(r), vec![e], true))
                })
                .collect(),
            Each::Value { key } => {
                let several = self.ctx.fields.get(key).is_some_and(|f| f.kind == FieldKind::SelectMany);
                // As if every submission had only one of its answers: that is the one to write.
                let apart: Vec<Record> = match several {
                    false => records.into_iter().cloned().collect(),
                    true => records
                        .into_iter()
                        .flat_map(|r| {
                            let codes = r.text(key).unwrap_or_default();
                            let codes: Vec<String> = codes.split_whitespace().map(str::to_owned).collect();
                            codes.into_iter().map(|code| {
                                let mut one = r.clone();
                                one.answers.insert(key.clone(), Json::String(code));
                                one
                            })
                        })
                        .collect(),
                };
                let mut groups = self.ctx.groups(apart.iter().collect(), key);
                if design.most_first {
                    groups.sort_by_key(|(_, list)| std::cmp::Reverse(list.len()));
                }
                groups
                    .into_iter()
                    .map(|(value, list)| {
                        let title = list.first().map(|r| self.ctx.display(r, key)).unwrap_or_default();
                        (value.unwrap_or_else(|| "-".into()), title, list.into_iter().cloned().collect(), false)
                    })
                    .collect()
            }
            Each::Written | Each::AsIs => {
                log::warn!("{} has no submissions", part.id);
                vec![]
            }
        }
    }

    fn ask(&mut self, ask: Ask) {
        if !self.asks.iter().any(|a| a.path == ask.path) {
            self.asks.push(ask);
        }
    }

    fn photos_in(&self, content: &CellContent, about: &About) -> Vec<Photo> {
        match content.parts.as_slice() {
            [piece] => match self.piece(piece, about).0 {
                Written::Photos(photos) => photos,
                _ => vec![],
            },
            _ => vec![],
        }
    }
}

impl Answers for Writer<'_> {
    type Scope = About;

    fn value(&mut self, blank: &Blank, about: &About, place: Place) -> Value {
        let content = self.design.blanks.get(&blank.id).filter(|c| !c.parts.is_empty());
        if blank.picture {
            let Some(content) = content else { return Value::Open };
            let Some(photo) = self.photos_in(content, about).into_iter().next() else { return Value::Gone };
            let bytes = (self.ctx.source.photos)(&photo);
            self.photos.push(photo);
            return match bytes {
                Some(bytes) => Value::Photo(bytes),
                None => {
                    self.missing += 1;
                    Value::Open
                }
            };
        }
        if let Some(content) = content {
            let text = self.text(content, about);
            if !self.needed.borrow().is_empty() {
                let mut whole = about.clone();
                while let Some(around) = whole.around.take() {
                    whole = (*around).clone();
                }
                self.ask_needed(&whole);
            }
            // An amount that cannot be worked out yet must not go missing unseen.
            if text.is_empty() && content.parts.iter().any(|p| matches!(p, Piece::Sum { .. })) {
                self.open = true;
                return Value::Open;
            }
            return Value::Text(text);
        }
        let path = self.path(&blank.id, about);
        if let Some((_, found @ None)) = self.behind.as_mut().filter(|(wanted, _)| *wanted == path) {
            *found = Some(about.clone());
        }
        if !about.by_hand {
            self.ask(Ask {
                path: path.clone(),
                id: blank.id.clone(),
                name: blank.name.clone(),
                heading: place.heading.into(),
                about: about.title.clone(),
                // In a table the words of its row say more.
                before: if place.before.trim().is_empty() { blank.row.clone() } else { place.before.into() },
                after: place.after.into(),
                long: blank.long,
                choices: blank.choices.clone(),
                line: place.line,
                outside: about.around.is_none(),
                ..Default::default()
            });
            if place.line && self.design.is_left_out(&path, &self.file) {
                return Value::Gone;
            }
        }
        match self.said(&path) {
            Some(text) => Value::Text(self.typed(blank, &text.replace("\r\n", "\n"))),
            None => {
                self.open = true;
                Value::Open
            }
        }
    }

    fn copies(&mut self, part: &Part, about: &About, place: Place, first: usize) -> Copies<About> {
        let design = self.each(part);
        // Outside of a table a photo is what a part is there for.
        let photo = (!part.rows)
            .then(|| self.blanks_of(part).filter(|b| b.picture).find_map(|b| self.design.blanks.get(&b.id)))
            .flatten();
        let mut path = self.path(&part.id, about);
        // Every file has other photos to choose from.
        if photo.is_some() && about.around.is_none() && !path.starts_with('@') {
            path.insert_str(0, &self.file);
        }
        let copy = |number: usize, name: &str, title: String, records: Vec<Record>, one: bool| About {
            records: Rc::new(records),
            one,
            number,
            within: format!("{}|", part.id),
            path: format!("{path}@{}|", name.replace('|', "/")),
            title,
            by_hand: false,
            around: Some(Rc::new(about.clone())),
        };
        match design.each {
            Each::AsIs => {
                self.open = true;
                Copies::AsIs
            }
            Each::Written => {
                let start = format!("{path}@");
                let written = self.design.written.iter().filter(|(k, t)| k.starts_with(&start) && !t.trim().is_empty());
                let row = |k: &String| k[start.len()..].split('|').next()?.parse::<usize>().ok();
                let rows = written.filter_map(|(k, _)| row(k)).max().unwrap_or(0).min(1000);
                let column = |b: &Blank| AskColumn {
                    name: b.name.clone(),
                    label: if b.column.is_empty() { b.name.clone() } else { b.column.clone() },
                    choices: b.choices.clone(),
                };
                let mut columns: Vec<AskColumn> = Vec::new();
                for b in self.blanks_of(part).filter(|b| !self.design.blanks.contains_key(&b.id)) {
                    if !columns.iter().any(|c| c.name == b.name) {
                        columns.push(column(b));
                    }
                }
                self.ask(Ask {
                    path: start,
                    id: part.id.clone(),
                    name: place.before.into(),
                    heading: place.heading.into(),
                    about: about.title.clone(),
                    outside: about.around.is_none(),
                    rows: columns,
                    ..Default::default()
                });
                if rows == 0 {
                    self.open = true;
                    return Copies::AsIs;
                }
                let row = |n: usize| About {
                    by_hand: true,
                    ..copy(n, &n.to_string(), String::new(), about.records.to_vec(), about.one)
                };
                Copies::Each((1..=rows).map(row).collect())
            }
            _ => {
                let mut out: Vec<About> = Vec::new();
                let mut photos: Vec<AskPhoto> = Vec::new();
                for (tag, title, records, one) in self.copies_of(part, &design, about) {
                    let next = copy(out.len() + 1, &tag, title.clone(), records, one);
                    if let Some(content) = photo {
                        let Some(first) = self.photos_in(content, &next).into_iter().next() else { continue };
                        photos.push(AskPhoto { tag, title, photo: first.id, chosen: false });
                    }
                    out.push(next);
                }
                if photo.is_some() {
                    // Next month's photos are others: the choice counts while one of its photos is there.
                    let still = |c: &&Vec<String>| c.is_empty() || photos.iter().any(|p| c.contains(&p.tag));
                    let mine = self.design.chosen.get(&path).filter(still);
                    let most = design.at_most.map_or(usize::MAX, |n| n as usize);
                    for (n, p) in photos.iter_mut().enumerate() {
                        p.chosen = mine.map_or(n < most, |c| c.contains(&p.tag));
                    }
                    let mut chosen = photos.iter().map(|p| p.chosen);
                    out.retain(|_| chosen.next() == Some(true));
                    out.iter_mut().enumerate().for_each(|(n, a)| a.number = n + 1);
                    if photos.len() > 1 || self.file.is_empty() {
                        self.ask(Ask {
                            path: path.clone(),
                            id: part.id.clone(),
                            heading: place.heading.into(),
                            about: about.title.clone(),
                            photos,
                            ..Default::default()
                        });
                    }
                }
                if part.rows && matches!(design.each, Each::Submission | Each::Entry { .. }) {
                    let table = TABLE.captures(place.before).map(|c| c[1].to_owned()).unwrap_or_default();
                    let rows = out.iter().enumerate();
                    self.found.extend(rows.map(|(n, a)| (table.clone(), id_of(&a.records[0]), first + n)));
                }
                Copies::Each(out)
            }
        }
    }
}

pub(super) fn id_of(record: &Record) -> i64 {
    record.answers.get("_id").and_then(Json::as_i64).unwrap_or_default()
}
