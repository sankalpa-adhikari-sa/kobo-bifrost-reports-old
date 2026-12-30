//! What a person sets up once: which answers go where in their Excel or Word file.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Design {
    pub sheets: Vec<SheetDesign>,
    /// Which of the form's languages to write labels in.
    pub language: usize,
    pub split: Split,
    /// Pattern of the file name, without the ending.
    pub file_name: Vec<Part>,
    /// Other forms whose answers are added to each submission.
    pub links: Vec<Link>,
    /// For a Word file, which has no sheets.
    pub word: Option<WordDesign>,
}

/// What goes into the blanks of a Word template (docx/template.rs finds them). A blank that is not
/// in here is asked for every time a file is made.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct WordDesign {
    pub filters: Vec<Filter>,
    pub sort: Vec<Sort>,
    pub newest_per: Option<String>,
    /// By the blank's id.
    pub blanks: BTreeMap<String, CellContent>,
    /// How other letters work out what the sums here need. By its name, which is no blank of this
    /// template.
    pub helpers: BTreeMap<String, CellContent>,
    /// By the part's id: what the template's repeated parts are repeated for.
    pub parts: BTreeMap<String, PartDesign>,
    /// Blanks outside of parts that are asked for anew for every file, when one run makes several.
    pub per_file: Vec<String>,
    /// What people wrote into the other blanks, kept for the next file. By the blank's id with
    /// what its parts are about in it: `कार्यक्रम@seeds|सुझाव`.
    pub written: BTreeMap<String, String>,
    /// Blanks whose whole line is left out, named like the written ones.
    pub without: Vec<String>,
    /// Of a part with photos: which of its copies someone chose, by the part's name as above.
    pub chosen: BTreeMap<String, Vec<String>>,
}

impl WordDesign {
    /// What someone wrote. Where all files should say the same and nothing is written for them,
    /// what only the file `file` (`@12|`) says counts.
    pub fn said(&self, path: &str, file: &str) -> Option<&str> {
        let get = |path: &str| self.written.get(path).map(|t| t.trim()).filter(|t| !t.is_empty());
        get(path).or_else(|| get(&format!("{file}{path}")))
    }

    pub fn is_left_out(&self, path: &str, file: &str) -> bool {
        let own = format!("{file}{path}");
        self.without
            .iter()
            .any(|p| p == path || *p == own && self.written.get(path).is_none_or(|t| t.trim().is_empty()))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct PartDesign {
    pub each: Each,
    /// For different answers: the one most submissions have comes first.
    pub most_first: bool,
    /// Photos to show when nobody chose any.
    pub at_most: Option<u32>,
}

/// What a part of a Word template is written again for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Each {
    /// People write its rows themselves.
    #[default]
    Written,
    Submission,
    /// Every different answer to a question; every choice when it takes several.
    Value {
        key: String,
    },
    /// Every entry of a repeating group.
    Entry {
        repeat: String,
    },
    /// It stays as the template has it.
    AsIs,
}

/// How many files one run makes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Split {
    #[default]
    OneFile,
    PerSubmission,
    PerValue {
        key: String,
    },
}

/// Answers of another form, found by an answer both forms have.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Link {
    /// Starts the keys of its fields: `l1:applicant/tole`.
    pub id: String,
    pub form_uid: String,
    pub form_name: String,
    pub this_key: String,
    pub other_key: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SheetDesign {
    pub name: String,
    pub list: Option<ListDesign>,
    /// By cell address in the template: `C7`.
    pub cells: BTreeMap<String, CellContent>,
    /// Columns that are not in the file itself. All addresses here count them.
    pub added: Vec<AddedColumn>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AddedColumn {
    /// Its number: 3 is C.
    pub col: u32,
    /// It looks like the column after it instead of the one before.
    pub like_next: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ListDesign {
    /// The row written once per submission.
    pub row: u32,
    /// The last row of old entries, replaced by the new ones.
    pub last_row: u32,
    pub group: Option<GroupDesign>,
    /// Write a row for every entry of this repeating group instead of every submission.
    pub repeat: Option<String>,
    pub filters: Vec<Filter>,
    pub sort: Vec<Sort>,
    /// When several submissions have the same answer here, only the newest is written.
    pub newest_per: Option<String>,
    pub grow_rows: bool,
    /// Leave out the columns whose question nobody in the file was asked.
    pub skip_unasked: bool,
}

/// Entries put together under a heading that repeats.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct GroupDesign {
    pub by: String,
    /// First row of the heading, above the list's row.
    pub head_row: Option<u32>,
    /// Last row of the subtotal, under the list's last row.
    pub foot_row: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Filter {
    pub key: String,
    pub op: FilterOp,
    pub value: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FilterOp {
    #[default]
    Is,
    IsNot,
    Contains,
    AtLeast,
    AtMost,
    Answered,
    NotAnswered,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Sort {
    pub key: String,
    pub descending: bool,
}

/// What a cell holds: pieces of text and answers, one after another.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CellContent {
    pub parts: Vec<Part>,
}

impl CellContent {
    /// A photo needs the cell for itself; next to text only its file name can be written.
    pub fn shows_photo(&self) -> bool {
        matches!(self.parts.as_slice(), [Part::Field { format, .. }] if format.photo)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Part {
    Text {
        text: String,
    },
    Field {
        key: String,
        #[serde(default)]
        format: Format,
    },
    Auto {
        what: Auto,
        #[serde(default)]
        format: Format,
    },
    /// Worked out from other blanks of a Word file: `[total cost] * 50%`.
    Sum {
        formula: String,
        #[serde(default)]
        format: Format,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Auto {
    /// 1, 2, 3… down the whole list.
    RowNumber,
    /// 1, 2, 3… starting again in every group.
    NumberInGroup,
    /// 1, 2, 3… for the groups themselves.
    GroupNumber,
    /// क, ख, ग… for the groups.
    GroupLetter,
    /// A, B, C… for the groups.
    GroupLatin,
    Count,
    /// In a Word file: which rows of its list these submissions are in, "1, 4, 5".
    InRows,
    Today,
}

/// How an answer is written. Everything has a sensible default, so most cells store nothing here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Format {
    pub write_as: WriteAs,
    pub date: DateStyle,
    pub digits: Digits,
    /// For choices: write the code of the form instead of its label.
    pub code: bool,
    /// Text to write in place of an answer, by the answer's code.
    pub replace: BTreeMap<String, String>,
    /// For a question with several answers: look only at whether this one was picked, and write
    /// `replace["yes"]` or `replace["no"]`.
    pub picked: Option<String>,
    /// Between several answers; a comma when not set.
    pub separator: Option<String>,
    /// Between the last two of them, as "and".
    pub last_separator: Option<String>,
    /// Another question to take the answer of, when this one has none.
    pub otherwise: Option<String>,
    /// Written when there is no answer.
    pub empty: String,
    /// In a cell that stands for many submissions: which of their answers to write.
    pub pick: Pick,
    pub decimals: Option<u8>,
    pub area: Option<AreaUnits>,
    /// For photos: put the photo itself in the cell instead of its file name.
    pub photo: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WriteAs {
    #[default]
    Auto,
    Text,
    Number,
    /// 1,49,589.00
    Money,
    /// एक लाख उनन्चास हजार पाँच सय उनान्नब्बे रुपैया
    Words,
    /// 149,589.00
    MoneyThousands,
    /// one hundred forty-nine thousand five hundred eighty-nine
    WordsEnglish,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DateStyle {
    /// A real Excel date, shown as the cell is formatted.
    #[default]
    Excel,
    /// 2026-12-29
    Iso,
    /// 29/12/2026
    DayFirst,
    /// 2083/9/14
    Bs,
    /// 2083/09/14
    BsFull,
    /// 14 पुस 2083
    BsLong,
    /// पुस, 2083
    BsMonth,
    /// The financial year it is in: 2083/084
    BsYear,
    /// 12/29/2026
    MonthFirst,
    /// 29 December 2026
    Long,
    /// December 2026
    Month,
    /// 2026
    Year,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Digits {
    #[default]
    AsIs,
    /// 0-9
    Latin,
    /// ०-९
    Nepali,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Pick {
    #[default]
    Newest,
    Oldest,
    /// Every different answer, once.
    All,
    Smallest,
    Largest,
    Sum,
}

/// Turns land measured in the unit of another answer into one unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AreaUnits {
    /// The question that holds the unit.
    pub unit_key: String,
    pub to: AreaUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AreaUnit {
    Kattha,
    Bigha,
    Dhur,
    Ropani,
    Aana,
    SquareMetre,
    Hectare,
}

/// Which submissions are used, and in which order.
#[derive(Debug, Clone, Copy)]
pub struct Choice<'a> {
    pub filters: &'a [Filter],
    pub sort: &'a [Sort],
    pub newest_per: Option<&'a str>,
}

impl<'a> From<&'a ListDesign> for Choice<'a> {
    fn from(l: &'a ListDesign) -> Self {
        Self { filters: &l.filters, sort: &l.sort, newest_per: l.newest_per.as_deref().filter(|k| !k.is_empty()) }
    }
}

impl<'a> From<&'a WordDesign> for Choice<'a> {
    fn from(w: &'a WordDesign) -> Self {
        Self { filters: &w.filters, sort: &w.sort, newest_per: w.newest_per.as_deref().filter(|k| !k.is_empty()) }
    }
}

impl Design {
    fn contents(&self) -> impl Iterator<Item = &CellContent> {
        let word = self.word.iter().flat_map(|w| w.blanks.values());
        self.sheets.iter().flat_map(|s| s.cells.values()).chain(word)
    }

    /// Whether any cell shows a photo, so nothing is downloaded for the others.
    pub fn has_photos(&self) -> bool {
        self.contents().any(CellContent::shows_photo)
    }

    /// Cells or blanks that get something by themselves.
    pub fn filled(&self) -> usize {
        self.contents().count()
    }

    /// The conditions, orders and "newest only" of its lists.
    pub fn choices(&self) -> Vec<Choice<'_>> {
        let sheets = self.sheets.iter().filter_map(|s| s.list.as_ref()).map(Choice::from);
        sheets.chain(self.word.iter().map(Choice::from)).collect()
    }

    /// Every field the design uses, so what a form no longer has can be pointed out.
    pub fn used_keys(&self) -> Vec<&str> {
        let mut keys = Vec::new();
        fn of_parts<'a>(parts: &'a [Part], keys: &mut Vec<&'a str>) {
            for p in parts {
                if let Part::Field { key, format } = p {
                    keys.push(key.as_str());
                    keys.extend(format.area.iter().map(|a| a.unit_key.as_str()));
                    keys.extend(format.otherwise.as_deref());
                }
            }
        }
        of_parts(&self.file_name, &mut keys);
        let helpers = self.word.iter().flat_map(|w| w.helpers.values());
        self.contents().chain(helpers).for_each(|c| of_parts(&c.parts, &mut keys));
        for list in self.choices() {
            keys.extend(list.filters.iter().map(|f| f.key.as_str()));
            keys.extend(list.sort.iter().map(|s| s.key.as_str()));
            keys.extend(list.newest_per);
        }
        let lists = self.sheets.iter().filter_map(|s| s.list.as_ref());
        keys.extend(lists.filter_map(|l| l.group.as_ref()).map(|g| g.by.as_str()));
        for part in self.word.iter().flat_map(|w| w.parts.values()) {
            if let Each::Value { key } = &part.each {
                keys.push(key);
            }
        }
        if let Split::PerValue { key } = &self.split {
            keys.push(key);
        }
        keys.extend(self.links.iter().map(|l| l.this_key.as_str()));
        keys.retain(|k| !k.is_empty());
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}
