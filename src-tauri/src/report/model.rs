//! What a person sets up once: which answers go where in their Excel file.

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
    Count,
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
    /// 14 पुस 2083
    BsLong,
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

impl Design {
    /// Whether any cell shows a photo, so nothing is downloaded for the others.
    pub fn has_photos(&self) -> bool {
        self.sheets.iter().flat_map(|s| s.cells.values()).any(|c| c.shows_photo())
    }

    /// Every field the design uses, so what a form no longer has can be pointed out.
    pub fn used_keys(&self) -> Vec<&str> {
        let mut keys = Vec::new();
        fn of_parts<'a>(parts: &'a [Part], keys: &mut Vec<&'a str>) {
            for p in parts {
                if let Part::Field { key, format } = p {
                    keys.push(key.as_str());
                    if let Some(area) = &format.area {
                        keys.push(&area.unit_key);
                    }
                }
            }
        }
        of_parts(&self.file_name, &mut keys);
        for sheet in &self.sheets {
            sheet.cells.values().for_each(|c| of_parts(&c.parts, &mut keys));
            if let Some(list) = &sheet.list {
                keys.extend(list.filters.iter().map(|f| f.key.as_str()));
                keys.extend(list.sort.iter().map(|s| s.key.as_str()));
                keys.extend(list.newest_per.as_deref());
                keys.extend(list.group.iter().map(|g| g.by.as_str()));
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
