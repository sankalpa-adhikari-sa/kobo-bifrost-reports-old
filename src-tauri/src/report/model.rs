//! What a person sets up once: which answers go where in their Excel or Word file.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::xlsx::Block;
use crate::xlsx::refs::CellRef;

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
    /// For an Excel file: what people write into it themselves.
    pub blanks: SheetBlanks,
}

/// The fields of an Excel file that people write into, `[place]` in its cells. Which cells have
/// one is in their `Part::Blank` (report/blanks.rs finds them).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SheetBlanks {
    /// What stands before and after the name of a field in the file.
    pub marks: (String, String),
    /// By the field's name, so all with the same one say the same. Kept for the next file.
    pub written: BTreeMap<String, String>,
    /// Names of fields that are left empty on purpose.
    pub without: Vec<String>,
}

impl Default for SheetBlanks {
    fn default() -> Self {
        Self { marks: ("[".into(), "]".into()), written: BTreeMap::new(), without: vec![] }
    }
}

impl SheetBlanks {
    /// What goes into the file for a field. None while nobody said it.
    pub fn said(&self, name: &str) -> Option<&str> {
        if self.without.iter().any(|n| n == name) {
            return Some("");
        }
        self.written.get(name).map(|t| t.trim()).filter(|t| !t.is_empty())
    }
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
    /// Which of the submissions around it: those of the file, or of the part it is in.
    pub filters: Vec<Filter>,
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
    /// They stand under each other, each in rows of its own.
    #[serde(alias = "list", deserialize_with = "one_or_more")]
    pub lists: Vec<ListDesign>,
    /// By cell address in the template: `C7`.
    pub cells: BTreeMap<String, CellContent>,
    /// Columns that are not in the file itself. All addresses here count them.
    pub added: Vec<AddedColumn>,
}

/// Up to version 0.1.1 a sheet had one list, or none.
fn one_or_more<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<ListDesign>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Lists {
        More(Vec<ListDesign>),
        One(Box<ListDesign>),
    }
    Ok(match Option::<Lists>::deserialize(from)? {
        None => vec![],
        Some(Lists::One(list)) => vec![*list],
        Some(Lists::More(lists)) => lists,
    })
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
    /// The row written once per submission. In a list that grows to the right: its first row.
    pub row: u32,
    /// The last row of old entries, replaced by the new ones. To the right: the last row it has.
    pub last_row: u32,
    /// It grows to the right: every submission gets a column instead of a row.
    pub across: Option<Across>,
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

/// The columns of a list that grows to the right. 3 is C.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Across {
    /// The column written once per submission.
    pub col: u32,
    /// The last column of old entries, replaced by the new ones.
    pub last_col: u32,
    /// With groups: the first column of what stands before each of them, left of the list's column.
    pub head_col: Option<u32>,
    /// The last column of what stands after each of them, such as a subtotal.
    pub foot_col: Option<u32>,
}

/// Entries put together under a heading that repeats.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct GroupDesign {
    pub by: String,
    /// First row of the heading, above the list's row. A list to the right has columns for it.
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
    /// Outside of the lists of a sheet with several: the row of the one it is about. Without it, or
    /// when that list is gone, it is about all of them together.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub of_list: Option<u32>,
}

impl CellContent {
    pub fn of(parts: Vec<Part>) -> Self {
        Self { parts, of_list: None }
    }

    /// A photo needs the cell for itself; next to text only its file name can be written.
    pub fn shows_photo(&self) -> bool {
        matches!(self.parts.as_slice(), [Part::Field { format, .. }] if format.photo)
    }

    /// Whether it says something about submissions, and not the same whichever there are.
    fn is_about_submissions(&self) -> bool {
        self.parts.iter().any(|p| match p {
            Part::Field { .. } | Part::Sum { .. } => true,
            Part::Auto { what, .. } => *what != Auto::Today,
            Part::Text { .. } | Part::Blank { .. } => false,
        })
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
    /// A field of an Excel file: what `SheetBlanks::written` has for this name.
    Blank {
        name: String,
        /// The field that stood here before it was given the text of this one, for people to know.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        was: Option<String>,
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

impl SheetDesign {
    /// Its lists from top to bottom. No two have a row in common, so the first row is what one is
    /// known by.
    pub fn in_order(&self) -> Vec<&ListDesign> {
        let mut lists: Vec<&ListDesign> = self.lists.iter().collect();
        lists.sort_by_key(|l| l.row);
        lists
    }

    /// Whether it matters to it which submissions there are. A cover page with a place and a date
    /// takes them as they come.
    pub fn is_about_submissions(&self) -> bool {
        !self.lists.is_empty() || self.cells.values().any(CellContent::is_about_submissions)
    }
}

/// What a cell of the template is to a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Outside,
    /// Written for every entry. With its column, or its row in a list that grows to the right.
    Entry(u32),
    /// In the heading or the subtotal of a group.
    Group,
    /// An old entry.
    Old,
}

impl ListDesign {
    /// Its rows in the template, with the heading and the subtotal of its groups; its columns when it
    /// grows to the right.
    pub fn block(&self) -> Block {
        let group = self.group.as_ref().filter(|g| !g.by.is_empty());
        match &self.across {
            None => Block {
                head: group.and_then(|g| g.head_row),
                row: self.row,
                last: self.last_row.max(self.row),
                foot: group.and_then(|g| g.foot_row),
            },
            Some(across) => Block {
                head: across.head_col.filter(|_| group.is_some()),
                row: across.col,
                last: across.last_col.max(across.col),
                foot: across.foot_col.filter(|_| group.is_some()),
            },
        }
    }

    /// The first and last row it has.
    pub fn rows(&self) -> (u32, u32) {
        let block = self.block();
        if self.across.is_some() { (self.row, self.last_row.max(self.row)) } else { (block.start(), block.end()) }
    }

    pub fn spot(&self, at: CellRef) -> Spot {
        let block = self.block();
        let (first, last) = self.rows();
        let (along, key) = if self.across.is_some() { (at.col, at.row) } else { (at.row, at.col) };
        if !(first..=last).contains(&at.row) || !(block.start()..=block.end()).contains(&along) {
            Spot::Outside
        } else if along == block.row {
            Spot::Entry(key)
        } else if (block.row..=block.last).contains(&along) {
            Spot::Old
        } else {
            Spot::Group
        }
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

    /// The names of the fields people write into an Excel file, each once, as they come in it.
    pub fn blank_names(&self) -> Vec<&str> {
        let mut cells: Vec<_> =
            self.sheets.iter().enumerate().flat_map(|(i, s)| s.cells.iter().map(move |c| (i, c))).collect();
        cells.sort_by_key(|(sheet, (address, _))| (*sheet, CellRef::parse(address).map(|at| (at.row, at.col))));
        let mut names: Vec<&str> = Vec::new();
        for part in cells.into_iter().flat_map(|(_, (_, c))| &c.parts).chain(&self.file_name) {
            if let Part::Blank { name, .. } = part
                && !names.contains(&name.as_str())
            {
                names.push(name);
            }
        }
        names
    }

    /// The conditions, orders and "newest only" of its lists.
    pub fn choices(&self) -> Vec<Choice<'_>> {
        let sheets = self.sheets.iter().flat_map(|s| &s.lists).map(Choice::from);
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
        let lists = self.sheets.iter().flat_map(|s| &s.lists);
        keys.extend(lists.filter_map(|l| l.group.as_ref()).map(|g| g.by.as_str()));
        for part in self.word.iter().flat_map(|w| w.parts.values()) {
            keys.extend(part.filters.iter().map(|f| f.key.as_str()));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_setup_from_before_there_were_several_lists() {
        let rows = |json: &str| {
            let sheet: SheetDesign = serde_json::from_str(json).unwrap();
            assert!(sheet.lists.iter().all(|l| l.across.is_none()));
            sheet.lists.iter().map(|l| (l.row, l.last_row)).collect::<Vec<_>>()
        };
        assert_eq!(rows(r#"{"name": "a", "list": {"row": 7, "lastRow": 9}, "cells": {}}"#), [(7, 9)]);
        assert!(rows(r#"{"name": "a", "list": null}"#).is_empty() && rows(r#"{"name": "a"}"#).is_empty());
        let two = SheetDesign {
            lists: [7, 14].map(|row| ListDesign { row, last_row: row, ..Default::default() }).into(),
            ..Default::default()
        };
        assert_eq!(rows(&serde_json::to_string(&two).unwrap()), [(7, 7), (14, 14)]);
    }

    #[test]
    fn knows_what_a_cell_is_to_a_list() {
        let spots = |list: &ListDesign, cells: &[&str]| {
            cells.iter().map(|c| list.spot(CellRef::parse(c).unwrap())).collect::<Vec<_>>()
        };
        let group = Some(GroupDesign { by: "x".into(), head_row: Some(5), foot_row: None });
        let down = ListDesign { row: 6, last_row: 7, group: group.clone(), ..Default::default() };
        assert_eq!(
            spots(&down, &["C4", "C5", "C6", "C7", "C8"]),
            [Spot::Outside, Spot::Group, Spot::Entry(3), Spot::Old, Spot::Outside]
        );
        let across = Across { col: 3, last_col: 4, head_col: None, foot_col: Some(5) };
        let right = ListDesign { row: 6, last_row: 9, group, across: Some(across), ..Default::default() };
        assert_eq!(
            spots(&right, &["B6", "C5", "C6", "C9", "C10", "D9", "E6", "F6"]),
            [
                Spot::Outside,
                Spot::Outside,
                Spot::Entry(6),
                Spot::Entry(9),
                Spot::Outside,
                Spot::Old,
                Spot::Group,
                Spot::Outside
            ]
        );
        assert_eq!((down.rows(), right.rows()), ((5, 7), (6, 9)));
    }
}
