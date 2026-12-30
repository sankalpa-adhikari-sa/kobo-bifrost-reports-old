//! Help from Claude: which question belongs in a blank, what a passage could say, what stands on a
//! paper. Everything that comes back is a proposal; the page shows it and people decide.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Core, Progress, TemplateSource, draw, find_layouts, look_at, read_template};
use crate::ai::{Claude, Paper, Place, Wish};
use crate::docx::Template;
use crate::docx::make::{Change, paragraphs, possible, with_blanks};
use crate::error::{Error, Result};
use crate::kobo::form::{Field, FormSchema};
use crate::report::check::label;
use crate::report::model::{CellContent, Design, Each, Part, SheetDesign, WordDesign};
use crate::report::suggest::{Layout, format_for, heading, is_serial, is_wide, title_beside};
use crate::report::suggest_word::{fill_with, unfilled};
use crate::report::word::{Behind, behind};
use crate::report::writing::Writing;
use crate::secrets;
use crate::xlsx::refs::cell_name;
use crate::xlsx::view::SheetView;

/// Letters of a document that go along to show what a blank is about.
const DOCUMENT: usize = 20_000;
/// A finished document longer than this is no letter.
const LONGEST_LETTER: usize = 80_000;
const MOST_PAPERS: usize = 5;
/// What one request can carry, before its bytes are written as letters.
const PAPERS_SIZE: usize = 20 << 20;

/// Help from Claude is on.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeKey {
    /// The key is in the system's password store rather than in a file.
    pub in_password_store: bool,
}

/// Which questions were found for the open blanks or columns of a template.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Proposals {
    pub found: Vec<Proposal>,
    /// How many places it was asked about.
    pub open: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Proposal {
    /// The blank, or the address of the cell.
    pub id: String,
    pub name: String,
    pub content: CellContent,
}

/// A text of a finished letter that could become a blank.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewBlank {
    pub paragraph: u32,
    /// All of its paragraph, to see where it is.
    pub line: String,
    pub text: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DraftWish {
    #[ts(type = "number")]
    pub report: i64,
    /// The report as it is on the page; what is saved when there is none.
    pub design: Option<Design>,
    /// Whose document it is, when it is one of a person's.
    #[ts(type = "number | null")]
    pub person: Option<i64>,
    /// The blank, as its ask calls it.
    pub path: String,
    pub so_far: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Drafted {
    pub text: String,
    /// Of the long answers, how many it was written from, and all there are.
    pub read: u32,
    pub all: u32,
}

/// A field to look for on a paper.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WantedField {
    pub path: String,
    pub name: String,
    /// Where it is used.
    pub hint: String,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FoundField {
    pub path: String,
    pub text: String,
    /// The words around it on the paper.
    pub quote: String,
    pub sure: bool,
}

impl Core {
    /// Checks the key before keeping it.
    pub async fn set_key(&self, key: &str) -> Result<ClaudeKey> {
        let key = key.trim().to_owned();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
            return Err(Error::BadKey);
        }
        let claude = Claude::new(&key, self.claude_server.as_deref())?;
        claude.check().await?;
        let secrets = self.secrets.clone();
        let in_password_store =
            tokio::task::spawn_blocking(move || secrets.save(secrets::CLAUDE, &key)).await.map_err(Error::other)??;
        let kept = ClaudeKey { in_password_store };
        self.db().set_setting("claude", Some(&serde_json::to_string(&kept)?))?;
        *self.claude.lock().unwrap_or_else(|e| e.into_inner()) = Some(claude);
        Ok(kept)
    }

    pub async fn forget_key(&self) -> Result<()> {
        let secrets = self.secrets.clone();
        tokio::task::spawn_blocking(move || secrets.forget(secrets::CLAUDE)).await.map_err(Error::other)??;
        *self.claude.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.db().set_setting("claude", None)
    }

    pub(super) fn claude_key(&self) -> Result<Option<ClaudeKey>> {
        Ok(self.db().setting("claude")?.and_then(|t| serde_json::from_str(&t).ok()))
    }

    async fn claude(&self) -> Result<Claude> {
        if let Some(c) = self.claude.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Ok(c);
        }
        self.claude_key()?.ok_or(Error::NoKey)?;
        let secrets = self.secrets.clone();
        let key = tokio::task::spawn_blocking(move || secrets.load(secrets::CLAUDE)).await.map_err(Error::other)??;
        let claude = Claude::new(&key.ok_or(Error::NoKey)?, self.claude_server.as_deref())?;
        *self.claude.lock().unwrap_or_else(|e| e.into_inner()) = Some(claude.clone());
        Ok(claude)
    }

    // ---- setting up a template ----

    /// Questions for the blanks of a Word file, or for the columns of a sheet, that nothing is set
    /// up for. `design`: as it is on the page.
    pub async fn propose(&self, id: i64, design: Design, sheet: Option<&str>) -> Result<Proposals> {
        let claude = self.claude().await?;
        let (schema, template) = {
            let db = self.db();
            (db.schema(&db.report(id)?.form_uid)?.unwrap_or_default(), db.template(id)?)
        };
        let at = |n: u32| (n as usize).checked_sub(1);
        if let Some(word) = &design.word {
            let template = Template::open(&template)?;
            let writing = Writing::of(&template, self.nepal());
            let blanks = unfilled(&template, word);
            if blanks.is_empty() {
                return Ok(Proposals::default());
            }
            let places: Vec<Place> = blanks
                .iter()
                .map(|b| Place { name: b.name.clone(), near: near(b, word, &schema, design.language) })
                .collect();
            let words: String = template.words().chars().take(DOCUMENT).collect();
            let matches = claude.match_blanks(&places, &words, &schema).await?;
            let mut out = Proposals { found: vec![], open: blanks.len() as u32 };
            for m in matches {
                let (Some(blank), Some(field)) = (
                    at(m.place).and_then(|n| blanks.get(n)),
                    at(m.question).and_then(|n| schema.fields.get(n)).filter(|f| !f.name.starts_with('_')),
                ) else {
                    continue;
                };
                let Some(content) = fill_with(&writing, word, blank, field) else { continue };
                out.add(blank.id.clone(), blank.name.clone(), content);
            }
            return Ok(out);
        }
        let sheets = draw(&template, &design)?.sheets;
        let gone = || Error::msg("This sheet is not in the file.");
        let view = sheets.iter().find(|s| Some(s.name.as_str()) == sheet).ok_or_else(gone)?;
        let columns = open_columns(view, &design);
        if columns.is_empty() {
            return Ok(Proposals::default());
        }
        let places: Vec<Place> = columns.iter().map(|c| Place { name: c.title.clone(), near: String::new() }).collect();
        let matches = claude.match_blanks(&places, "", &schema).await?;
        let mut out = Proposals { found: vec![], open: columns.len() as u32 };
        for m in matches {
            let Some(column) = at(m.place).and_then(|n| columns.get(n)) else { continue };
            let here = |f: &&Field| !f.name.starts_with('_') && (f.repeat.is_none() || f.repeat == column.repeat);
            let Some(field) = at(m.question).and_then(|n| schema.fields.get(n)).filter(here) else { continue };
            let format = format_for(Some(field), view, column.rows, column.cols);
            let content = CellContent::of(vec![Part::Field { key: field.key.clone(), format }]);
            out.add(cell_name(column.rows.0, column.cols.0), column.title.clone(), content);
        }
        Ok(out)
    }

    /// The texts of a finished letter that would be others the next time.
    pub async fn find_blanks(
        &self,
        source: &TemplateSource,
        form_uid: &str,
        progress: impl FnMut(Progress),
    ) -> Result<Vec<NewBlank>> {
        let claude = self.claude().await?;
        let lines = paragraphs(&read_template(source)?.1)?;
        if lines.is_empty() {
            return Err(Error::bad_template("there is no text in it"));
        }
        if lines.iter().map(|l| l.chars().count()).sum::<usize>() > LONGEST_LETTER {
            return Err(Error::msg(
                "This file is too long for this. In Word, write what changes in square brackets, such as [Name].",
            ));
        }
        let schema = self.form(form_uid, false, progress).await?.schema;
        let found = claude.find_blanks(&lines, &schema).await?;
        let changes = found.into_iter().filter_map(|b| {
            Some(Change { paragraph: (b.paragraph as usize).checked_sub(1)?, text: b.text, name: b.name })
        });
        let kept = possible(&lines, changes.collect()).into_iter().map(|c| NewBlank {
            paragraph: c.paragraph as u32,
            line: lines[c.paragraph].clone(),
            text: c.text,
            name: c.name,
        });
        Ok(kept.collect())
    }

    /// The file as a template, with names in brackets in place of the texts.
    pub fn put_blanks(source: &TemplateSource, blanks: Vec<NewBlank>) -> Result<TemplateSource> {
        use base64::Engine;
        let (name, bytes) = read_template(source)?;
        let changes: Vec<Change> = blanks
            .into_iter()
            .map(|b| Change { paragraph: b.paragraph as usize, text: b.text, name: b.name })
            .collect();
        let bytes = with_blanks(&bytes, &changes)?;
        look_at(&bytes, false)?;
        Ok(TemplateSource::Data { name, data: base64::engine::general_purpose::STANDARD.encode(bytes) })
    }

    // ---- writing ----

    /// A first text for a blank people write themselves, from the answers it is about.
    pub async fn draft(&self, wish: DraftWish) -> Result<Drafted> {
        let claude = self.claude().await?;
        let mut row = self.db().report(wish.report)?;
        let (row, gathered) = match wish.person {
            Some(person) => self.paper_of(&row.form_uid, wish.report, person).await?,
            None => {
                if let Some(design) = wish.design {
                    row.design = design;
                }
                let _one = self.working.lock().await;
                let gathered = self.gather(&row, false, |_| {}).await?;
                (row, gathered)
            }
        };
        let path = wish.path;
        let (Behind { ask, facts, document, others }, name) = tokio::task::spawn_blocking(move || {
            let source = gathered.source(&row, &|_| None);
            let found = match &row.design.word {
                Some(word) => behind(&source, word, &path)?,
                None => None,
            };
            Ok::<_, Error>((found.ok_or_else(|| Error::msg("This is not asked for any more."))?, row.name.clone()))
        })
        .await
        .map_err(Error::other)??;
        if facts.text.trim().is_empty() && wish.so_far.trim().is_empty() && wish.note.trim().is_empty() {
            return Err(Error::msg("There are no answers yet to write this from."));
        }
        let words: String = document.chars().take(DOCUMENT).collect();
        let others: Vec<String> = others.iter().map(|(name, text)| format!("[{name}]\n{text}")).collect();
        let mut passage = String::new();
        if !ask.heading.is_empty() {
            passage += &format!("Under the heading: {}\n", ask.heading);
        }
        if !ask.about.is_empty() {
            passage += &format!("About: {}\n", ask.about);
        }
        passage += &format!("{}[{}]{}", ask.before, ask.name, ask.after);
        let text = claude
            .draft(&Wish {
                document: &format!("{name}\n\n{words}"),
                facts: &facts.text,
                others: &others.join("\n\n"),
                passage: &passage,
                so_far: &wish.so_far,
                note: &wish.note,
            })
            .await?;
        Ok(Drafted { text, read: facts.read as u32, all: facts.all as u32 })
    }

    // ---- reading ----

    /// What scans and photos of papers say about the fields.
    pub async fn read_papers(&self, files: &[String], fields: Vec<WantedField>) -> Result<Vec<FoundField>> {
        let claude = self.claude().await?;
        if files.len() > MOST_PAPERS {
            return Err(Error::msg(format!("Choose up to {MOST_PAPERS} files at a time.")));
        }
        let files = files.to_vec();
        let papers =
            tokio::task::spawn_blocking(move || files.iter().map(|f| open_paper(f)).collect::<Result<Vec<_>>>())
                .await
                .map_err(Error::other)??;
        if papers.iter().map(Paper::size).sum::<usize>() > PAPERS_SIZE {
            return Err(Error::msg(
                "These files are too large to read together. Choose fewer, or only the pages you need.",
            ));
        }
        let place = |f: &WantedField| {
            let choices = match f.choices.is_empty() {
                true => String::new(),
                false => format!("One of: {}", f.choices.join(" | ")),
            };
            let near: Vec<&str> = [f.hint.trim(), &choices].into_iter().filter(|t| !t.is_empty()).collect();
            Place { name: f.name.clone(), near: near.join(". ") }
        };
        let places: Vec<Place> = fields.iter().map(place).collect();
        let mut out: Vec<FoundField> = Vec::new();
        for read in claude.read_papers(&papers, &places).await? {
            let Some(field) = (read.field as usize).checked_sub(1).and_then(|n| fields.get(n)) else { continue };
            let mut text = read.text.trim().to_owned();
            if !field.choices.is_empty() {
                let same = |c: &&String| c.trim().to_lowercase() == text.to_lowercase();
                let Some(choice) = field.choices.iter().find(same) else { continue };
                text = choice.clone();
            }
            if text.is_empty() {
                continue;
            }
            match out.iter_mut().find(|f| f.path == field.path) {
                // Said in two ways: someone has to look.
                Some(before) => before.sure &= before.text == text,
                None => out.push(FoundField {
                    path: field.path.clone(),
                    text,
                    quote: read.quote.trim().to_owned(),
                    sure: read.sure,
                }),
            }
        }
        Ok(out)
    }
}

impl Proposals {
    fn add(&mut self, id: String, name: String, content: CellContent) {
        if !self.found.iter().any(|p| p.id == id) {
            self.found.push(Proposal { id, name, content });
        }
    }
}

/// What helps to know a blank besides its name.
fn near(blank: &crate::docx::Blank, design: &WordDesign, schema: &FormSchema, language: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    for (what, text) in [("column", &blank.column), ("row", &blank.row)] {
        if !text.is_empty() {
            out.push(format!("{what} “{text}”"));
        }
    }
    let name = |key: &str| schema.field(key).map_or_else(|| key.to_owned(), |f| label(f, language));
    match blank.part.as_ref().and_then(|id| design.parts.get(id)).map(|p| &p.each) {
        Some(Each::Submission) => out.push("written for every submission".into()),
        Some(Each::Value { key }) => out.push(format!("written for every different answer to “{}”", name(key))),
        Some(Each::Entry { .. }) => out.push("written for every entry of what is asked several times".into()),
        _ => {}
    }
    out.join(", ")
}

/// A column of a list that nothing goes into yet, or a row of one that grows to the right.
struct Column {
    title: String,
    /// The first of its rows and of its columns are the cell to fill, the others have old entries.
    rows: (u32, u32),
    cols: (u32, u32),
    /// The repeating group its list writes the entries of.
    repeat: Option<String>,
}

fn open_columns(view: &SheetView, design: &Design) -> Vec<Column> {
    let layouts = find_layouts(view);
    let set = design.sheets.iter().find(|s| s.name == view.name);
    let lists = set.map(SheetDesign::in_order).unwrap_or_default();
    // Each list with the headings above it; without any list the first table is meant.
    let over = |row: u32| layouts.iter().rfind(|l| l.header.1 < row);
    let tables: Vec<(&Layout, u32, u32, Option<String>)> = match lists.is_empty() {
        true => layouts.first().map(|l| (l, l.row, l.last_row, None)).into_iter().collect(),
        false => {
            let down = lists.iter().filter(|l| l.across.is_none());
            down.filter_map(|l| Some((over(l.row)?, l.row, l.last_row, l.repeat.clone()))).collect()
        }
    };
    let is_open = |row: u32, col: u32| {
        !view.cell(row, col).is_some_and(|c| c.formula)
            && set.and_then(|s| s.cells.get(&cell_name(row, col))).is_none_or(|c| c.parts.is_empty())
    };
    let mut columns: Vec<Column> = Vec::new();
    for (layout, row, last, repeat) in tables {
        columns.extend((1..=view.columns.len() as u32).filter(|&col| is_open(row, col)).map(|col| Column {
            title: heading(view, layout, col),
            rows: (row, last),
            cols: (col, col),
            repeat: repeat.clone(),
        }));
    }
    for (list, across) in lists.iter().filter_map(|l| Some((l, l.across?))) {
        let rows = (list.row..=list.last_row).filter(|&r| is_open(r, across.col) && !is_wide(view, r, across.col));
        columns.extend(rows.map(|r| Column {
            title: title_beside(view, r, across.col),
            rows: (r, r),
            cols: (across.col, across.last_col),
            repeat: list.repeat.clone(),
        }));
    }
    columns.retain(|c| !c.title.is_empty() && !is_serial(&c.title));
    columns
}

fn open_paper(path: &str) -> Result<Paper> {
    let path = Path::new(path);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let gone = |_| Error::msg(format!("“{name}” could not be opened. It may have been moved or deleted."));
    if std::fs::metadata(path).map_err(gone)?.len() > 60 << 20 {
        return Err(Error::msg(format!("“{name}” is too large to read. Save it smaller, or only the pages you need.")));
    }
    Paper::read(&name, std::fs::read(path).map_err(gone)?)
}
