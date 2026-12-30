//! From an answer in a submission to what is written in a cell.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime};
use serde_json::{Map, Value};

use super::amounts::{in_english, in_words, money, money_in_thousands};
use super::model::{AreaUnit, DateStyle, Digits, Format, WriteAs};
use crate::bs_date::{BsDate, to_ascii_digits, to_nepali_digits};
use crate::kobo::form::{Field, FieldKind, FormSchema, text_of};
use crate::photo::Photo;
use crate::xlsx::{CellOut, CellValue};

/// One row to write: a submission, or an entry of a repeating group with its submission's answers.
#[derive(Debug, Clone, Default)]
pub struct Record {
    pub answers: Map<String, Value>,
    pub submitted: String,
}

impl Record {
    pub fn of(submission: &Value) -> Self {
        let mut answers = submission.as_object().cloned().unwrap_or_default();
        // {"uid": "validation_status_approved", "label": "Approved"}
        if let Some(label) = answers.get("_validation_status").and_then(|s| s.get("label")).cloned() {
            answers.insert("_validation_status".into(), label);
        } else {
            answers.remove("_validation_status");
        }
        let submitted = answers.get("_submission_time").and_then(Value::as_str).unwrap_or_default().to_owned();
        Self { answers, submitted }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.answers.get(key).filter(|v| !v.is_null() && v.as_str() != Some(""))
    }

    pub fn text(&self, key: &str) -> Option<String> {
        self.get(key).and_then(text_of).map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
    }
}

/// The submissions of a form, with every answer under the path its question has now.
pub fn records(schema: &FormSchema, submissions: &[Value]) -> Vec<Record> {
    let moved = moved_questions(schema, submissions);
    let mut records: Vec<Record> = submissions.iter().map(Record::of).collect();
    if !moved.is_empty() {
        records.iter_mut().for_each(|r| move_answers(&mut r.answers, &moved));
    }
    records
}

/// Questions moved to another group after some submissions were sent: their old path and the one
/// they have now. Kobo leaves out what was not answered, so another question of the same name must
/// not be taken for a moved one: an old path that is in one submission together with the new one
/// was a question of its own.
fn moved_questions(schema: &FormSchema, submissions: &[Value]) -> HashMap<String, String> {
    let known: HashSet<&str> =
        schema.fields.iter().map(|f| f.key.as_str()).chain(schema.repeats.iter().map(|r| r.key.as_str())).collect();
    let mut moved: HashMap<&str, Option<&str>> = HashMap::new();
    let mut levels = Vec::new();
    submissions.iter().filter_map(Value::as_object).for_each(|s| add_levels(s, None, &mut levels));
    for (answers, repeat) in &levels {
        for old in answers.keys().filter(|k| !k.starts_with('_') && !known.contains(k.as_str())) {
            moved.entry(old).or_insert_with(|| {
                let name = old.rsplit('/').next()?;
                let mut now = schema.fields.iter().filter(|f| f.name == name && f.repeat.as_deref() == *repeat);
                now.next().filter(|_| now.next().is_none()).map(|f| f.key.as_str())
            });
        }
    }
    moved.retain(|old, now| {
        now.is_some_and(|now| {
            !levels.iter().any(|(answers, _)| answers.contains_key(*old) && answers.contains_key(now))
        })
    });
    moved.into_iter().filter_map(|(old, now)| Some((old.to_owned(), now?.to_owned()))).collect()
}

/// A submission and all entries of its repeating groups, each with the path of its group.
fn add_levels<'a>(
    answers: &'a Map<String, Value>,
    repeat: Option<&'a str>,
    levels: &mut Vec<(&'a Map<String, Value>, Option<&'a str>)>,
) {
    levels.push((answers, repeat));
    for (key, value) in answers.iter().filter(|(k, _)| !k.starts_with('_')) {
        for entry in value.as_array().into_iter().flatten().filter_map(Value::as_object) {
            add_levels(entry, Some(key), levels);
        }
    }
}

fn move_answers(answers: &mut Map<String, Value>, moved: &HashMap<String, String>) {
    let old: Vec<String> = answers.keys().filter(|k| moved.contains_key(*k)).cloned().collect();
    for key in old {
        if let Some(answer) = answers.remove(&key) {
            answers.entry(moved[&key].clone()).or_insert(answer);
        }
    }
    for (_, value) in answers.iter_mut().filter(|(k, _)| !k.starts_with('_')) {
        for entry in value.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            move_answers(entry, moved);
        }
    }
}

/// `l1:applicant/tole` -> (`Some("l1")`, `applicant/tole`)
pub fn split_link(key: &str) -> (Option<&str>, &str) {
    match key.split_once(':') {
        Some((link, path)) => (Some(link), path),
        None => (None, key),
    }
}

/// An answer ready to write, before it is joined with other pieces of a cell.
#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    Nothing,
    Text(String),
    Number(f64),
    Date(NaiveDateTime, bool),
    Photos(Vec<Photo>),
}

impl Written {
    pub fn into_cell(self, digits: Digits) -> CellOut {
        let nepali_digits = digits == Digits::Nepali;
        let value = match self {
            Written::Nothing => CellValue::Empty,
            Written::Text(t) if t.is_empty() => CellValue::Empty,
            Written::Text(t) => CellValue::Text(t),
            Written::Number(n) => CellValue::Number(n),
            Written::Date(d, with_time) => CellValue::Date { serial: excel_serial(d), with_time },
            Written::Photos(p) => CellValue::Photos(p),
        };
        CellOut { value, nepali_digits }
    }

    /// As a piece of a longer text.
    pub fn into_text(self, digits: Digits) -> String {
        match self {
            Written::Nothing => String::new(),
            Written::Text(t) => t,
            Written::Number(n) => digits.write(trim_number(n)),
            Written::Date(d, true) => digits.write(d.format("%Y-%m-%d %H:%M").to_string()),
            Written::Date(d, false) => digits.write(d.format("%Y-%m-%d").to_string()),
            Written::Photos(p) => p.into_iter().map(|p| p.name).collect::<Vec<_>>().join(", "),
        }
    }
}

impl Digits {
    pub fn write(self, text: String) -> String {
        match self {
            Digits::AsIs => text,
            Digits::Latin => to_ascii_digits(&text),
            Digits::Nepali => to_nepali_digits(&text),
        }
    }
}

/// Several answers in one text.
pub fn together(mut texts: Vec<String>, format: &Format) -> String {
    let between = format.separator.as_deref().unwrap_or(", ");
    let last = texts.pop().unwrap_or_default();
    if texts.is_empty() {
        return last;
    }
    format!("{}{}{last}", texts.join(between), format.last_separator.as_deref().unwrap_or(between))
}

/// Amounts of money are written out only once everything is added up.
pub fn as_amount(written: Written, format: &Format) -> Written {
    match (format.write_as, written) {
        (WriteAs::Money, Written::Number(n)) => Written::Text(format.digits.write(money(n))),
        (WriteAs::MoneyThousands, Written::Number(n)) => Written::Text(format.digits.write(money_in_thousands(n))),
        (WriteAs::Words, Written::Number(n)) => Written::Text(in_words(n)),
        (WriteAs::WordsEnglish, Written::Number(n)) => Written::Text(in_english(n)),
        (_, written) => written,
    }
}

/// How one answer of one record is written.
pub fn write_answer(record: &Record, key: &str, field: Option<&Field>, format: &Format, language: usize) -> Written {
    let empty = || match format.empty.is_empty() {
        true => Written::Nothing,
        false => Written::Text(format.empty.clone()),
    };
    let Some(value) = record.get(key) else {
        // "Not picked" is an answer when the question was skipped only if someone says so.
        return empty();
    };
    if let Value::Array(entries) = value {
        return Written::Text(format!("{}", entries.len()));
    }
    let Some(raw) = text_of(value).map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()) else { return empty() };
    let kind = field.map_or(FieldKind::Calculated, |f| f.kind);

    if let Some(area) = &format.area {
        let unit = record.text(&area.unit_key).and_then(|u| area_unit(&u));
        return match (raw.parse::<f64>().ok(), unit) {
            (Some(n), Some(from)) => {
                Written::Number(rounded(n * from / square_metres(area.to), format.decimals.unwrap_or(2)))
            }
            _ => empty(),
        };
    }

    match kind {
        FieldKind::SelectOne | FieldKind::SelectMany => {
            let label = |code: &str| -> String {
                if let Some(text) = format.replace.get(code) {
                    return text.clone();
                }
                let choice = field.and_then(|f| f.choices.iter().find(|c| c.name == code));
                match choice {
                    Some(c) if !format.code => {
                        let l = c
                            .labels
                            .get(language)
                            .and_then(Option::as_ref)
                            .or_else(|| c.labels.iter().flatten().next());
                        l.cloned().unwrap_or_else(|| code.to_owned())
                    }
                    _ => code.to_owned(),
                }
            };
            if kind == FieldKind::SelectOne {
                return number_or_text(label(&raw), format, format.replace.contains_key(&raw));
            }
            let codes: Vec<&str> = raw.split_whitespace().collect();
            if let Some(wanted) = &format.picked {
                let (code, tick) = if codes.contains(&wanted.as_str()) { ("yes", "✓") } else { ("no", "") };
                let text = format.replace.get(code).cloned().unwrap_or_else(|| tick.to_owned());
                return if text.is_empty() { Written::Nothing } else { Written::Text(text) };
            }
            let texts: Vec<String> = codes.into_iter().map(label).filter(|t| !t.is_empty()).collect();
            Written::Text(format.digits.write(together(texts, format)))
        }
        FieldKind::Date | FieldKind::DateTime => match parse_date(&raw) {
            Some((date, with_time)) => write_date(date, with_time && kind == FieldKind::DateTime, format),
            None => Written::Text(raw),
        },
        FieldKind::Time => Written::Text(format.digits.write(raw.chars().take(5).collect())),
        FieldKind::Location => {
            // "28.05 81.61 150 5" -> "28.05, 81.61"
            let point: Vec<&str> = raw.split_whitespace().take(2).collect();
            Written::Text(if raw.contains(';') { raw.clone() } else { format.digits.write(point.join(", ")) })
        }
        FieldKind::Photo | FieldKind::Media => match attachment(record, key, &raw).filter(|_| format.photo) {
            Some(photo) => Written::Photos(vec![photo]),
            None => Written::Text(raw),
        },
        _ => {
            if let Some(text) = format.replace.get(&raw) {
                return number_or_text(text.clone(), format, true);
            }
            // A form can only copy a date from another form as text.
            if format.date != DateStyle::Excel
                && let Some((date, _)) = parse_date(&raw)
            {
                return write_date(date, false, format);
            }
            number_or_text(raw, format, false)
        }
    }
}

/// The picture an answer names, out of the files that came with its submission (or with the one
/// of a linked form). Nothing when it never arrived at the server.
pub fn attachment(record: &Record, key: &str, name: &str) -> Option<Photo> {
    let path = split_link(key).1;
    let files = || {
        record
            .answers
            .iter()
            .filter(|(k, _)| split_link(k).1 == "_attachments")
            .filter_map(|(_, v)| v.as_array())
            .flatten()
            .filter(|a| a["mimetype"].as_str().is_some_and(|m| m.starts_with("image/")) && a["is_deleted"] != true)
            .filter(|a| {
                let file = a["media_file_basename"].as_str().or_else(|| a["filename"].as_str()?.rsplit('/').next());
                file == Some(name)
            })
    };
    // `member[2]/photo` for an entry of a repeating group.
    let asked = |a: &&Value| {
        let xpath = a["question_xpath"].as_str().unwrap_or_default();
        let plain: Vec<&str> = xpath.split('/').map(|s| s.split('[').next().unwrap_or(s)).collect();
        plain.join("/") == path
    };
    // A question may have been moved to another group since.
    let file = files().find(asked).or_else(|| files().next())?;
    photo_of(file, name)
}

fn photo_of(file: &Value, name: &str) -> Option<Photo> {
    let url = file["download_url"].as_str()?.to_owned();
    let id = file["uid"].as_str().map(str::to_owned).or_else(|| file["id"].as_i64().map(|i| i.to_string()));
    Some(Photo {
        id: id.unwrap_or_else(|| url.split('?').next().unwrap_or(&url).to_owned()),
        name: name.to_owned(),
        url,
        smaller: file["download_large_url"].as_str().map(str::to_owned),
    })
}

/// A photo that came with a submission, by its id.
pub fn find_photo(submission: &Value, id: &str) -> Option<Photo> {
    let files = submission["_attachments"].as_array()?;
    files.iter().filter_map(|f| photo_of(f, "")).find(|p| p.id == id)
}

/// Puts corrected answers in the place of the ones Kobo has: (submission, question, answer), an
/// empty answer for none.
pub fn correct(schema: &FormSchema, submissions: &mut [Value], corrections: &[(i64, &str, &str)]) {
    if corrections.is_empty() {
        return;
    }
    let moved = moved_questions(schema, submissions);
    let mut by_submission: HashMap<i64, Vec<(&str, &str)>> = HashMap::new();
    for (id, key, value) in corrections {
        by_submission.entry(*id).or_default().push((key, value));
    }
    for submission in submissions {
        let Some(mine) = submission["_id"].as_i64().and_then(|id| by_submission.get(&id)) else { continue };
        let Some(answers) = submission.as_object_mut() else { continue };
        for (key, value) in mine {
            // Under the path it was sent with, so it still counts as a moved question.
            let old =
                moved.iter().find(|(old, now)| now == key && answers.contains_key(*old)).map(|(old, _)| old.as_str());
            let place = if answers.contains_key(*key) { key } else { old.unwrap_or(key) };
            if value.is_empty() {
                answers.remove(place);
            } else {
                answers.insert(place.to_owned(), Value::String((*value).to_owned()));
            }
        }
    }
}

pub fn write_date(date: NaiveDateTime, with_time: bool, format: &Format) -> Written {
    let bs = |write: &dyn Fn(BsDate) -> String| match BsDate::from_ad(date.date()) {
        Some(d) => write(d),
        None => date.format("%Y-%m-%d").to_string(),
    };
    let text = match format.date {
        DateStyle::Excel if format.write_as == WriteAs::Text => date.format("%Y-%m-%d").to_string(),
        DateStyle::Excel => return Written::Date(date, with_time),
        DateStyle::Iso => date.format("%Y-%m-%d").to_string(),
        DateStyle::DayFirst => date.format("%d/%m/%Y").to_string(),
        DateStyle::MonthFirst => date.format("%m/%d/%Y").to_string(),
        DateStyle::Long => date.format("%-d %B %Y").to_string(),
        DateStyle::Month => date.format("%B %Y").to_string(),
        DateStyle::Year => date.format("%Y").to_string(),
        DateStyle::Bs => bs(&|d| format!("{}/{}/{}", d.year, d.month, d.day)),
        DateStyle::BsFull => bs(&|d| format!("{}/{:02}/{:02}", d.year, d.month, d.day)),
        DateStyle::BsLong => bs(&|d| format!("{} {} {}", d.day, d.month_name(), d.year)),
        DateStyle::BsMonth => bs(&|d| format!("{}, {}", d.month_name(), d.year)),
        // It begins with Saun, the fourth month.
        DateStyle::BsYear => bs(&|d| {
            let first = if d.month >= 4 { d.year } else { d.year - 1 };
            format!("{first}/{:03}", (first + 1) % 1000)
        }),
    };
    Written::Text(format.digits.write(text))
}

/// Kobo sends numbers as text. What is plainly a number is written as one, so Excel can add it
/// up; codes that only look like numbers (021…, long IDs) stay text.
fn number_or_text(text: String, format: &Format, chosen: bool) -> Written {
    let number = match format.write_as {
        WriteAs::Text => None,
        // An amount is a number until it is written, so amounts can be added up.
        WriteAs::Auto if chosen => None,
        WriteAs::Auto => plain_number(&text),
        _ => to_ascii_digits(&text).replace(',', "").trim().parse::<f64>().ok(),
    };
    match number.filter(|n| n.is_finite()) {
        Some(n) => Written::Number(format.decimals.map_or(n, |d| rounded(n, d))),
        None => Written::Text(format.digits.write(text)),
    }
}

/// What someone typed for a cell. As in Excel, what is plainly a number is one.
pub fn typed(text: &str) -> Written {
    number_or_text(text.to_owned(), &Format::default(), false)
}

pub fn plain_number(text: &str) -> Option<f64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    // Excel shows a whole number of up to 11 digits in full.
    let plain = all_digits(whole)
        && all_digits(fraction)
        && whole.len() <= 11
        && fraction.len() <= 15
        && (whole == "0" || !whole.starts_with('0'));
    plain.then(|| text.parse().ok()).flatten()
}

pub fn rounded(n: f64, decimals: u8) -> f64 {
    let p = 10f64.powi(decimals.min(10) as i32);
    (n * p).round() / p
}

pub fn trim_number(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e15 {
        return format!("{n:.0}");
    }
    let text = format!("{n:.10}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A date or a moment, in the ways Kobo writes them. Moments with an offset keep their own
/// clock time: a visit at 10:30 in Nepal reads 10:30.
pub fn parse_date(text: &str) -> Option<(NaiveDateTime, bool)> {
    if let Ok(d) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return Some((d.and_time(NaiveTime::MIN), false));
    }
    if let Ok(d) = DateTime::parse_from_rfc3339(text) {
        return Some((d.naive_local(), true));
    }
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").ok().map(|d| (d, true))
}

fn excel_epoch() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(1899, 12, 30).unwrap_or_default().and_time(NaiveTime::MIN)
}

fn excel_serial(d: NaiveDateTime) -> f64 {
    let since = d - excel_epoch();
    let days = since.num_days();
    let seconds = (since - chrono::Duration::days(days)).num_seconds();
    days as f64 + seconds as f64 / 86_400.0
}

pub fn excel_date_text(serial: f64) -> String {
    if !(0.0..3_000_000.0).contains(&serial) {
        return trim_number(serial);
    }
    let date = excel_epoch() + chrono::Duration::seconds((serial * 86_400.0).round() as i64);
    date.format(if serial.fract() == 0.0 { "%Y-%m-%d" } else { "%Y-%m-%d %H:%M" }).to_string()
}

fn square_metres(unit: AreaUnit) -> f64 {
    match unit {
        AreaUnit::Kattha => 338.63,
        AreaUnit::Bigha => 338.63 * 20.0,
        AreaUnit::Dhur => 338.63 / 20.0,
        AreaUnit::Ropani => 508.72,
        AreaUnit::Aana => 508.72 / 16.0,
        AreaUnit::SquareMetre => 1.0,
        AreaUnit::Hectare => 10_000.0,
    }
}

/// The size of a unit named by a form's code or label, in square metres.
fn area_unit(text: &str) -> Option<f64> {
    let t = text.trim().to_lowercase();
    let unit = match t.as_str() {
        "kattha" | "katha" | "कट्ठा" => AreaUnit::Kattha,
        "bigha" | "बिघा" | "विघा" => AreaUnit::Bigha,
        "dhur" | "धुर" => AreaUnit::Dhur,
        "ropani" | "रोपनी" => AreaUnit::Ropani,
        "aana" | "ana" | "आना" => AreaUnit::Aana,
        "sqm" | "m2" | "sq_m" | "square_metre" | "square_meter" | "वर्ग मिटर" => AreaUnit::SquareMetre,
        "ha" | "hectare" | "हेक्टर" => AreaUnit::Hectare,
        _ => return None,
    };
    Some(square_metres(unit))
}

/// Order of two answers: numbers by size (in Nepali digits too), the rest as text, no answer last.
pub fn compare(a: Option<&str>, b: Option<&str>) -> Ordering {
    let number = |s: &str| to_ascii_digits(s).trim().parse::<f64>().ok().filter(|n| n.is_finite());
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, _) => Ordering::Greater,
        (_, None) => Ordering::Less,
        (Some(a), Some(b)) => match (number(a), number(b)) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            _ => a.cmp(b),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kobo::form::{Choice, Repeat};
    use crate::report::model::{AreaUnits, Pick};
    use serde_json::json;

    fn field(kind: FieldKind, choices: &[(&str, &str)]) -> Field {
        Field {
            key: "g/q".into(),
            name: "q".into(),
            labels: vec![None],
            kind,
            groups: vec![],
            repeat: None,
            choices: choices
                .iter()
                .map(|(n, l)| Choice { name: (*n).into(), labels: vec![Some((*l).into())] })
                .collect(),
            choice_file: None,
            required: false,
            conditional: false,
        }
    }

    fn write(kind: FieldKind, answer: Value, format: Format) -> Written {
        let f = field(kind, &[("yes", "छ"), ("no", "छैन"), ("pump", "पम्प")]);
        write_answer(&Record::of(&json!({ "g/q": answer, "unit": "bigha" })), "g/q", Some(&f), &format, 0)
    }

    #[test]
    fn numbers_stay_numbers_and_codes_stay_text() {
        let auto = |s: &str| write(FieldKind::Calculated, json!(s), Format::default());
        assert_eq!(auto("12.5"), Written::Number(12.5));
        assert_eq!(auto("9848024673"), Written::Number(9848024673.0));
        for text in ["021345", "123456789012", "1e5", "दर्ता-५", "NaN", "inf", "5.", "९८४८"] {
            assert_eq!(auto(text), Written::Text(text.into()));
        }
        let number = Format { write_as: WriteAs::Number, ..Default::default() };
        assert_eq!(write(FieldKind::Text, json!("१,२५०"), number), Written::Number(1250.0));
    }

    #[test]
    fn choices_use_labels_replacements_and_ticks() {
        assert_eq!(write(FieldKind::SelectOne, json!("yes"), Format::default()), Written::Text("छ".into()));
        let ticks =
            Format { replace: [("yes".into(), "Ö".into()), ("no".into(), "´".into())].into(), ..Default::default() };
        assert_eq!(write(FieldKind::SelectOne, json!("no"), ticks.clone()), Written::Text("´".into()));
        assert_eq!(
            write(FieldKind::SelectMany, json!("pump yes other"), Format::default()),
            Written::Text("पम्प, छ, other".into())
        );
        let picked = Format { picked: Some("pump".into()), ..ticks };
        assert_eq!(write(FieldKind::SelectMany, json!("yes pump"), picked.clone()), Written::Text("Ö".into()));
        assert_eq!(write(FieldKind::SelectMany, json!("yes"), picked), Written::Text("´".into()));
    }

    #[test]
    fn dates_in_both_calendars() {
        let style = |date, digits| Format { date, digits, ..Default::default() };
        let w = |f| write(FieldKind::Date, json!("2026-12-29"), f);
        assert_eq!(w(style(DateStyle::Bs, Digits::Nepali)), Written::Text("२०८३/९/१४".into()));
        assert_eq!(w(style(DateStyle::BsLong, Digits::AsIs)), Written::Text("14 पुस 2083".into()));
        assert_eq!(w(style(DateStyle::DayFirst, Digits::AsIs)), Written::Text("29/12/2026".into()));
        assert_eq!(w(style(DateStyle::MonthFirst, Digits::AsIs)), Written::Text("12/29/2026".into()));
        assert_eq!(w(style(DateStyle::Long, Digits::AsIs)), Written::Text("29 December 2026".into()));
        assert_eq!(w(style(DateStyle::Month, Digits::AsIs)), Written::Text("December 2026".into()));
        let CellValue::Date { serial, with_time } = w(Format::default()).into_cell(Digits::AsIs).value else {
            panic!()
        };
        assert_eq!((serial, with_time), (46385.0, false));
        assert_eq!(excel_date_text(46385.0), "2026-12-29");
        let at = write(FieldKind::DateTime, json!("2026-12-29T10:30:00.000+05:45"), Format::default());
        assert_eq!(at.into_text(Digits::AsIs), "2026-12-29 10:30");
    }

    #[test]
    fn land_in_one_unit() {
        let f =
            Format { area: Some(AreaUnits { unit_key: "unit".into(), to: AreaUnit::Kattha }), ..Default::default() };
        assert_eq!(write(FieldKind::Number, json!("1.5"), f), Written::Number(30.0));
    }

    #[test]
    fn no_answer() {
        let dash = Format { empty: "-".into(), pick: Pick::Newest, ..Default::default() };
        assert_eq!(write(FieldKind::Text, json!(""), dash), Written::Text("-".into()));
        assert_eq!(write(FieldKind::Text, Value::Null, Format::default()), Written::Nothing);
    }

    fn form(questions: &[(&str, Option<&str>)]) -> FormSchema {
        let fields = questions.iter().map(|(key, repeat)| Field {
            key: (*key).into(),
            name: key.rsplit('/').next().unwrap().into(),
            repeat: repeat.map(Into::into),
            ..field(FieldKind::Text, &[])
        });
        let repeats = questions.iter().filter_map(|q| q.1).map(|r| Repeat { key: r.into(), labels: vec![] });
        FormSchema { languages: vec![], fields: fields.collect(), repeats: repeats.collect() }
    }

    #[test]
    fn finds_a_question_that_moved() {
        let schema = form(&[("applicant/tole", None), ("member", None), ("member/about/age", Some("member"))]);
        let sent = [json!({ "tole": "क", "member": [{"member/age": "9"}] }), json!({ "applicant/tole": "ख" })];
        let found = records(&schema, &sent);
        assert_eq!(found[0].text("applicant/tole").as_deref(), Some("क"));
        assert_eq!(found[1].text("applicant/tole").as_deref(), Some("ख"));
        assert_eq!(found[0].answers["member"], json!([{"member/about/age": "9"}]));
    }

    #[test]
    fn never_takes_the_answer_of_another_question() {
        let schema = form(&[("applicant/phone", None), ("witness/phone", None), ("age", None), ("m/age", Some("m"))]);
        // What was not answered is not in a submission.
        let sent = [json!({ "witness/phone": "98", "age": "50", "m": [{"m/name": "x"}] })];
        let found = &records(&schema, &sent)[0];
        assert_eq!((found.text("applicant/phone"), found.text("m/age")), (None, None));
        assert_eq!(found.answers["m"], json!([{"m/name": "x"}]));

        // The witness was taken out of the form; one submission shows that it was not the applicant.
        let schema = form(&[("applicant/phone", None)]);
        let sent = [json!({ "witness/phone": "98" }), json!({ "witness/phone": "97", "applicant/phone": "96" })];
        assert_eq!(records(&schema, &sent)[0].text("applicant/phone"), None);
    }

    #[test]
    fn sorts_numbers_in_any_digits() {
        let mut v = vec![Some("१०"), None, Some("9"), Some("क"), Some("2")];
        v.sort_by(|a, b| compare(*a, *b));
        assert_eq!(v, [Some("2"), Some("9"), Some("१०"), Some("क"), None]);
    }
}
