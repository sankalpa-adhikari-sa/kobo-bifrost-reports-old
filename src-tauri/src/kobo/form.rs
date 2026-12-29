//! A Kobo form as the app uses it: a flat list of questions with labels and choices.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FieldKind {
    Text,
    Number,
    /// Worked out by the form; may hold anything.
    Calculated,
    SelectOne,
    SelectMany,
    Date,
    DateTime,
    Time,
    Location,
    Photo,
    Media,
}

impl FieldKind {
    /// Whether someone can type or choose another answer in the app.
    pub fn correctable(self) -> bool {
        !matches!(self, Self::Photo | Self::Media | Self::Location)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Choice {
    pub name: String,
    /// One per language of the form.
    pub labels: Vec<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Field {
    /// Its path in a submission: `applicant/tole`.
    pub key: String,
    pub name: String,
    pub labels: Vec<Option<String>>,
    pub kind: FieldKind,
    /// The groups it is in, outermost first; empty at the top.
    pub groups: Vec<Vec<Option<String>>>,
    /// The repeating group it belongs to, by path.
    pub repeat: Option<String>,
    pub choices: Vec<Choice>,
    /// The form insists on an answer.
    #[serde(default)]
    pub required: bool,
    /// Only asked when something else was answered in a certain way.
    #[serde(default)]
    pub conditional: bool,
    /// A file of the form that holds the choices (`applicants.csv`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(skip)]
    pub choice_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Repeat {
    pub key: String,
    pub labels: Vec<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FormSchema {
    /// Names of the form's languages; a single empty name when it has none.
    pub languages: Vec<String>,
    pub fields: Vec<Field>,
    pub repeats: Vec<Repeat>,
}

/// Facts Kobo adds to every submission.
pub const META: &[(&str, &str, FieldKind)] = &[
    ("_submission_time", "Submitted at", FieldKind::DateTime),
    ("_submitted_by", "Submitted by", FieldKind::Text),
    ("_id", "Submission ID", FieldKind::Number),
    ("_validation_status", "Approval status", FieldKind::Text),
];

impl FormSchema {
    /// Reads `content` of an asset.
    pub fn from_content(content: &Value) -> Self {
        let languages: Vec<String> = match content["translations"].as_array() {
            Some(list) if !list.is_empty() => list.iter().map(|l| l.as_str().unwrap_or_default().to_owned()).collect(),
            _ => vec![String::new()],
        };
        let count = languages.len();
        let mut schema = FormSchema { languages, ..Default::default() };
        let choices = content["choices"].as_array().map(Vec::as_slice).unwrap_or_default();
        let choices_of = |list: &str| -> Vec<Choice> {
            choices
                .iter()
                .filter(|c| c["list_name"].as_str() == Some(list))
                .filter_map(|c| {
                    Some(Choice {
                        name: text_of(&c["name"]).or_else(|| text_of(&c["$autovalue"]))?,
                        labels: labels(&c["label"], count),
                    })
                })
                .collect()
        };

        let mut open: Vec<Open> = Vec::new();
        for row in content["survey"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let raw = row["type"].as_str().unwrap_or_default();
            let (kind, list) = raw.split_once(' ').map_or((raw, None), |(k, l)| (k, Some(l.trim())));
            let list = row["select_from_list_name"].as_str().or(list);
            let name = row["name"].as_str().or_else(|| row["$autoname"].as_str()).unwrap_or_default().to_owned();
            let conditional = row["relevant"].as_str().is_some_and(|r| !r.trim().is_empty())
                || open.last().is_some_and(|o| o.conditional);
            match kind {
                "begin_group" | "begin_repeat" | "begin group" | "begin repeat" | "begin" | "begin_score"
                | "begin_rank" | "begin_kobomatrix" => {
                    let repeats = kind.contains("repeat") || list == Some("repeat");
                    open.push(Open { name, labels: labels(&row["label"], count), repeats, conditional });
                    if repeats {
                        let (key, labels) = (path_of(&open), open.last().map(|o| o.labels.clone()).unwrap_or_default());
                        schema.repeats.push(Repeat { key, labels });
                    }
                    continue;
                }
                "end_group" | "end_repeat" | "end group" | "end repeat" | "end" | "end_score" | "end_rank"
                | "end_kobomatrix" => {
                    open.pop();
                    continue;
                }
                _ => {}
            }
            let kind = match kind {
                "text" | "barcode" | "username" | "deviceid" | "phonenumber" | "hidden" | "acknowledge"
                | "xml-external" => FieldKind::Text,
                "integer" | "decimal" | "range" => FieldKind::Number,
                "calculate" => FieldKind::Calculated,
                "select_one" | "select_one_from_file" | "score__row" | "rank__level" => FieldKind::SelectOne,
                "select_multiple" | "select_multiple_from_file" | "rank" => FieldKind::SelectMany,
                "date" | "today" => FieldKind::Date,
                "datetime" | "dateTime" | "start" | "end_time" => FieldKind::DateTime,
                "time" => FieldKind::Time,
                "geopoint" | "geotrace" | "geoshape" | "start-geopoint" => FieldKind::Location,
                "image" => FieldKind::Photo,
                "audio" | "video" | "file" | "background-audio" => FieldKind::Media,
                // Notes and settings hold no answers.
                _ => continue,
            };
            if name.is_empty() {
                continue;
            }
            let key = match open.is_empty() {
                true => name.clone(),
                false => format!("{}/{name}", path_of(&open)),
            };
            let file = row["file"].as_str().or(list.filter(|l| l.ends_with(".csv") || l.ends_with(".geojson")));
            schema.fields.push(Field {
                repeat: open.iter().rposition(|o| o.repeats).map(|i| path_of(&open[..=i])),
                groups: open.iter().map(|o| o.labels.clone()).filter(|l| l.iter().any(Option::is_some)).collect(),
                labels: labels(&row["label"], count),
                choices: if file.is_none() { list.map(choices_of).unwrap_or_default() } else { vec![] },
                choice_file: file.map(str::to_owned),
                // Some forms have a rule here instead of a yes; that is not always yes.
                required: match &row["required"] {
                    Value::Bool(b) => *b,
                    v => v
                        .as_str()
                        .is_some_and(|t| ["true", "true()", "yes"].contains(&t.trim().to_lowercase().as_str())),
                },
                conditional,
                key,
                name,
                kind,
            });
        }
        schema.fields.extend(META.iter().map(|(key, label, kind)| Field {
            key: (*key).to_owned(),
            name: (*key).to_owned(),
            labels: vec![Some((*label).to_owned()); count],
            kind: *kind,
            groups: vec![],
            repeat: None,
            choices: vec![],
            choice_file: None,
            required: false,
            conditional: false,
        }));
        schema
    }

    /// Fills in choices that live in a CSV file of the form (`name`, `label` and more columns).
    pub fn add_choice_file(&mut self, file: &str, csv_text: &str) {
        let mut reader =
            csv::ReaderBuilder::new().flexible(true).from_reader(csv_text.trim_start_matches('\u{feff}').as_bytes());
        let Ok(headers) = reader.headers().cloned() else { return };
        let column = |name: &str| headers.iter().position(|h| h.trim() == name);
        let Some(name) = column("name") else { return };
        let labels: Vec<Option<usize>> =
            self.languages.iter().map(|l| column(&format!("label::{l}")).or_else(|| column("label"))).collect();
        let choices: Vec<Choice> = reader
            .records()
            .flatten()
            .filter_map(|r| {
                let cell = |i: usize| r.get(i).map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned);
                Some(Choice { name: cell(name)?, labels: labels.iter().map(|l| l.and_then(cell)).collect() })
            })
            .collect();
        for field in self.fields.iter_mut().filter(|f| f.choice_file.as_deref() == Some(file)) {
            field.choices = choices.clone();
        }
    }

    /// Labels can quote another answer (`${lbl_photo}`). With a real submission at hand they can
    /// be read as the person filling the form saw them.
    pub fn resolve_labels(&mut self, sample: Option<&Value>) {
        let sample = sample.and_then(Value::as_object);
        let answer = |name: &str| -> Option<String> {
            let row = sample?;
            row.iter().find(|(k, _)| k.rsplit('/').next() == Some(name)).and_then(|(_, v)| text_of(v))
        };
        let pattern = regex::Regex::new(r"\$\{\s*([^}\s]+)\s*\}").expect("a fixed pattern");
        for field in &mut self.fields {
            for label in field.labels.iter_mut() {
                let Some(text) = label.as_deref().filter(|t| t.contains("${")) else { continue };
                let done = pattern.replace_all(text, |c: &regex::Captures| answer(&c[1]).unwrap_or_default());
                *label = Some(done.trim().to_owned()).filter(|t| !t.is_empty());
            }
        }
    }

    /// Forms ask for photos with a question for any file too, and older saved forms do not know
    /// the difference: the answers tell.
    pub fn find_photos(&mut self, submissions: &[Value]) {
        const ENDINGS: [&str; 5] = [".jpg", ".jpeg", ".png", ".webp", ".gif"];
        for field in self.fields.iter_mut().filter(|f| f.kind == FieldKind::Media && f.repeat.is_none()) {
            let mut names =
                submissions.iter().filter_map(|s| s[&field.key].as_str()).filter(|t| !t.is_empty()).peekable();
            let photo = |t: &str| ENDINGS.iter().any(|e| t.to_lowercase().ends_with(e));
            if names.peek().is_some() && names.all(photo) {
                field.kind = FieldKind::Photo;
            }
        }
    }

    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }
}

/// A group whose end has not come yet.
struct Open {
    name: String,
    labels: Vec<Option<String>>,
    repeats: bool,
    conditional: bool,
}

fn path_of(open: &[Open]) -> String {
    open.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join("/")
}

/// Text of a JSON value that is a plain word or number.
pub fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Labels come as a list, one per language, or as plain text in one-language forms.
fn labels(v: &Value, languages: usize) -> Vec<Option<String>> {
    let clean = |v: &Value| v.as_str().map(clean_label).filter(|s| !s.is_empty());
    let mut out: Vec<Option<String>> = match v {
        Value::Array(list) => list.iter().map(clean).collect(),
        Value::String(_) => vec![clean(v)],
        _ => vec![],
    };
    out.resize(languages, None);
    out
}

/// Takes out what a form uses for looks: `**bold**`, `# headings`, HTML tags.
fn clean_label(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '<' if chars.peek().is_some_and(|n| n.is_ascii_alphabetic() || *n == '/') => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            '*' => {}
            c => out.push(c),
        }
    }
    let out = out.trim().trim_start_matches('#');
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> FormSchema {
        FormSchema::from_content(&json!({
            "translations": ["नेपाली (ne)", "English (en)"],
            "survey": [
                {"type": "start", "name": "start"},
                {"type": "begin_group", "name": "applicant", "label": ["आवेदक", "Applicant"]},
                {"type": "text", "name": "tole", "label": ["**टोल**", null]},
                {"type": "select_one", "select_from_list_name": "yn", "$autoname": "d_photo", "label": ["${lbl_photo}", "Photo"]},
                {"type": "select_one_from_file", "file": "items.csv", "name": "item", "label": ["सामग्री", "Item"]},
                {"type": "note", "name": "n", "label": ["x", "y"]},
                {"type": "begin_repeat", "name": "team", "label": ["टोली", "Team"]},
                {"type": "text", "name": "who", "label": ["नाम", "Name"]},
                {"type": "end_repeat"},
                {"type": "end_group"},
                {"type": "calculate", "name": "lbl_photo"},
            ],
            "choices": [
                {"list_name": "yn", "name": "yes", "label": ["छ", "Yes"]},
                {"list_name": "yn", "$autovalue": "no", "label": ["छैन", "No"]},
                {"list_name": "other", "name": "x", "label": ["x", "x"]},
            ],
        }))
    }

    #[test]
    fn reads_groups_repeats_and_choices() {
        let s = schema();
        let keys: Vec<&str> = s.fields.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(
            keys[..6],
            ["start", "applicant/tole", "applicant/d_photo", "applicant/item", "applicant/team/who", "lbl_photo"]
        );
        assert_eq!(s.fields[1].labels, [Some("टोल".to_owned()), None]);
        assert_eq!(s.fields[2].choices.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["yes", "no"]);
        assert_eq!(s.fields[4].repeat.as_deref(), Some("applicant/team"));
        assert_eq!(s.repeats[0].key, "applicant/team");
        assert!(s.field("_submission_time").is_some());
    }

    #[test]
    fn reads_choices_from_a_file_and_labels_from_an_answer() {
        let mut s = schema();
        s.add_choice_file("items.csv", "\u{feff}name,label,program\npump,पम्प,a\n");
        assert_eq!(s.fields[3].choices[0].labels, [Some("पम्प".to_owned()), Some("पम्प".to_owned())]);
        s.resolve_labels(Some(&json!({"x/lbl_photo": "फोटो छ?"})));
        assert_eq!(s.fields[2].labels[0].as_deref(), Some("फोटो छ?"));
        s = schema();
        s.resolve_labels(None);
        assert_eq!(s.fields[2].labels[0], None);
    }
}
