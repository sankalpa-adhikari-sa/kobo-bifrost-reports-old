//! What submissions say, in words short enough to write a passage from. What tells who and where
//! somebody is beyond their name stays out of it.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;

use super::build::{Context, entries_of};
use super::check::{BY_ITSELF, label};
use super::model::{Format, Pick};
use super::suggest::has_word;
use super::values::{Record, compare, trim_number, write_answer};
use super::writing::Writing;
use crate::bs_date::to_ascii_digits;
use crate::kobo::form::{Field, FieldKind};

/// Up to so many submissions are told one by one, more of them together.
const FEW: usize = 3;
/// Different answers of a question that are still worth counting one by one.
const KINDS: usize = 15;
/// Of long answers: letters of one, and of all together.
const LONG_ANSWER: usize = 700;
const ALL_LONG: usize = 30_000;
/// Digits of a number that is no amount and no size, but somebody's phone or paper.
const LONG_NUMBER: usize = 9;

/// Questions about these are left out. A list cannot know every language, so numbers and
/// addresses are also taken out of the answers themselves.
const PRIVATE: &[&str] = &[
    "phone",
    "mobile",
    "contact",
    "email",
    "citizenship",
    "passport",
    "national id",
    "id number",
    "id no",
    "account",
    "signature",
    "téléphone",
    "téléfono",
    "teléfono",
    "telefone",
    "telefono",
    "telephone",
    "celular",
    "correo",
    "courriel",
    "cédula",
    "cedula",
    "dni",
    "nin",
    "iban",
    "هاتف",
    "جوال",
    "هوية",
    "फोन",
    "मोबाइल",
    "मोबाईल",
    "सम्पर्क",
    "इमेल",
    "नागरिकता",
    "राहदानी",
    "राष्ट्रिय परिचयपत्र",
    "प्यान",
    "पान नं",
    "लेखा नं",
    "खाता",
    "हस्ताक्षर",
    "दस्तखत",
];

#[derive(Debug, Default, PartialEq)]
pub struct Facts {
    pub text: String,
    /// Long answers that are in it, and all there are.
    pub read: usize,
    pub all: usize,
}

/// Eight digits or more in a row, or nine with spaces and dashes between them; and email addresses.
static NUMBERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[+(]?\d(?:[ ()/-]{0,2}\d){7,}|\S+@\S+\.\w+").unwrap());
static DAY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{4}[-/]\d{1,2}[-/]\d{1,2}|\d{1,2}[-/]\d{1,2}[-/]\d{4})\b").unwrap());

/// A text without what reaches or identifies somebody: numbers of phones, papers and accounts.
fn without_numbers(text: &str) -> String {
    let hidden = |m: &regex::Captures| {
        let found = &m[0];
        let digits = found.chars().filter(|c| c.is_numeric()).count();
        let plain = found.chars().all(char::is_numeric);
        if DAY.is_match(found) || (digits < 9 && !plain && !found.contains(['@', '+'])) {
            found.to_owned()
        } else {
            "…".into()
        }
    };
    NUMBERS.replace_all(text, hidden).into_owned()
}

/// Whether an answer is nobody's business but the office's.
pub fn is_private(field: &Field) -> bool {
    let name = field.name.to_lowercase().replace('_', " ");
    let said = |text: &str| {
        PRIVATE.iter().any(|w| has_word(text, w))
            || text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == "pan")
    };
    said(&name) || field.labels.iter().flatten().any(|l| said(l))
}

/// The questions worth telling, with their keys and as they are told.
struct Teller<'a> {
    fields: Vec<(String, &'a Field)>,
    language: usize,
    format: Format,
}

pub(super) fn facts(ctx: &Context, records: &[Record], writing: &Writing) -> Facts {
    let source = ctx.source;
    let own = source.schema.fields.iter().map(|f| (f.key.clone(), f));
    let linked = source.design.links.iter().zip(source.linked);
    let linked = linked.flat_map(|(link, (schema, _))| {
        schema.fields.iter().filter(|f| f.repeat.is_none()).map(|f| (format!("{}:{}", link.id, f.key), f))
    });
    let told = |f: &Field| {
        !f.name.starts_with('_')
            && !BY_ITSELF.contains(&f.name.as_str())
            && !matches!(f.kind, FieldKind::Photo | FieldKind::Media | FieldKind::Location)
            && !is_private(f)
    };
    let teller = Teller {
        fields: own.chain(linked).filter(|(_, f)| told(f)).collect(),
        language: source.design.language,
        format: Format { date: writing.date, pick: Pick::All, ..writing.plain() },
    };
    if records.len() <= FEW { teller.each(records) } else { teller.together(records) }
}

impl Teller<'_> {
    fn say(&self, record: &Record, key: &str, field: &Field) -> String {
        let text = write_answer(record, key, Some(field), &self.format, self.language).into_text(self.format.digits);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let digits = text.chars().filter(|c| c.is_numeric()).count();
        match field.kind {
            FieldKind::Date | FieldKind::DateTime => text,
            FieldKind::Number if digits < LONG_NUMBER => text,
            _ if text.contains('.') && to_ascii_digits(&text).parse::<f64>().is_ok() => text,
            _ => without_numbers(&text),
        }
    }

    fn each(&self, records: &[Record]) -> Facts {
        let mut out = Facts::default();
        for (n, record) in records.iter().enumerate() {
            if records.len() > 1 {
                let _ = writeln!(out.text, "Submission {}", n + 1);
            }
            for (key, field) in self.fields.iter().filter(|(_, f)| f.repeat.is_none()) {
                self.line(&mut out.text, "", record, key, field);
            }
            let mut repeats: Vec<&String> = self.fields.iter().filter_map(|(_, f)| f.repeat.as_ref()).collect();
            repeats.dedup();
            for repeat in repeats {
                for (n, entry) in entries_of(record, repeat).iter().enumerate() {
                    let _ = writeln!(out.text, "- Entry {}", n + 1);
                    for (key, field) in self.fields.iter().filter(|(_, f)| f.repeat.as_ref() == Some(repeat)) {
                        self.line(&mut out.text, "  ", entry, key, field);
                    }
                }
            }
        }
        out
    }

    fn line(&self, out: &mut String, before: &str, record: &Record, key: &str, field: &Field) {
        let said = self.say(record, key, field);
        if !said.is_empty() {
            let _ = writeln!(out, "{before}{}: {said}", label(field, self.language));
        }
    }

    fn together(&self, records: &[Record]) -> Facts {
        let mut out = Facts::default();
        let _ = writeln!(out.text, "Submissions: {}", self.format.digits.write(records.len().to_string()));
        let mut left = ALL_LONG;
        for (key, field) in self.fields.iter().filter(|(_, f)| f.repeat.is_none()) {
            // Newest first, for what does not fit.
            let answered: Vec<&Record> = records.iter().rev().filter(|r| r.text(key).is_some()).collect();
            if answered.is_empty() {
                continue;
            }
            let title = label(field, self.language);
            let said = match field.kind {
                FieldKind::Number => self.numbers(&answered, key),
                FieldKind::Date | FieldKind::DateTime => self.days(&answered, key, field),
                _ => self.counts(&answered, key, field),
            };
            if let Some(said) = said {
                let _ = writeln!(out.text, "{title}: {said}");
                continue;
            }
            let texts: Vec<String> = answered.iter().map(|r| self.say(r, key, field)).collect();
            // Names and codes that are all different say nothing about the whole.
            let long = texts.iter().filter(|t| t.chars().count() > 30).count();
            if long * 3 < texts.len() {
                continue;
            }
            let _ = writeln!(out.text, "{title}:");
            for text in &texts {
                let short: String = text.chars().take(LONG_ANSWER.min(left)).collect();
                out.all += 1;
                if short.chars().count() < text.chars().count().min(LONG_ANSWER) {
                    left = 0;
                    continue;
                }
                left -= short.chars().count();
                out.read += 1;
                let _ = writeln!(out.text, "- {short}");
            }
        }
        out
    }

    fn numbers(&self, answered: &[&Record], key: &str) -> Option<String> {
        let read = |r: &&Record| to_ascii_digits(&r.text(key)?).parse::<f64>().ok();
        let all: Vec<f64> = answered.iter().filter_map(read).collect();
        if all.iter().all(|n| n.fract() == 0.0 && n.abs() >= 10f64.powi(LONG_NUMBER as i32 - 1)) {
            return None;
        }
        let (sum, count) = (all.iter().sum::<f64>(), all.len());
        let least = all.iter().copied().reduce(f64::min)?;
        let most = all.iter().copied().reduce(f64::max)?;
        let n = |n: f64| self.format.digits.write(trim_number((n * 100.0).round() / 100.0));
        Some(format!(
            "together {}, on average {}, from {} to {} ({} answers)",
            n(sum),
            n(sum / count as f64),
            n(least),
            n(most),
            n(count as f64)
        ))
    }

    fn days(&self, answered: &[&Record], key: &str, field: &Field) -> Option<String> {
        let mut all: Vec<&&Record> = answered.iter().collect();
        all.sort_by(|a, b| compare(a.text(key).as_deref(), b.text(key).as_deref()));
        let (first, last) = (self.say(all.first()?, key, field), self.say(all.last()?, key, field));
        Some(if first == last { first } else { format!("from {first} to {last}") })
    }

    /// How many said what, when there are few different answers.
    fn counts(&self, answered: &[&Record], key: &str, field: &Field) -> Option<String> {
        let mut count: HashMap<String, usize> = HashMap::new();
        for record in answered {
            let codes = record.text(key).unwrap_or_default();
            let several = field.kind == FieldKind::SelectMany;
            let codes: Vec<&str> = if several { codes.split_whitespace().collect() } else { vec![&codes] };
            for code in codes {
                *count.entry(code.to_owned()).or_default() += 1;
            }
        }
        let is_choice = matches!(field.kind, FieldKind::SelectOne | FieldKind::SelectMany);
        let repeats = count.len() * 2 <= answered.len();
        if !(is_choice || count.len() <= KINDS && repeats) {
            return None;
        }
        let mut count: Vec<(String, usize)> = count.into_iter().collect();
        count.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let more = count.len().saturating_sub(KINDS);
        let mut said: Vec<String> = Vec::new();
        for (code, n) in count.into_iter().take(KINDS) {
            let mut one = Record::default();
            one.answers.insert(key.to_owned(), code.into());
            said.push(format!("{} {}", self.say(&one, key, field), self.format.digits.write(n.to_string())));
        }
        if more > 0 {
            said.push(format!("and {more} others"));
        }
        Some(format!("{} ({} answers)", said.join(", "), self.format.digits.write(answered.len().to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_numbers_of_people_in_any_language() {
        for (said, left) in [
            ("piga 0712 345 678 jioni", "piga … jioni"),
            ("+254 (712) 345-678", "…"),
            ("९८४१२३४५६७ मा", "… मा"),
            ("write to a.b@example.org", "write to …"),
            ("12-34-56-78901", "…"),
        ] {
            assert_eq!(without_numbers(said), left);
        }
        for same in ["visited on 2026-12-29 at 10", "29/12/2026", "1,250,000 for 45 of 120 people", "2 km, 1500 m"] {
            assert_eq!(without_numbers(same), same);
        }
    }
}
