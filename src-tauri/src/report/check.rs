//! Looks for answers that are probably mistakes, before they are in a file someone sends off.
//! It only points them out: a person decides what is wrong.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use chrono::Datelike;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::build::{Context, Source};
use super::model::{Format, Part};
use super::values::{Record, attachment, parse_date, plain_number, trim_number, write_answer};
use crate::bs_date::to_ascii_digits;
use crate::kobo::form::{Field, FieldKind, FormSchema};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FindingKind {
    Missing,
    Duplicate,
    Number,
    Date,
    /// Corrected in the app, and changed in KoboToolbox afterwards.
    Changed,
}

/// One thing to look at.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Finding {
    /// Stays the same while the answer does, so what someone called fine does not come back.
    pub mark: String,
    pub kind: FindingKind,
    #[ts(type = "number")]
    pub submission: i64,
    /// Whose submission it is, in words.
    pub who: String,
    /// The question; empty when it is about the whole submission.
    pub key: String,
    pub label: String,
    pub answer: String,
    pub why: String,
    /// The answer can be corrected here: a photo cannot, nor a whole submission.
    pub correctable: bool,
}

/// Questions a phone answers by itself.
pub(super) const BY_ITSELF: &[&str] =
    &["start", "end", "today", "deviceid", "username", "phonenumber", "simserial", "subscriberid"];

/// The findings for the submissions a report uses, about the questions it writes.
pub fn check(source: &Source) -> Vec<Finding> {
    let ctx = Context::new(source);
    let all = ctx.records();
    let records = ctx.wanted(&all);
    let name = Names::new(source.schema, &ctx.written(), &records, source.design.language);
    let mut out = Vec::new();
    for (key, formats) in ctx.written() {
        let Some(field) = source.schema.field(key).filter(|f| f.repeat.is_none() && !f.name.starts_with('_')) else {
            continue;
        };
        let one = Question { field, records: &records, name: &name, language: source.design.language };
        // Someone who chose what to write without an answer expects some to be missing.
        if formats.iter().all(|f| f.empty.is_empty()) {
            one.missing(&mut out);
        }
        if formats.iter().any(|f| f.photo) {
            one.lost_photos(&mut out);
        }
        // Land in different units cannot be compared.
        if formats.iter().all(|f| f.area.is_none()) {
            one.odd_numbers(&mut out);
        }
        one.odd_dates(source.today.year(), &mut out);
    }
    // A list that writes only the newest of each person has taken care of it.
    if source.design.choices().iter().all(|c| c.newest_per.is_none()) {
        duplicates(source.schema, &records, &name, source.design.language, &mut out);
    }
    out
}

/// Every answer of a question, over the submissions.
struct Question<'a> {
    field: &'a Field,
    records: &'a [&'a Record],
    name: &'a Names,
    language: usize,
}

impl Question<'_> {
    fn finding(&self, kind: FindingKind, record: &Record, why: String) -> Finding {
        let key = &self.field.key;
        let answer = write_answer(record, key, Some(self.field), &Format::default(), self.language);
        let raw = record.text(key).unwrap_or_default();
        Finding {
            mark: mark(kind, id(record), key, &raw),
            kind,
            submission: id(record),
            who: self.name.of(record),
            key: key.clone(),
            label: label(self.field, self.language),
            answer: answer.into_text(Default::default()),
            why,
            correctable: self.field.kind.correctable(),
        }
    }

    fn missing(&self, out: &mut Vec<Finding>) {
        let answered = self.records.iter().filter(|r| r.get(&self.field.key).is_some()).count();
        // What a form asks only sometimes may be left out; what nearly everyone answered may not.
        let expected = self.field.required || (self.records.len() >= 5 && answered * 5 >= self.records.len() * 4);
        if self.field.conditional || !expected {
            return;
        }
        let why = if self.field.required {
            "The form asks everyone for this."
        } else {
            "Nearly everyone else answered this."
        };
        for r in self.records.iter().filter(|r| r.get(&self.field.key).is_none()) {
            out.push(self.finding(FindingKind::Missing, r, why.into()));
        }
    }

    /// Phones send photos after the answers, and some never do.
    fn lost_photos(&self, out: &mut Vec<Finding>) {
        for r in self.records {
            let Some(name) = r.text(&self.field.key) else { continue };
            if attachment(r, &self.field.key, &name).is_none() {
                let why = "The photo has not arrived in KoboToolbox. It may still be on the phone.";
                out.push(self.finding(FindingKind::Missing, r, why.into()));
            }
        }
    }

    fn odd_numbers(&self, out: &mut Vec<Finding>) {
        if !matches!(self.field.kind, FieldKind::Number | FieldKind::Calculated) {
            return;
        }
        let numbers: Vec<(&Record, f64)> = self
            .records
            .iter()
            .filter_map(|r| Some((*r, plain_number(&to_ascii_digits(&r.text(&self.field.key)?))?)))
            .collect();
        let mut sorted: Vec<f64> = numbers.iter().map(|n| n.1).collect();
        // Too few to say what is usual, or a question that holds words as well.
        let answered = self.records.iter().filter(|r| r.get(&self.field.key).is_some()).count();
        if sorted.len() < 8 || sorted.len() * 10 < answered * 9 {
            return;
        }
        sorted.sort_by(f64::total_cmp);
        let (low, high) = (sorted[sorted.len() / 4], sorted[sorted.len() * 3 / 4]);
        let spread = (high - low) * 3.0;
        let most = if spread > 0.0 { (high + spread).max(high * 3.0) } else { high * 5.0 };
        let negative = sorted.iter().filter(|n| **n < 0.0).count();
        let found: Vec<Finding> = numbers
            .iter()
            .filter_map(|(r, n)| {
                let usual = match low == high {
                    true => format!("Most are {}.", grouped(low)),
                    false => format!("Most are between {} and {}.", grouped(low), grouped(high)),
                };
                let why = if high > 0.0 && *n > most {
                    format!("Much more than the others. {usual}")
                } else if low > 0.0 && *n * 10.0 < low {
                    format!("Much less than the others. {usual}")
                } else if *n < 0.0 && negative * 10 <= sorted.len() {
                    format!("Less than zero. {usual}")
                } else {
                    return None;
                };
                Some(self.finding(FindingKind::Number, r, why))
            })
            .collect();
        // When many are far apart that is how these answers are.
        if found.len() * 10 <= numbers.len() {
            out.extend(found);
        }
    }

    fn odd_dates(&self, this_year: i32, out: &mut Vec<Finding>) {
        if !matches!(self.field.kind, FieldKind::Date | FieldKind::DateTime) {
            return;
        }
        for r in self.records {
            let Some((date, _)) = r.text(&self.field.key).and_then(|t| parse_date(&t)) else { continue };
            let why = match date.year() - this_year {
                // Bikram Sambat is 56 or 57 years ahead.
                40..=60 => "This looks like a Nepali date in the place of an English one.",
                4.. => "This is years from now.",
                ..=-110 => "This is more than a hundred years ago.",
                _ => continue,
            };
            out.push(self.finding(FindingKind::Date, r, why.into()));
        }
    }
}

/// Submissions about the same person or thing, sent twice.
fn duplicates(schema: &FormSchema, records: &[&Record], name: &Names, language: usize, out: &mut Vec<Finding>) {
    let same = |t: String| to_ascii_digits(&t).to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let fields: Vec<&Field> = schema
        .fields
        .iter()
        .filter(|f| f.repeat.is_none() && !f.name.starts_with('_') && !BY_ITSELF.contains(&f.name.as_str()))
        .filter(|f| !matches!(f.kind, FieldKind::Photo | FieldKind::Media | FieldKind::Location | FieldKind::DateTime))
        .collect();
    let answers: Vec<Vec<Option<String>>> =
        fields.iter().map(|f| records.iter().map(|r| r.text(&f.key).map(same)).collect()).collect();

    // How well an answer tells people apart: hardly two have the same phone number, a few have the
    // same name, and half the village has the same ward.
    let different = |f: &usize, percent: usize| {
        if !matches!(fields[*f].kind, FieldKind::Text | FieldKind::Number | FieldKind::Calculated) {
            return false;
        }
        let given: Vec<&String> = answers[*f].iter().flatten().collect();
        let kinds = given.iter().collect::<HashSet<_>>().len();
        let letters: usize = given.iter().map(|a| a.chars().count()).sum();
        given.len() * 2 >= records.len() && kinds * 100 >= given.len() * percent && letters >= given.len() * 4
    };
    let telling: Vec<usize> = (0..fields.len()).filter(|f| different(f, 80)).collect();
    let helping: Vec<usize> = (0..fields.len()).filter(|f| different(f, 30) && !telling.contains(f)).collect();
    let mut pairs: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for &f in &telling {
        let mut by_answer: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, a) in answers[f].iter().enumerate() {
            if let Some(a) = a {
                by_answer.entry(a).or_default().push(i);
            }
        }
        for group in by_answer.values().filter(|g| (2..=8).contains(&g.len())) {
            for (n, &i) in group.iter().enumerate() {
                group[n + 1..].iter().for_each(|&j| pairs.entry((i, j)).or_default().push(f));
            }
        }
    }
    // One match can be a family's phone. Together with a second one it is hardly chance.
    pairs.retain(|&(i, j), fields| {
        fields.extend(helping.iter().filter(|&&f| answers[f][i].is_some() && answers[f][i] == answers[f][j]));
        fields.sort_unstable();
        fields.len() >= 2
    });

    // The very same answers to everything, also where nothing tells people apart.
    let mut whole: HashMap<Vec<&Option<String>>, usize> = HashMap::new();
    let mut twins: HashMap<usize, usize> = HashMap::new();
    for i in 0..records.len() {
        let mine: Vec<&Option<String>> = answers.iter().map(|a| &a[i]).collect();
        if mine.iter().filter(|a| a.is_some()).count() < 2 {
            continue;
        }
        match whole.get(&mine) {
            Some(&first) => {
                twins.insert(i, first);
            }
            None => {
                whole.insert(mine, i);
            }
        }
    }
    // Records come oldest first: point at the later one, and only once.
    let mut told = HashSet::new();
    let both = twins.iter().map(|(&j, &i)| (i, j, None)).chain(pairs.into_iter().map(|((i, j), f)| (i, j, Some(f))));
    let mut found: Vec<(usize, usize, Option<Vec<usize>>)> = both.filter(|(_, j, _)| told.insert(*j)).collect();
    found.sort_by_key(|f| f.1);
    for (i, j, shared) in found {
        let (first, second) = (records[i], records[j]);
        let what = match shared {
            None => "All answers are the same as".to_owned(),
            Some(shared) => {
                let labels: Vec<String> =
                    shared.iter().take(3).map(|&f| format!("“{}”", label(fields[f], language))).collect();
                format!("Same {} as", labels.join(" and "))
            }
        };
        let day = first.submitted.get(..10).unwrap_or_default();
        out.push(Finding {
            mark: mark(FindingKind::Duplicate, id(second), "", &id(first).to_string()),
            kind: FindingKind::Duplicate,
            submission: id(second),
            who: name.of(second),
            key: String::new(),
            label: String::new(),
            answer: String::new(),
            why: format!("{what} {}, sent on {day}.", name.of(first)),
            correctable: false,
        });
    }
}

/// How submissions are called: by the answer that holds a name, else by their number.
pub struct Names(Vec<Field>, usize);

impl Names {
    /// `written`: what the report writes, which people know best.
    pub fn new(schema: &FormSchema, written: &[(&str, Vec<&Format>)], records: &[&Record], language: usize) -> Self {
        let usable = |f: &&Field| {
            f.repeat.is_none()
                && !f.name.starts_with('_')
                && !BY_ITSELF.contains(&f.name.as_str())
                && matches!(f.kind, FieldKind::Text | FieldKind::Calculated)
                && records.iter().filter(|r| is_words(r, &f.key)).count() * 2 >= records.len().max(1)
        };
        let known = || {
            let used = written.iter().filter_map(|(k, _)| schema.field(k));
            used.chain(&schema.fields).filter(usable)
        };
        let named = |f: &&Field| {
            f.name.to_lowercase().contains("name")
                || f.labels.iter().flatten().any(|l| l.contains("नाम") || l.to_lowercase().contains("name"))
        };
        // A programme has a name too, but the same one for many: it tells nobody apart.
        let own = |f: &&Field| {
            let answers: Vec<String> = records.iter().filter_map(|r| r.text(&f.key)).collect();
            let different: HashSet<&String> = answers.iter().collect();
            !f.name.to_lowercase().contains("program") && different.len() * 2 >= answers.len()
        };
        let mut best: Vec<&Field> = known().filter(|f| named(f) && own(f)).collect();
        best.extend(known().find(named).or_else(|| known().next()));
        Self(best.into_iter().cloned().collect(), language)
    }

    /// The first of them that has an answer: a firm, or the person when there is no firm.
    pub fn of(&self, record: &Record) -> String {
        let write =
            |f: &Field| write_answer(record, &f.key, Some(f), &Format::default(), self.1).into_text(Default::default());
        let name = self.0.iter().map(write).find(|n| !n.is_empty());
        name.unwrap_or_else(|| format!("Submission {}", id(record)))
    }
}

fn is_words(record: &Record, key: &str) -> bool {
    record.text(key).is_some_and(|t| t.chars().any(char::is_alphabetic))
}

fn id(record: &Record) -> i64 {
    record.answers.get("_id").and_then(Value::as_i64).unwrap_or_default()
}

pub fn mark(kind: FindingKind, submission: i64, key: &str, answer: &str) -> String {
    let mut hasher = DefaultHasher::new();
    (kind as u8, submission, key, answer).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// As in the page: `applicant_name` reads "Applicant name".
pub fn label(field: &Field, language: usize) -> String {
    let own = field.labels.get(language).and_then(Option::as_ref).or_else(|| field.labels.iter().flatten().next());
    own.cloned().unwrap_or_else(|| {
        let words = field.name.trim_start_matches('_').replace('_', " ");
        let mut letters = words.chars();
        letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
    })
}

/// 1250000 -> 1,250,000
fn grouped(n: f64) -> String {
    let text = trim_number(n);
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), String::new()), |(w, r)| (w, format!(".{r}")));
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |d| ("-", d));
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}{rest}")
}

/// Questions a report writes, each with the ways it writes them, in the order of its cells.
pub(super) fn written_in<'a>(parts: impl Iterator<Item = &'a Part>) -> Vec<(&'a str, Vec<&'a Format>)> {
    let mut out: Vec<(&str, Vec<&Format>)> = Vec::new();
    for part in parts {
        let Part::Field { key, format } = part else { continue };
        match out.iter_mut().find(|(k, _)| k == key) {
            Some((_, formats)) => formats.push(format),
            None => out.push((key, vec![format])),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::values::records;
    use super::*;

    #[test]
    fn submissions_are_named_by_what_tells_them_apart() {
        let question = |name: &str, label: &str| json!({"type": "calculate", "name": name, "label": [label]});
        let survey = [question("program_name", ""), question("office", "कार्यालयको नाम"), question("person", "नाम")];
        let schema = FormSchema::from_content(&json!({"translations": [null], "survey": survey}));
        let row = |id: i64, person: &str| json!({"_id": id, "program_name": "बीउ", "office": "उत्तर", "person": person});
        let name = |rows: &[Value]| {
            let rows = records(&schema, rows);
            let all: Vec<&Record> = rows.iter().collect();
            Names::new(&schema, &[], &all, 0).of(all[0])
        };
        assert_eq!(name(&[row(1, "सीता"), row(2, "राम"), row(3, "हरि")]), "सीता");
        assert_eq!(name(&[row(1, "")]), "उत्तर");
    }
}
