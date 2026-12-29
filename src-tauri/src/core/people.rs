//! People: every submission of a form with the documents made for it, and what the office knows
//! about it. Documents are the reports that make a file for each submission.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    Core, FileInfo, FindPhoto, Gathered, Progress, ReportInfo, RunResult, id_of, missing_photos, now, write_new,
};
use crate::db::{Column, Db, Fact, LEFT_OUT, ReportRow};
use crate::docx::Template;
use crate::error::{Error, Result};
use crate::report::build::{Outcome, Source, build, photos_in, safe_file_name, used, written_by};
use crate::report::check::{Finding, Names, check};
use crate::report::model::{Design, Each, Split, WordDesign};
use crate::report::suggest_word::{KnownBy, Whose, known_by, learn, needed, open_blanks, whose};
use crate::report::values::{Record, records};
use crate::report::word::{Ask, asks};

/// Everyone in a form, newest first.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct People {
    pub documents: Vec<DocumentName>,
    pub people: Vec<PersonRow>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DocumentName {
    #[ts(type = "number")]
    pub report: i64,
    pub name: String,
    pub word: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonRow {
    #[ts(type = "number")]
    pub id: i64,
    pub who: String,
    /// More to tell them from others: the firm or the person, and the place.
    pub about: String,
    pub submitted: String,
    /// How far each of `People::documents` is.
    pub documents: Vec<Stage>,
    pub last_file_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Stage {
    /// The conditions of the report leave this person out.
    NotFor,
    ToMake,
    Made,
}

/// One submission with all that is written for its documents.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Person {
    pub who: String,
    pub about: String,
    pub submitted: String,
    /// Of the form's languages, the one its documents are in.
    pub language: usize,
    /// What is asked once for all of the documents.
    pub asks: Vec<PersonAsk>,
    pub documents: Vec<PersonDocument>,
    pub texts: PersonTexts,
    pub findings: Vec<Finding>,
    pub files: Vec<FileInfo>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonAsk {
    pub ask: Ask,
    /// About the office or the programme, not about the person.
    pub office: bool,
    /// The reports that use it.
    #[ts(type = "number[]")]
    pub documents: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonDocument {
    #[ts(type = "number")]
    pub report: i64,
    pub name: String,
    pub word: bool,
    pub stage: Stage,
    /// What is asked for this one only.
    pub asks: Vec<Ask>,
}

/// What is written for a person, by the paths of the asks.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonTexts {
    pub written: BTreeMap<String, String>,
    pub documents: Vec<DocumentTexts>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DocumentTexts {
    #[ts(type = "number")]
    pub report: i64,
    pub written: BTreeMap<String, String>,
    pub without: Vec<String>,
    pub chosen: BTreeMap<String, Vec<String>>,
}

/// What the paths of everything written for one submission start with.
fn start_of(id: i64) -> String {
    format!("@{id}|")
}

/// The submission and the blank of a path that is about one.
fn split_path(path: &str) -> Option<(i64, &str)> {
    let (id, name) = path.strip_prefix('@')?.split_once('|')?;
    Some((id.parse().ok()?, name))
}

fn makes_letters(design: &Design) -> bool {
    design.split == Split::PerSubmission && design.word.is_some()
}

/// A report with what is known about people in it, as if it had been written there. To make its
/// files (`all`), also what the report asks only once.
pub(super) fn whole_report(db: &Db, id: i64, all: bool) -> Result<ReportRow> {
    let mut row = db.report(id)?;
    if makes_letters(&row.design)
        && let Some(word) = &mut row.design.word
    {
        for f in db.facts(&row.form_uid, None)? {
            if (all || word.per_file.contains(&f.name)) && whose(&f.name) != Whose::Letter {
                word.written.insert(start_of(f.submission) + &f.name, f.value);
            }
        }
    }
    Ok(row)
}

/// Keeps a design, and what it says about people for all of their documents.
pub(super) fn keep_design(db: &Db, id: i64, design: &Design) -> Result<()> {
    let mut design = design.clone();
    let mut facts = Vec::new();
    if makes_letters(&design)
        && let Some(word) = &mut design.word
    {
        let WordDesign { written, per_file, .. } = word;
        written.retain(|path, value| {
            let Some((submission, name)) = split_path(path) else { return true };
            if !per_file.iter().any(|p| p == name) || whose(name) == Whose::Letter {
                return true;
            }
            facts.push(Fact { submission, name: name.into(), value: std::mem::take(value), written_at: now() });
            false
        });
    }
    db.together(|| {
        db.update_report(id, Column::Design, Some(&serde_json::to_string(&design)?))?;
        keep_facts(db, &db.report(id)?.form_uid, facts)
    })
}

/// Only what is new or another: the rest keeps the day it was written.
pub(super) fn keep_facts(db: &Db, uid: &str, facts: Vec<Fact>) -> Result<()> {
    if facts.is_empty() {
        return Ok(());
    }
    let known: HashMap<(i64, String), String> =
        db.facts(uid, None)?.into_iter().map(|f| ((f.submission, f.name), f.value)).collect();
    for f in facts {
        let before = known.get(&(f.submission, f.name.clone()));
        if before.map_or(!f.value.is_empty(), |v| *v != f.value) {
            db.add_fact(uid, &f, true)?;
        }
    }
    Ok(())
}

/// What a finished letter says about its person, so that the next one says the same.
pub(super) fn said_in(template: &[u8], design: &Design, submission: i64) -> Result<Vec<Fact>> {
    let Some(word) = design.word.as_ref().filter(|_| makes_letters(design)) else { return Ok(vec![]) };
    let template = Template::open(template)?;
    let own = open_blanks(&template, word).into_iter().filter(|b| whose(&b.name) != Whose::Letter);
    let said = own.filter_map(|b| {
        let start = start_of(submission);
        let path = if word.per_file.contains(&b.id) { start.clone() + &b.id } else { b.id.clone() };
        let value = word.said(&path, &start)?;
        (!word.is_left_out(&path, &start)).then(|| Fact {
            submission,
            name: b.id.clone(),
            value: value.into(),
            written_at: now(),
        })
    });
    Ok(said.collect())
}

/// The design of a new letter with what the other letters of the form say about its blanks.
pub(super) fn learned(template: &Template, design: &mut WordDesign, letters: &[ReportRow]) {
    let others: Vec<&WordDesign> = letters.iter().filter_map(|r| r.design.word.as_ref()).collect();
    learn(template, design, &others, false);
    for blank in open_blanks(template, design) {
        // The office is the same in all of them.
        let said = others.iter().filter_map(|o| o.written.get(&blank.id)).find(|t| !t.trim().is_empty());
        if let Some(text) = said.filter(|_| whose(&blank.name) == Whose::Office) {
            design.written.insert(blank.id.clone(), text.clone());
        }
    }
}

/// The documents of a form with their answers, and what is known about its people.
struct Papers {
    all: Vec<(ReportRow, Gathered)>,
    facts: Vec<Fact>,
}

fn no_photos(_: &crate::photo::Photo) -> Option<Vec<u8>> {
    None
}

impl Papers {
    fn records(&self) -> Vec<Record> {
        let Some((_, gathered)) = self.all.first() else { return vec![] };
        let mut all = records(&gathered.main.0, &gathered.main.1);
        all.sort_by(|a, b| b.submitted.cmp(&a.submitted));
        all
    }

    fn known_by(&self, all: &[Record]) -> Option<KnownBy<'_>> {
        self.all.first().map(|(_, g)| known_by(&g.main.0, all))
    }

    fn language(&self) -> usize {
        self.all.first().map_or(0, |(row, _)| row.design.language)
    }

    fn names(&self, all: &[Record]) -> Option<Names> {
        let written = self.all.iter().flat_map(|(row, _)| written_by(&row.design)).collect::<Vec<_>>();
        let schema = &self.all.first()?.1.main.0;
        Some(Names::new(schema, &written, &all.iter().collect::<Vec<_>>(), self.language()))
    }

    /// The name of every person, and what else is known to recognise them.
    fn listed(&self, all: &[Record]) -> Vec<(String, String)> {
        let (Some(names), Some(known)) = (self.names(all), self.known_by(all)) else { return vec![] };
        let one = |r: &Record| {
            let who = names.of(r);
            let mut about: Vec<String> = Vec::new();
            for field in [known.firm, known.person, known.place].into_iter().flatten() {
                let text = super::read(r, field, self.language());
                if !text.is_empty() && text != who && !about.contains(&text) {
                    about.push(text);
                }
            }
            (who, about.join(" · "))
        };
        all.iter().map(one).collect()
    }

    /// Every document as it is for one person: all that is theirs is asked, with what is known.
    fn for_person(&mut self, id: i64) -> Result<()> {
        let all = self.records();
        let programme = self.known_by(&all).and_then(|k| k.programme.cloned());
        let of = |r: &Record| programme.as_ref().and_then(|f| r.text(&f.key));
        let mine = all.iter().find(|r| id_of(r) == id).and_then(of);
        let alike: HashSet<i64> = all.iter().filter(|r| of(r) == mine).map(id_of).collect();
        let several = all.iter().filter_map(of).collect::<HashSet<_>>().len() > 1;
        // The one written last, of people in the same programme.
        let mut usual: HashMap<&str, &Fact> = HashMap::new();
        for f in self.facts.iter().filter(|f| alike.contains(&f.submission) && !f.value.is_empty()) {
            let last = usual.entry(&f.name).or_insert(f);
            if f.written_at > last.written_at {
                *last = f;
            }
        }
        let mine: HashMap<&str, &str> =
            self.facts.iter().filter(|f| f.submission == id).map(|f| (f.name.as_str(), f.value.as_str())).collect();
        let start = start_of(id);
        let designs: Vec<Option<WordDesign>> = self.all.iter().map(|(row, _)| row.design.word.clone()).collect();
        for (n, (row, gathered)) in self.all.iter_mut().enumerate() {
            let Some(word) = &mut row.design.word else { continue };
            let template = Template::open(&gathered.template)?;
            let others: Vec<&WordDesign> =
                designs.iter().enumerate().filter(|(i, _)| *i != n).filter_map(|(_, d)| d.as_ref()).collect();
            learn(&template, word, &others, true);
            word.without.retain(|p| *p != start);
            let asked = std::mem::take(&mut word.per_file);
            let needed = needed(&template, word).into_iter().map(|n| (n.clone(), n));
            let open = open_blanks(&template, word).into_iter().map(|b| (b.id.clone(), b.name.clone()));
            for (blank, name) in open.chain(needed).collect::<Vec<_>>() {
                let path = start.clone() + &blank;
                let whose = whose(&name);
                let before = word.written.get(&path).cloned();
                let known = mine.get(blank.as_str()).filter(|_| whose != Whose::Letter).map(|t| (*t).to_owned());
                let common = || match whose {
                    // One day for all letters is what someone asked for.
                    Whose::Person if !asked.contains(&blank) => word.written.get(&blank).cloned(),
                    Whose::Office => {
                        let last = usual.get(blank.as_str()).map(|f| f.value.clone());
                        // The number of another programme would be wrong, and nobody would see it.
                        last.or_else(|| word.written.get(&blank).filter(|_| !several || !of_programme(&name)).cloned())
                    }
                    _ => None,
                };
                if let Some(text) = known.or(before).or_else(common) {
                    word.written.insert(path, text);
                }
                word.per_file.push(blank);
            }
            for part in &template.parts {
                let each = word.parts.get(&part.id).map(|p| &p.each);
                if part.part.is_none() && each.is_none_or(|e| *e == Each::Written) {
                    word.per_file.push(part.id.clone());
                }
            }
        }
        for (_, gathered) in &mut self.all {
            gathered.main.1.retain(|r| r["_id"].as_i64() == Some(id));
        }
        Ok(())
    }
}

/// A code or a budget line, which every programme has another of.
fn of_programme(name: &str) -> bool {
    ["कार्यक्रम", "बजेट", "शीर्षक", "program", "budget"].iter().any(|w| name.to_lowercase().contains(w))
}

impl Core {
    fn documents_of(&self, uid: &str) -> Result<Vec<ReportRow>> {
        let mut rows = self.db().reports()?;
        rows.retain(|r| r.form_uid == uid && r.design.split == Split::PerSubmission && ReportInfo::from(r).ready);
        Ok(rows)
    }

    async fn papers(&self, uid: &str, mut progress: impl FnMut(Progress)) -> Result<Papers> {
        let _one = self.working.lock().await;
        let mut all = Vec::new();
        for row in self.documents_of(uid)? {
            let gathered = self.gather(&row, false, &mut progress).await?;
            all.push((row, gathered));
        }
        Ok(Papers { all, facts: self.db().facts(uid, None)? })
    }

    /// One document as it is for one person.
    pub(super) async fn paper_of(&self, uid: &str, report: i64, person: i64) -> Result<(ReportRow, Gathered)> {
        let mut papers = self.papers(uid, |_| {}).await?;
        papers.for_person(person)?;
        papers.all.into_iter().find(|(row, _)| row.id == report).ok_or_else(gone)
    }

    /// Everyone in a form, with how far their documents are.
    pub async fn people(&self, uid: &str, progress: impl FnMut(Progress)) -> Result<People> {
        let papers = self.papers(uid, progress).await?;
        let files = self.db().files_about(uid, None)?;
        tokio::task::spawn_blocking(move || {
            let all = papers.records();
            let for_whom: Vec<HashSet<i64>> =
                papers.all.iter().map(|(row, g)| used(&g.source(row, &no_photos)).into_iter().collect()).collect();
            let mut made: HashMap<(i64, i64), &str> = HashMap::new();
            for f in &files {
                if let (Some(report), Some(about)) = (f.report_id, f.submission)
                    && !made.contains_key(&(about, report))
                    && std::path::Path::new(&f.path).exists()
                {
                    made.insert((about, report), &f.created_at);
                }
            }
            let one = |(r, (who, about)): (&Record, (String, String))| {
                let id = id_of(r);
                let of = |(row, _): &(ReportRow, Gathered)| made.get(&(id, row.id)).copied();
                let stage = |(n, paper): (usize, &(ReportRow, Gathered))| match (of(paper), for_whom[n].contains(&id)) {
                    (Some(_), _) => Stage::Made,
                    (None, true) => Stage::ToMake,
                    (None, false) => Stage::NotFor,
                };
                PersonRow {
                    id,
                    who,
                    about,
                    submitted: r.submitted.clone(),
                    documents: papers.all.iter().enumerate().map(stage).collect(),
                    last_file_at: papers.all.iter().filter_map(of).max().map(str::to_owned),
                }
            };
            let listed = papers.listed(&all);
            People {
                documents: (papers.all.iter())
                    .map(|(r, _)| DocumentName { report: r.id, name: r.name.clone(), word: r.design.word.is_some() })
                    .collect(),
                people: all.iter().zip(listed).map(one).collect(),
            }
        })
        .await
        .map_err(Error::other)
    }

    /// One person with everything that is asked for their documents.
    pub async fn person(&self, uid: &str, id: i64, progress: impl FnMut(Progress)) -> Result<Person> {
        let mut papers = self.papers(uid, progress).await?;
        let files: Vec<FileInfo> = self.db().files_about(uid, Some(id))?.into_iter().map(FileInfo::from).collect();
        let accepted = self.db().accepted(uid)?;
        if self.db().corrections(uid)?.iter().any(|c| c.submission == id && c.key == LEFT_OUT) {
            return Err(Error::LeftOut);
        }
        tokio::task::spawn_blocking(move || {
            let all = papers.records();
            let at = all.iter().position(|r| id_of(r) == id).ok_or_else(gone)?;
            let (who, about) = papers.listed(&all).swap_remove(at);
            let mut findings: Vec<Finding> = Vec::new();
            for (row, gathered) in &papers.all {
                let found = check(&gathered.source(row, &no_photos)).into_iter();
                let mine = found.filter(|f| f.submission == id && !accepted.contains(&f.mark));
                for f in mine {
                    if !findings.iter().any(|x| x.mark == f.mark) {
                        findings.push(f);
                    }
                }
            }
            let language = papers.language();
            papers.for_person(id)?;
            let start = start_of(id);
            let mut out = Person {
                who,
                about,
                submitted: all[at].submitted.clone(),
                language,
                asks: vec![],
                documents: vec![],
                texts: PersonTexts::default(),
                findings,
                files,
            };
            for (row, gathered) in &papers.all {
                let source = gathered.source(row, &no_photos);
                let there = out.files.iter().any(|f| f.report_id == Some(row.id) && !f.missing);
                let mut document = PersonDocument {
                    report: row.id,
                    name: row.name.clone(),
                    word: row.design.word.is_some(),
                    stage: match (used(&source).is_empty(), there) {
                        (_, true) => Stage::Made,
                        (true, _) => Stage::NotFor,
                        _ => Stage::ToMake,
                    },
                    asks: vec![],
                };
                if let Some(word) = row.design.word.as_ref().filter(|_| !used(&source).is_empty()) {
                    out.take_asks(asks(&source, word)?.0, row.id, &mut document.asks, &start);
                    out.take_texts(word, row.id, &start, &document.asks);
                }
                out.documents.push(document);
            }
            Ok(out)
        })
        .await
        .map_err(Error::other)?
    }

    /// Keeps what was written for a person.
    pub fn save_person(&self, uid: &str, id: i64, texts: &PersonTexts) -> Result<()> {
        let db = self.db();
        let start = start_of(id);
        db.together(|| {
            let facts = texts.written.iter().filter_map(|(path, value)| {
                let name = path.strip_prefix(&start)?.to_owned();
                Some(Fact { submission: id, name, value: value.clone(), written_at: now() })
            });
            keep_facts(&db, uid, facts.collect())?;
            for document in &texts.documents {
                let mut row = db.report(document.report)?;
                let Some(word) = row.design.word.as_mut().filter(|_| row.form_uid == uid) else { continue };
                let before = serde_json::to_string(word)?;
                let own = |path: &str| path.starts_with(&start);
                word.written.retain(|path, _| !own(path));
                word.written
                    .extend(document.written.iter().filter(|(p, _)| own(p)).map(|(p, t)| (p.clone(), t.clone())));
                // The start alone leaves the whole file out of a run for all.
                word.without.retain(|path| *path == start || !own(path));
                word.without.extend(document.without.iter().filter(|p| own(p) && **p != start).cloned());
                word.chosen.retain(|path, _| !own(path));
                word.chosen.extend(document.chosen.iter().filter(|(p, _)| own(p)).map(|(p, c)| (p.clone(), c.clone())));
                if serde_json::to_string(word)? != before {
                    db.update_report(row.id, Column::Design, Some(&serde_json::to_string(&row.design)?))?;
                }
            }
            Ok(())
        })
    }

    /// Makes documents for one person, in a folder with their name.
    pub async fn make_documents(
        &self,
        uid: &str,
        id: i64,
        reports: &[i64],
        mut progress: impl FnMut(Progress) + Send + 'static,
    ) -> Result<RunResult> {
        let mut papers = self.papers(uid, &mut progress).await?;
        let _one = self.working.lock().await;
        self.stopped.store(false, std::sync::atomic::Ordering::Relaxed);
        let (folder, papers) = tokio::task::spawn_blocking(move || {
            let all = papers.records();
            let at = all.iter().position(|r| id_of(r) == id).ok_or_else(gone)?;
            let listed = papers.listed(&all);
            let who = &listed[at].0;
            // Two people with one name must not get each other's papers.
            let folder = match listed.iter().filter(|(name, _)| name == who).count() {
                1 => who.clone(),
                _ => format!("{who} ({id})"),
            };
            papers.for_person(id)?;
            Ok::<_, Error>((safe_file_name(&folder), papers))
        })
        .await
        .map_err(Error::other)??;
        let folder = self.output_folder()?.join("People").join(folder);
        let mut out = RunResult { files: vec![], outcome: Outcome::default(), to_check: 0 };
        let wanted: Vec<(ReportRow, Gathered)> =
            papers.all.into_iter().filter(|(row, _)| reports.contains(&row.id)).collect();
        let total = wanted.len();
        for (n, (row, gathered)) in wanted.into_iter().enumerate() {
            let photos = photos_in(&gathered.source(&row, &no_photos), false)?;
            let name = row.form_name.clone();
            let mut tell = |writing, done, total| {
                progress(Progress { writing, photos: !writing, form_name: name.clone(), done, total })
            };
            match self.fetch_photos(photos, &gathered, |done, total| tell(false, done, total)).await {
                // Their places stay as the template has them, and a warning says so.
                Ok(()) | Err(Error::Offline(_) | Error::NotConnected | Error::BadToken) => {}
                Err(e) => return Err(e),
            }
            tell(true, n, total);
            let kept = self.kept_photos();
            let row = Arc::new(row);
            let (made, folder) = (row.clone(), folder.clone());
            let (paths, outcome, facts) = tokio::task::spawn_blocking(move || {
                let find: FindPhoto = &kept;
                let mut paths: Vec<PathBuf> = Vec::new();
                let source: Source = gathered.source(&made, find);
                let mut outcome = build(&source, |file, _| {
                    std::fs::create_dir_all(&folder)?;
                    paths.push(write_new(&folder, &file.name, file.extension, &file.bytes)?);
                    Ok(true)
                })?;
                if outcome.missing_photos > 0 {
                    outcome.warnings.push(missing_photos(outcome.missing_photos, &made));
                }
                Ok::<_, Error>((paths, outcome, said_in(&gathered.template, &made.design, id)?))
            })
            .await
            .map_err(Error::other)??;
            let db = self.db();
            db.together(|| {
                for path in &paths {
                    let file = db.add_file(&row, &path.to_string_lossy(), 1, Some(id), false, &now())?;
                    out.files.push(db.file(file)?.into());
                }
                keep_facts(&db, uid, facts)
            })?;
            out.outcome.used = out.outcome.used.max(outcome.used);
            out.outcome.total = out.outcome.total.max(outcome.total);
            out.outcome.missing_photos += outcome.missing_photos;
            for warning in outcome.warnings {
                if !out.outcome.warnings.contains(&warning) {
                    out.outcome.warnings.push(warning);
                }
            }
        }
        Ok(out)
    }
}

fn gone() -> Error {
    Error::msg("This submission is not in KoboToolbox any more.")
}

impl Person {
    /// What several documents ask is asked once; what only one needs stays with it.
    fn take_asks(&mut self, asks: Vec<Ask>, report: i64, own: &mut Vec<Ask>, start: &str) {
        for ask in asks {
            let shared = ask.path.starts_with(start) && ask.outside && ask.rows.is_empty() && ask.photos.is_empty();
            let whose = whose(&ask.name);
            if !shared || whose == Whose::Letter {
                own.push(ask);
                continue;
            }
            match self.asks.iter_mut().find(|a| a.ask.path == ask.path) {
                None => self.asks.push(PersonAsk { ask, office: whose == Whose::Office, documents: vec![report] }),
                Some(known) => {
                    known.documents.push(report);
                    known.ask.long |= ask.long;
                    // Its line can only go where all of them have it in a line of its own.
                    known.ask.line &= ask.line;
                    if known.ask.choices.is_empty() {
                        known.ask.choices = ask.choices;
                    }
                }
            }
        }
    }

    fn take_texts(&mut self, word: &WordDesign, report: i64, start: &str, own: &[Ask]) {
        let mut texts = DocumentTexts { report, ..Default::default() };
        for (path, text) in word.written.iter().filter(|(p, _)| p.starts_with(start)) {
            if self.asks.iter().any(|a| a.ask.path == *path) {
                self.texts.written.entry(path.clone()).or_insert_with(|| text.clone());
            } else if own.iter().any(|a| if a.rows.is_empty() { a.path == *path } else { path.starts_with(&a.path) }) {
                texts.written.insert(path.clone(), text.clone());
            }
        }
        texts.without.extend(word.without.iter().filter(|p| p.starts_with(start)).cloned());
        texts.chosen.extend(
            word.chosen.iter().filter(|(p, _)| p.starts_with(start)).map(|(p, chosen)| (p.clone(), chosen.clone())),
        );
        self.texts.documents.push(texts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::suggest_word::is_day;

    #[test]
    fn whose_a_blank_is() {
        use Whose::*;
        let all = [
            ("मिति", Letter),
            ("Date", Letter),
            ("पत्र संख्या", Letter),
            ("चलानी नं.", Letter),
            ("Letter date", Letter),
            ("सम्झौता मिति", Person),
            ("कार्यक्रम सुरु मिति", Person),
            ("कुल लागत", Person),
            ("Agreement date", Person),
            ("कार्यालय प्रमुखको नाम", Office),
            ("आर्थिक वर्ष", Office),
            ("कार्यक्रम कोड", Office),
            ("अनुदान प्रतिशत", Office),
        ];
        for (name, expected) in all {
            assert_eq!(whose(name), expected, "{name}");
        }
        assert!(is_day("सम्झौता मिति") && !is_day("कुल लागत"));
        assert_eq!(split_path("@12|कुल लागत"), Some((12, "कुल लागत")));
        assert!(split_path("कुल लागत").is_none() && split_path("@seeds|x").is_none());
    }
}
