//! First guesses for a Word template: which answers belong in its blanks, and what its repeated
//! parts are repeated for. What is left open is asked for when a file is made.

use std::collections::{BTreeMap, HashMap};

use super::amounts::{is_amount, names_in};
use super::model::{
    Auto, CellContent, DateStyle, Each, Filter, FilterOp, Format, Part as Piece, PartDesign, Pick, Sort, WordDesign,
    WriteAs,
};
use super::suggest::{alike, has_word, is_serial, similarity, simplified};
use super::values::Record;
use super::writing::Writing;
use crate::docx::{Blank, Part, Template};
use crate::kobo::form::{Field, FieldKind, FormSchema};

/// Only good matches: a wrong word in a letter is worse than one more question.
const SURE: f64 = 0.68;

/// Blanks about the office itself, whatever else their names are like.
const OFFICE: &[&str] =
    &["कर्मचारी", "टोली प्रमुख", "कार्यालय", "आदेश नं", "हस्ताक्षर", "दस्तखत", "staff", "officer", "team leader", "office"];
const START: &[&str] = &["सुरु मिति", "शुरु मिति", "देखि", "start date", "from date", "first day"];
const END: &[&str] = &["अन्तिम मिति", "सम्म", "end date", "to date", "last day"];
const DATE: &[&str] = &["मिति", "date"];
const VISIT: &[&str] = &["अनुगमन", "निरीक्षण", "भ्रमण", "visit"];
const TODAY: &[&str] = &["आजको मिति", "today"];
const MONTH: &[&str] = &["महिना", "month"];
const YEAR: &[&str] = &["आ.व.", "आर्थिक वर्ष", "fiscal year", "financial year"];
const PLACES: &[&str] = &["अनुगमन क्षेत्र", "को क्षेत्र", "monitoring area", "project area", "places"];
const HOW_MANY: &[&str] = &["संख्या", "सङ्ख्या", "number of", "how many", "count"];
const PEOPLE: &[&str] = &[
    "मागकर्ता",
    "आवेदक",
    "निवेदक",
    "लाभग्राही",
    "applicant",
    "farmer",
    "beneficiar",
    "participant",
    "respondent",
    "household",
    "patient",
    "student",
    "client",
    "customer",
    "learner",
    "volunteer",
];
/// What forms call the name of the one they are about, the likeliest first.
const NAMES: &[&str] = &[
    "applicant_name",
    "farmer_name",
    "beneficiary_name",
    "participant_name",
    "respondent_name",
    "household_head_name",
    "head_of_household",
    "patient_name",
    "student_name",
    "member_name",
    "client_name",
    "full_name",
    "name",
    "nom_complet",
    "nom",
    "nombre_completo",
    "nombre",
    "nome_completo",
    "nome",
];
const AREAS: &[&str] = &[
    "village",
    "community",
    "ward",
    "town",
    "city",
    "commune",
    "district",
    "county",
    "province",
    "region",
    "location",
];

const IN_WORDS: &[&str] = &["अक्षरमा", "अक्षरेपी", "अक्षरेपि", "अक्षेरुपी", "शब्दमा", "in words", "In words", "In Words"];
/// What is the same in all letters of a day, next to the office. The rest is asked for each: one
/// more question is better than the same name in every letter.
const COMMON: &[&str] = &[
    "कार्यक्रम",
    "बजेट",
    "शीर्षक",
    "प्रतिशत",
    "दर",
    "निकाय",
    "programme",
    "program",
    "project",
    "budget",
    "percent",
    "rate",
];
/// Next to a day of its own, what a letter has for itself.
const LETTER: &[&str] = &[
    "पत्र संख्या",
    "पत्र सङ्ख्या",
    "पत्र मिति",
    "प.सं",
    "चलानी",
    "च.नं",
    "letter no",
    "letter number",
    "letter date",
    "reference no",
    "reference number",
    "ref no",
    "dispatch",
];
const PALIKA: &[&str] = &["पालिका", "स्थानीय तह", "municipality", "palika"];

struct Finder<'a> {
    schema: &'a FormSchema,
    writing: Writing,
    /// The template is about the time between two days.
    period: bool,
    answered: HashMap<&'a str, f64>,
}

/// `records`: some submissions, to prefer the questions people do answer.
pub fn suggest_word(template: &Template, schema: &FormSchema, records: &[Record], nepal: bool) -> WordDesign {
    let there = |words| template.blanks.iter().any(|b| b.part.is_none() && any(&b.name, words));
    let period = there(START) && there(END);
    let finder = Finder { schema, writing: Writing::of(template, nepal), period, answered: answered(schema, records) };
    let mut out = WordDesign::default();
    for part in &template.parts {
        let each = finder.each(part, template);
        if let Some(design) = each {
            out.parts.insert(part.id.clone(), design);
        }
    }
    // The same name is the same thing in every part that is about the same.
    let mut known: BTreeMap<(String, String), CellContent> = BTreeMap::new();
    let mut open: Vec<(&Blank, (String, String))> = Vec::new();
    for blank in &template.blanks {
        let each = blank.part.as_ref().map(|id| out.parts.get(id).map(|p| &p.each).unwrap_or(&Each::Written));
        // Rows people write themselves have nothing to take an answer from.
        if matches!(each, Some(Each::Written | Each::AsIs)) {
            continue;
        }
        let about = (format!("{each:?}"), blank.name.clone());
        match finder.sum(blank, template).or_else(|| finder.content(blank, each)) {
            Some(content) => {
                known.insert(about, content.clone());
                out.blanks.insert(blank.id.clone(), content);
            }
            None if !blank.picture => open.push((blank, about)),
            None => {}
        }
    }
    for (blank, about) in open {
        if let Some(content) = known.get(&about) {
            out.blanks.insert(blank.id.clone(), content.clone());
        }
    }
    // A report about a time asks which one.
    if let Some(date) = finder.date("").filter(|_| period) {
        let filter = |op| Filter { key: date.key.clone(), op, value: String::new() };
        out.filters = vec![filter(FilterOp::Answered), filter(FilterOp::AtLeast), filter(FilterOp::AtMost)];
        out.sort = vec![Sort { key: date.key.clone(), descending: false }];
    }
    // One that names a single programme asks for that too.
    let of_program =
        |p: &PartDesign| matches!(&p.each, Each::Value { key } if finder.program().is_some_and(|f| f.key == *key));
    if template.blanks.iter().any(|b| b.part.is_none() && is_program(&b.name)) && !out.parts.values().any(of_program) {
        let field = finder.best("कार्यक्रम", |f| f.kind == FieldKind::SelectOne).or_else(|| finder.program());
        out.filters.extend(field.map(|f| Filter { key: f.key.clone(), op: FilterOp::Is, value: String::new() }));
    }
    if one_person(template, &out).is_some() {
        // The day of the letters is the same for all that are made together.
        let own = |b: &&Blank| match whose(&b.name) {
            Whose::Person => true,
            Whose::Letter => !is_day(&b.name),
            Whose::Office => false,
        };
        out.per_file = open_blanks(template, &out).into_iter().filter(own).map(|b| b.id.clone()).collect();
    }
    out
}

/// The blanks a question of the form could still fill, each once: not the ones in parts people
/// write themselves, and not whole passages.
pub fn unfilled<'a>(template: &'a Template, design: &WordDesign) -> Vec<&'a Blank> {
    let filled = |b: &Blank| design.blanks.get(&b.id).is_some_and(|c| !c.parts.is_empty());
    let about_answers = |b: &Blank| {
        let each = b.part.as_ref().map(|id| design.parts.get(id).map_or(&Each::Written, |p| &p.each));
        !matches!(each, Some(Each::Written | Each::AsIs))
    };
    let mut out: Vec<&Blank> = Vec::new();
    for blank in template.blanks.iter().filter(|b| !b.picture && !b.long && !filled(b) && about_answers(b)) {
        if !out.iter().any(|b| b.id == blank.id) {
            out.push(blank);
        }
    }
    out
}

/// A blank with the answers to a question someone chose for it, written as the template writes.
/// None when the question has no answer where the blank is.
pub fn fill_with(writing: &Writing, design: &WordDesign, blank: &Blank, field: &Field) -> Option<CellContent> {
    let each = blank.part.as_ref().and_then(|id| design.parts.get(id)).map(|p| &p.each);
    let here = match (&field.repeat, each) {
        (None, _) => true,
        (Some(repeat), Some(Each::Entry { repeat: here })) => repeat == here,
        _ => false,
    };
    if !here || matches!(field.kind, FieldKind::Photo | FieldKind::Media) {
        return None;
    }
    let one = match each {
        Some(Each::Submission | Each::Entry { .. }) => true,
        // Its own name is one answer, not a list.
        Some(Each::Value { key }) => *key == field.key,
        _ => false,
    };
    let is_date = matches!(field.kind, FieldKind::Date | FieldKind::DateTime);
    let money = field.kind == FieldKind::Number && is_amount(&blank.name);
    let plain = Format {
        date: if is_date { writing.date } else { DateStyle::default() },
        write_as: if money { writing.money } else { WriteAs::Auto },
        ..writing.plain()
    };
    let format = match (one, is_date) {
        (true, _) => plain,
        (false, true) => Format { pick: Pick::Largest, ..plain },
        (false, false) => Format { pick: Pick::All, last_separator: writing.and.clone(), ..plain },
    };
    Some(single(&field.key, format))
}

/// Whose the text of a blank in a letter is, going by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// Of the one the letter is about, in every letter: what was agreed on, and when.
    Person,
    /// Of this one letter: its number, and "Date" with nothing else.
    Letter,
    /// Of the office or the programme: mostly the same as in the letter before.
    Office,
}

pub fn whose(name: &str) -> Whose {
    if any(name, LETTER) {
        return Whose::Letter;
    }
    if is_day(name) {
        let bare = DATE.iter().fold(name.to_lowercase(), |t, w| t.replace(w, " "));
        return if simplified(&bare).is_empty() { Whose::Letter } else { Whose::Person };
    }
    match [OFFICE, YEAR, MONTH, COMMON].iter().any(|words| any(name, words)) {
        true => Whose::Office,
        false => Whose::Person,
    }
}

pub fn is_day(name: &str) -> bool {
    any(name, DATE)
}

/// Blanks of a letter itself, each once, that nothing is set up for.
pub fn open_blanks<'a>(template: &'a Template, design: &WordDesign) -> Vec<&'a Blank> {
    let filled = |b: &Blank| design.blanks.get(&b.id).is_some_and(|c| !c.parts.is_empty());
    let mut out: Vec<&Blank> = Vec::new();
    for blank in template.blanks.iter().filter(|b| b.part.is_none() && !b.picture && !filled(b)) {
        if !out.iter().any(|b| b.id == blank.id) {
            out.push(blank);
        }
    }
    out
}

/// What its sums need and no blank of it is for.
pub fn needed(template: &Template, design: &WordDesign) -> Vec<String> {
    let pieces = design.blanks.values().chain(design.helpers.values()).flat_map(|c| &c.parts);
    let formulas = pieces.filter_map(|p| if let Piece::Sum { formula, .. } = p { Some(formula) } else { None });
    let mut names: Vec<String> = formulas.flat_map(|f| names_in(f)).collect();
    names.retain(|n| !design.helpers.contains_key(n) && !template.blanks.iter().any(|b| b.name == *n || b.id == *n));
    names.sort_unstable();
    names.dedup();
    names
}

/// Takes over from the other letters to the same people how their blanks are filled: the same name
/// is the same thing. `open`: only for the blanks nothing is set up for.
pub fn learn(template: &Template, design: &mut WordDesign, others: &[&WordDesign], open: bool) {
    let blanks: Vec<&Blank> = match open {
        true => open_blanks(template, design),
        false => template.blanks.iter().filter(|b| b.part.is_none() && !b.picture).collect(),
    };
    // What its own tag says counts more.
    for blank in blanks.into_iter().filter(|b| b.sum.is_none() && whose(&b.name) != Whose::Letter) {
        let known = others.iter().find_map(|o| Some((*o, o.blanks.get(&blank.id).filter(|c| !c.parts.is_empty())?)));
        let Some((other, content)) = known else { continue };
        design.blanks.insert(blank.id.clone(), content.clone());
        design.per_file.retain(|p| *p != blank.id);
        bring(template, design, other, content);
    }
}

/// Everything the sums of a letter need goes along with them.
fn bring(template: &Template, design: &mut WordDesign, other: &WordDesign, content: &CellContent) {
    for piece in &content.parts {
        let Piece::Sum { formula, .. } = piece else { continue };
        for name in names_in(formula) {
            if template.blanks.iter().any(|b| b.id == name) || design.helpers.contains_key(&name) {
                continue;
            }
            let from = other.blanks.get(&name).or_else(|| other.helpers.get(&name)).filter(|c| !c.parts.is_empty());
            if let Some(content) = from {
                design.helpers.insert(name, content.clone());
                bring(template, design, other, content);
            } else if other.per_file.contains(&name) && !design.per_file.contains(&name) {
                design.per_file.push(name);
            }
        }
    }
}

/// The questions people are known by.
pub struct KnownBy<'a> {
    pub person: Option<&'a Field>,
    pub firm: Option<&'a Field>,
    pub place: Option<&'a Field>,
    pub programme: Option<&'a Field>,
}

pub fn known_by<'a>(schema: &'a FormSchema, records: &[Record]) -> KnownBy<'a> {
    let finder = Finder { schema, writing: Writing::default(), period: false, answered: answered(schema, records) };
    KnownBy {
        person: finder.person(),
        firm: finder.firm(),
        place: finder.palika().or_else(|| finder.named(AREAS)),
        programme: finder.program().or_else(|| finder.named(&["project_name", "project", "activity"])),
    }
}

/// How many of the submissions have an answer to each question.
fn answered<'a>(schema: &'a FormSchema, records: &[Record]) -> HashMap<&'a str, f64> {
    let share =
        |f: &Field| records.iter().filter(|r| r.get(&f.key).is_some()).count() as f64 / records.len().max(1) as f64;
    schema.fields.iter().map(|f| (f.key.as_str(), if records.is_empty() { 1.0 } else { share(f) })).collect()
}

/// Whom a letter is to, if it is one: a template that names somebody and lists nobody.
pub fn one_person(template: &Template, design: &WordDesign) -> Option<Piece> {
    if design.parts.values().any(|p| !matches!(p.each, Each::Written | Each::AsIs)) {
        return None;
    }
    let names = template.blanks.iter().filter(|b| b.part.is_none() && names_person(b));
    names.filter_map(|b| design.blanks.get(&b.id)?.parts.first()).find(|p| matches!(p, Piece::Field { .. })).cloned()
}

/// `कृषकको नाम`, `applicant`: also without a list around it.
fn names_person(blank: &Blank) -> bool {
    let title = format!("{} {}", blank.name, blank.column);
    let words = ["कृषक", "संस्था", "फर्म", "सहकारी", "समूह", "आवेदक"];
    let words: Vec<&str> = words.iter().chain(PEOPLE.iter().filter(|w| w.is_ascii())).copied().collect();
    let name = any(&blank.name, &["नाम", "name"]) || any(&blank.name, &words);
    !any(&title, OFFICE) && !is_program(&title) && name && (any(&title, &words) || is_plain_name(&blank.name))
}

fn any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| has_word(text, w))
}

fn single(key: &str, format: Format) -> CellContent {
    CellContent { parts: vec![Piece::Field { key: key.into(), format }] }
}

impl<'a> Finder<'a> {
    /// The questions that are not about how the form was filled in.
    fn fields(&self) -> impl Iterator<Item = &'a Field> {
        self.schema
            .fields
            .iter()
            .filter(|f| f.repeat.is_none() && !f.name.starts_with('_') && f.kind != FieldKind::Media)
    }

    fn best(&self, title: &str, wanted: impl Fn(&Field) -> bool) -> Option<&'a Field> {
        let share = |f: &Field| self.answered.get(f.key.as_str()).copied().unwrap_or_default();
        let scored = self.fields().filter(|f| wanted(f)).map(|f| (similarity(title, f), f));
        let scored = scored.map(|(s, f)| (if share(f) == 0.0 { 0.0 } else { s * (0.7 + 0.3 * share(f)) }, f));
        // The first of equals, as the form asks it.
        scored.filter(|(s, _)| *s >= SURE).reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|(_, f)| f)
    }

    fn named(&self, names: &[&str]) -> Option<&'a Field> {
        let there = |f: &&Field| self.answered.get(f.key.as_str()).is_some_and(|s| *s > 0.0);
        names.iter().find_map(|n| self.fields().filter(there).find(|f| f.name.eq_ignore_ascii_case(n)))
    }

    /// The day something happened at the place, else any day someone answered with.
    fn date(&self, title: &str) -> Option<&'a Field> {
        let is_date = |f: &Field| matches!(f.kind, FieldKind::Date | FieldKind::DateTime);
        let own = |f: &&Field| is_date(f) && !["start", "end", "today"].contains(&f.name.as_str());
        let like = if title.is_empty() { None } else { self.best(title, is_date) };
        like.or_else(|| self.named(&["visit_date", "date"])).or_else(|| self.fields().find(own))
    }

    /// The day with the same name. That both are dates says nothing: a visit is no agreement.
    fn day_like(&self, title: &str) -> Option<&'a Field> {
        let bare = |text: &str| simplified(&DATE.iter().fold(text.to_lowercase(), |t, w| t.replace(w, " ")));
        let title = bare(title);
        let mut days = self.fields().filter(|f| f.kind == FieldKind::Date);
        let like = |text: &str| !title.is_empty() && alike(&title, &bare(text)) >= SURE;
        days.find(|f| f.labels.iter().flatten().any(|l| like(l)) || like(&f.name.replace('_', " ")))
    }

    fn program(&self) -> Option<&'a Field> {
        self.named(&["program_name", "programme_name"])
            .or_else(|| self.best("कार्यक्रमको नाम", |f| f.kind != FieldKind::Photo))
    }

    fn items(&self) -> Option<&'a Field> {
        self.best("माग गरिएको सामग्री", |f| f.kind == FieldKind::SelectMany)
    }

    fn person(&self) -> Option<&'a Field> {
        let text = |f: &Field| matches!(f.kind, FieldKind::Text | FieldKind::Calculated | FieldKind::SelectOne);
        // `Name of the client`, whatever the question is called inside the form.
        let labelled = || {
            let says = |l: &str| any(l, &["नाम", "name"]) && any(l, PEOPLE) && !any(l, OFFICE);
            self.fields().find(|f| text(f) && f.labels.iter().flatten().any(|l| says(l)))
        };
        self.named(&NAMES[..2])
            .or_else(|| self.best("आवेदकको नाम", text))
            .or_else(|| self.named(NAMES))
            .or_else(labelled)
    }

    fn firm(&self) -> Option<&'a Field> {
        self.named(&["org_name", "firm_name", "group_name"])
    }

    fn palika(&self) -> Option<&'a Field> {
        // The label a form worked out reads better than its code.
        self.named(&["palika_label", "municipality_label", "palika", "municipality", "local_level", "address"])
    }

    fn photo(&self) -> Option<&'a Field> {
        self.fields().find(|f| f.kind == FieldKind::Photo && !f.name.contains("sign"))
    }

    fn each(&self, part: &Part, template: &Template) -> Option<PartDesign> {
        let blanks: Vec<&Blank> = template.blanks.iter().filter(|b| b.part.as_ref() == Some(&part.id)).collect();
        let title = |b: &Blank| format!("{} {}", b.name, b.column);
        if !part.rows && blanks.iter().any(|b| b.picture) {
            self.photo()?;
            return Some(PartDesign {
                each: Each::Submission,
                at_most: Some(part.copies as u32),
                ..Default::default()
            });
        }
        if part.rows && self.person().is_some() && blanks.iter().any(|b| names_person(b)) {
            return Some(PartDesign { each: Each::Submission, ..Default::default() });
        }
        let value =
            |f: &Field| PartDesign { each: Each::Value { key: f.key.clone() }, most_first: true, at_most: None };
        if blanks.iter().any(|b| is_program(&title(b))) {
            return self.program().map(value);
        }
        // Things people type are not a list of them.
        if blanks.iter().any(|b| any(&title(b), HOW_MANY)) && blanks.iter().any(|b| is_item(&title(b))) {
            return self.items().map(value);
        }
        if part.rows {
            // Unless the form asks for them, one after another.
            let asked = |b: &&Blank| self.repeats().find(|(_, f)| b.name.contains(' ') && says_the_same(&b.name, f));
            let repeat = blanks.iter().find_map(asked)?.0.to_owned();
            return Some(PartDesign { each: Each::Entry { repeat }, ..Default::default() });
        }
        let heading = blanks.iter().find(|b| !b.long && !b.picture && !names_person(b))?;
        self.topic(&heading.name).map(value)
    }

    /// The questions asked once for each entry, with the group they are in.
    fn repeats(&self) -> impl Iterator<Item = (&'a str, &'a Field)> {
        self.schema.fields.iter().filter_map(|f| Some((f.repeat.as_deref()?, f)))
    }

    /// A question asked in the very words of the blank. What the app else leaves to people, it can answer.
    fn asked(&self, name: &str) -> Option<&'a Field> {
        self.fields().find(|f| f.kind != FieldKind::Photo && says_the_same(name, f))
    }

    /// What a heading such as `Name of project 1` is about: a project, a district, a clinic.
    fn topic(&self, name: &str) -> Option<&'a Field> {
        let lower = name.to_lowercase();
        let words = lower.split(|c: char| c.is_whitespace() || c.is_numeric()).filter(|w| !w.is_empty());
        let bare: Vec<&str> = words.filter(|w| !["name", "of", "the", "नाम", "को"].contains(w)).collect();
        let bare = bare.join(" ");
        let bare = bare.strip_suffix("को").unwrap_or(&bare);
        self.best(bare, |f| matches!(f.kind, FieldKind::SelectOne | FieldKind::Text | FieldKind::Calculated))
            .filter(|_| !bare.is_empty())
    }

    /// What the template says to work out, and an amount once more in words.
    fn sum(&self, blank: &Blank, template: &Template) -> Option<CellContent> {
        let written_out = IN_WORDS.iter().find(|w| blank.name.contains(**w));
        let same = written_out.map(|w| blank.name.replacen(w, "", 1).trim().to_owned());
        let same = same.filter(|name| template.blanks.iter().any(|b| b.name == *name && b.part == blank.part));
        let formula = blank.sum.clone().or_else(|| same.map(|name| format!("[{name}]")))?;
        let words = written_out.map(|_| self.writing.words_for(&blank.name));
        let format = Format { write_as: words.unwrap_or(self.writing.money), ..self.writing.plain() };
        Some(CellContent { parts: vec![Piece::Sum { formula, format }] })
    }

    fn content(&self, blank: &Blank, each: Option<&Each>) -> Option<CellContent> {
        let one = matches!(each, Some(Each::Submission | Each::Entry { .. }));
        if blank.picture {
            let photo = self.photo().filter(|_| one)?;
            return Some(single(&photo.key, Format { photo: true, ..Default::default() }));
        }
        let name = blank.name.as_str();
        let title = format!("{name} {}", blank.column);
        let digits = self.writing.digits;
        let auto = |what| {
            Some(CellContent { parts: vec![Piece::Auto { what, format: Format { digits, ..Default::default() } }] })
        };
        // Several answers: every different one, "A, B and C".
        let plain = self.writing.plain();
        let all = Format { pick: Pick::All, last_separator: self.writing.and.clone(), ..plain.clone() };
        let usual = || if one { plain.clone() } else { all.clone() };
        let day = |style, pick| {
            let field = self.date("")?;
            Some(single(&field.key, Format { date: style, digits, pick, ..Default::default() }))
        };
        let style = self.writing.date;

        if blank.long {
            return self.asked(name).map(|f| single(&f.key, usual()));
        }
        if let Some(Each::Entry { repeat }) = each
            && let Some((_, field)) = self.repeats().find(|(r, f)| r == repeat && says_the_same(name, f))
        {
            return Some(single(&field.key, Format { date: style, ..plain }));
        }
        if let Some(Each::Value { key }) = each
            && !is_program(&title)
            && self.topic(name).is_some_and(|f| f.key == *key)
        {
            // Its own name is one answer, not a list.
            return Some(single(key, plain));
        }
        if is_serial(name) || has_word(name, "क्र.सं") {
            return if one { auto(Auto::RowNumber) } else { each.and_then(|_| auto(Auto::InRows)) };
        }
        if any(&title, HOW_MANY) && any(&title, PEOPLE) {
            return auto(Auto::Count);
        }
        if any(&title, OFFICE) {
            return self.asked(name).map(|f| single(&f.key, usual()));
        }
        if any(name, TODAY) {
            return Some(CellContent {
                parts: vec![Piece::Auto {
                    what: Auto::Today,
                    format: Format { date: style, digits, ..Default::default() },
                }],
            });
        }
        if self.period && any(name, START) {
            return day(style, Pick::Smallest);
        }
        if self.period && any(name, END) {
            return day(style, Pick::Largest);
        }
        if any(name, MONTH) {
            return day(self.writing.month, Pick::Largest);
        }
        if any(name, YEAR) {
            let field = self.best("आर्थिक वर्ष", |_| true).or_else(|| self.named(&["fiscal_year", "fy"]));
            // When a financial year begins, the app only knows for Nepal.
            let known = || day(self.writing.year, Pick::Largest).filter(|_| self.writing.year == DateStyle::BsYear);
            return field.map(|f| single(&f.key, usual())).or_else(known);
        }
        if any(name, DATE) {
            // "Date" on its own is the day of the letter, which only its writer knows.
            let field = if any(name, VISIT) { self.date(name) } else { self.day_like(name) };
            let pick = Pick::Largest;
            return field
                .filter(|_| name.split_whitespace().count() > 1)
                .map(|f| single(&f.key, Format { date: style, digits, pick, ..Default::default() }));
        }
        if any(name, PLACES) && !has_word(name, "क्षेत्रफल") {
            return self.palika().map(|f| single(&f.key, all.clone()));
        }
        if is_program(&title) {
            let code = any(name, &["कोड", "code"]);
            let code = if code { self.named(&["program_code", "programme_code", "kra_sa"]) } else { self.program() };
            return code.map(|f| single(&f.key, usual()));
        }
        if names_person(blank) {
            let person = self.person()?;
            let firm =
                self.firm().filter(|_| any(&title, &["फर्म", "संस्था", "सहकारी", "समूह", "firm", "group", "organi"]));
            return Some(match firm {
                Some(firm) => single(&firm.key, Format { otherwise: Some(person.key.clone()), ..usual() }),
                None => single(&person.key, usual()),
            });
        }
        if is_item(&title)
            && let Some(items) = self.items()
        {
            let format = match each {
                // Its own name is one answer, not a list.
                Some(Each::Value { key }) if *key == items.key => Format { digits, ..Default::default() },
                _ => usual(),
            };
            return Some(single(&items.key, format));
        }
        if any(name, &["नाम", "name"])
            && let Some(field) = self.topic(name)
        {
            return Some(single(&field.key, usual()));
        }
        if let Some(both) = self.joined(name, &usual()) {
            return Some(both);
        }
        if any(name, PALIKA)
            && let Some(palika) = self.palika().filter(|f| f.name != "address")
        {
            return Some(single(&palika.key, usual()));
        }
        let wanted = |f: &Field| f.kind != FieldKind::Photo;
        let field = self.best(name, wanted).or_else(|| self.best(&blank.column, wanted))?;
        let money = field.kind == FieldKind::Number && is_amount(name);
        Some(single(&field.key, Format { write_as: if money { self.writing.money } else { WriteAs::Auto }, ..usual() }))
    }

    /// `पालिका–वडा`: two answers with the same sign between them.
    fn joined(&self, name: &str, format: &Format) -> Option<CellContent> {
        let sign = name.chars().find(|c| ['–', '-', '/', ','].contains(c))?;
        let names: Vec<&str> = name.split(sign).collect();
        let place = |n: &str| if any(n, PALIKA) { self.palika() } else { None };
        let fields: Vec<&Field> = names
            .iter()
            .map(|n| place(n).or_else(|| self.best(n.trim(), |f| f.kind != FieldKind::Photo)))
            .collect::<Option<_>>()?;
        // `गाउँ/टोल` can be one question.
        if fields.iter().all(|f| f.key == fields[0].key) {
            return Some(single(&fields[0].key, format.clone()));
        }
        if fields.windows(2).any(|w| w[0].key == w[1].key) {
            return None;
        }
        let between = if name.contains(&format!("{sign} ")) { format!("{sign} ") } else { sign.to_string() };
        let mut parts = Vec::new();
        for f in fields {
            if !parts.is_empty() {
                parts.push(Piece::Text { text: between.clone() });
            }
            parts.push(Piece::Field { key: f.key.clone(), format: format.clone() });
        }
        Some(CellContent { parts })
    }
}

fn is_program(title: &str) -> bool {
    any(title, &["कार्यक्रम", "programme", "program"]) && any(title, &["नाम", "कोड", "name", "code"])
}

/// The label of a question is the name of the blank, but for "write" and small differences in spelling.
fn says_the_same(name: &str, field: &Field) -> bool {
    let bare = |text: &str| simplified(&text.replace("लेख्नुहोस्", " ").replace("Write ", " "));
    let name = bare(name);
    field.labels.iter().flatten().any(|label| alike(&name, &bare(label)) >= 0.93)
}

fn is_plain_name(name: &str) -> bool {
    ["नाम", "नाम थर", "नामथर", "name", "full name"].contains(&name.to_lowercase().as_str())
}

fn is_item(title: &str) -> bool {
    any(title, &["सामग्री", "क्रियाकलाप", "माग विवरण", "माग गरिएको", "माग गरेको", "items", "requested"])
}
