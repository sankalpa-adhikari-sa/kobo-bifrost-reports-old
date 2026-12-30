//! Finds the fields in the cells of an Excel file that people write into each time, such as
//! "Place: [place]". Most files have them in square brackets; others in marks of their own.

use std::collections::{BTreeSet, HashSet};

use super::model::{CellContent, Design, Part, SheetDesign, Spot};
use super::suggest::{Layout, find_layouts, is_heading};
use crate::xlsx::refs::{CellRef, cell_name};
use crate::xlsx::view::{RowView, SheetView};

/// What stands before and after the name of a field.
pub type Marks = (String, String);

/// Marks to look for in a new file, the likeliest first. Not `( )`: too many headings have those.
const USUAL: [(&str, &str); 5] = [("[", "]"), ("{{", "}}"), ("{", "}"), ("«", "»"), ("<", ">")];
/// Longer than this it is a remark, not a name.
const LONGEST: usize = 200;

/// The name between two marks, without extra spaces. None for a box to tick or a number.
fn name_of(text: &str, marks: &Marks) -> Option<String> {
    // "<18 and >60" compares and "5 % of 6 %" counts; neither names anything.
    if (marks.0 == "<" || marks.0 == marks.1) && text.trim() != text {
        return None;
    }
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (name.chars().any(char::is_alphabetic) && name.chars().count() <= LONGEST).then_some(name)
}

/// The text of a cell as pieces, when there is a field in it.
pub fn pieces(text: &str, marks: &Marks) -> Option<Vec<Part>> {
    let (open, close) = (marks.0.as_str(), marks.1.as_str());
    if open.is_empty() || close.is_empty() {
        return None;
    }
    let mut parts: Vec<Part> = Vec::new();
    // Up to where the text is in `parts`, and up to where it was looked through.
    let (mut done, mut at) = (0, 0);
    while let Some(first) = text[at..].find(open).map(|i| at + i) {
        let inside = first + open.len();
        let Some(end) = text[inside..].find(close).map(|i| inside + i) else { break };
        // The innermost of several: "[see [place]".
        let start = if open == close { first } else { text[first..end].rfind(open).map_or(first, |i| first + i) };
        match text.get(start + open.len()..end).and_then(|t| name_of(t, marks)) {
            Some(name) => {
                if start > done {
                    parts.push(Part::Text { text: text[done..start].to_owned() });
                }
                parts.push(Part::Blank { name, was: None });
                done = end + close.len();
                at = done;
            }
            // Where both marks are the same, this one may begin the next field.
            None => at = if open == close { end } else { end + close.len() },
        }
    }
    if parts.is_empty() {
        return None;
    }
    if done < text.len() {
        parts.push(Part::Text { text: text[done..].to_owned() });
    }
    Some(parts)
}

fn names(row: &RowView, marks: &Marks) -> BTreeSet<String> {
    let parts = row.cells.iter().filter(|c| !c.formula).filter_map(|c| pieces(&c.text, marks)).flatten();
    parts.filter_map(|p| if let Part::Blank { name, .. } = p { Some(name) } else { None }).collect()
}

/// Whether the rows under some headings are there to show what goes into a list, "[name]" in the
/// column of the names, and are no form to fill in with something else in every row.
fn shows_a_list(view: &SheetView, layout: &Layout, marks: &Marks) -> bool {
    let row = |r: u32| view.rows.iter().find(|x| x.row == r);
    // "Place | [place]" is a line of a form; a heading has a unit after its words: "Land [ha]".
    let asks = |r: &RowView| {
        let begins = |c| matches!(pieces(c, marks).as_deref(), Some([Part::Blank { .. }, ..]));
        r.cells.iter().any(|c| !c.formula && begins(c.text.trim()))
    };
    if !row(layout.header.0).is_some_and(|r| is_heading(view, r) && !asks(r)) {
        return false;
    }
    let first = row(layout.row).map(|r| names(r, marks)).unwrap_or_default();
    (layout.row + 1..=layout.last_row).filter_map(row).all(|r| names(r, marks).is_subset(&first))
}

/// The cells of a sheet with fields that are asked for once, whatever the design has in them. Not
/// those of a list, whose entries get answers, nor its headings, which have units in brackets.
fn places(view: &SheetView, design: Option<&SheetDesign>, marks: &Marks) -> Vec<(CellRef, Vec<Part>)> {
    if view.hidden {
        return vec![];
    }
    let lists = design.map(|d| d.lists.as_slice()).unwrap_or_default();
    let filled = |t: &Layout| {
        lists.iter().any(|l| l.across.is_none() && l.row > t.header.1 && l.row <= t.last_row.max(t.row) + 1)
    };
    let tables: Vec<Layout> =
        find_layouts(view).into_iter().filter(|t| filled(t) || shows_a_list(view, t, marks)).collect();
    let in_table =
        |r: u32| tables.iter().any(|t| (t.header.0..=t.header.1).contains(&r) || (t.row..=t.last_row).contains(&r));
    let in_list = |at: CellRef| lists.iter().any(|l| matches!(l.spot(at), Spot::Entry(_) | Spot::Old));
    let mut out = Vec::new();
    for row in view.rows.iter().filter(|r| !in_table(r.row)) {
        for cell in row.cells.iter().filter(|c| !c.formula) {
            let at = CellRef::new(row.row, cell.col);
            if !in_list(at)
                && let Some(parts) = pieces(&cell.text, marks)
            {
                out.push((at, parts));
            }
        }
    }
    out
}

fn sheet_in<'a>(design: &'a Design, name: &str) -> Option<&'a SheetDesign> {
    design.sheets.iter().find(|s| s.name == name)
}

/// The marks a new file seems to use. None when it has no fields.
pub fn usual_marks(design: &Design, views: &[SheetView]) -> Option<Marks> {
    let all = USUAL.iter().map(|(open, close)| ((*open).to_owned(), (*close).to_owned()));
    all.into_iter().find(|marks| views.iter().any(|v| !places(v, sheet_in(design, &v.name), marks).is_empty()))
}

/// Sets up the fields of all sheets, where a cell has nothing else set up.
pub fn find(design: &mut Design, views: &[SheetView]) {
    for view in views {
        let found = places(view, sheet_in(design, &view.name), &design.blanks.marks);
        if found.is_empty() {
            continue;
        }
        if sheet_in(design, &view.name).is_none() {
            design.sheets.push(SheetDesign { name: view.name.clone(), ..Default::default() });
        }
        let Some(sheet) = design.sheets.iter_mut().find(|s| s.name == view.name) else { continue };
        for (at, parts) in found {
            sheet.cells.entry(cell_name(at.row, at.col)).or_insert_with(|| CellContent::of(parts));
        }
    }
}

/// Takes out the fields nobody changed since they were found in these sheets.
pub fn forget(design: &mut Design, views: &[SheetView]) {
    let marks = design.blanks.marks.clone();
    for sheet in &mut design.sheets {
        let Some(view) = views.iter().find(|v| v.name == sheet.name) else { continue };
        sheet.cells.retain(|address, content| {
            let text = CellRef::parse(address).and_then(|at| view.cell(at.row, at.col)).filter(|c| !c.formula);
            text.and_then(|c| pieces(&c.text, &marks)).is_none_or(|parts| parts != content.parts)
        });
    }
    design.sheets.retain(|s| !s.lists.is_empty() || !s.cells.is_empty() || !s.added.is_empty());
}

/// Changes the fields of a design the way a newer version of its file did. What someone set up in
/// a cell stays, and so does what they took out.
pub fn follow(design: &mut Design, before: &[SheetView], now: &[SheetView]) {
    let mut removed: HashSet<(String, String)> = HashSet::new();
    let text = |views: &[SheetView], sheet: &str, at: CellRef| {
        views.iter().find(|v| v.name == sheet).map(|v| v.text(at.row, at.col).to_owned())
    };
    for view in before {
        let sheet = sheet_in(design, &view.name);
        for (at, _) in places(view, sheet, &design.blanks.marks) {
            let address = cell_name(at.row, at.col);
            let there = sheet.is_some_and(|s| s.cells.contains_key(&address));
            if !there && text(before, &view.name, at) == text(now, &view.name, at) {
                removed.insert((view.name.clone(), address));
            }
        }
    }
    forget(design, before);
    find(design, now);
    for sheet in &mut design.sheets {
        sheet.cells.retain(|address, _| !removed.contains(&(sheet.name.clone(), address.clone())));
    }
    design.sheets.retain(|s| !s.lists.is_empty() || !s.cells.is_empty() || !s.added.is_empty());
}

/// Sets up the fields of one cell, also in the headings of a list.
pub fn find_in(design: &mut Design, views: &[SheetView], sheet: &str, address: &str) {
    let cell = views.iter().find(|v| v.name == sheet).zip(CellRef::parse(address));
    let cell = cell.and_then(|(view, at)| view.cell(at.row, at.col)).filter(|c| !c.formula);
    let Some(parts) = cell.and_then(|c| pieces(&c.text, &design.blanks.marks)) else { return };
    if sheet_in(design, sheet).is_none() {
        design.sheets.push(SheetDesign { name: sheet.to_owned(), ..Default::default() });
    }
    if let Some(sheet) = design.sheets.iter_mut().find(|s| s.name == sheet) {
        sheet.cells.insert(address.to_owned(), CellContent::of(parts));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::view::{CellStyle, CellView};

    fn marks(open: &str, close: &str) -> Marks {
        (open.into(), close.into())
    }

    /// `Place: |place|.` for a text, a field and a text.
    fn shown(text: &str, open: &str, close: &str) -> String {
        let parts = pieces(text, &marks(open, close)).unwrap_or_default();
        parts
            .iter()
            .map(|p| match p {
                Part::Text { text } => text.clone(),
                Part::Blank { name, .. } => format!("|{name}|"),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn finds_fields_in_a_text() {
        assert_eq!(shown("आ.ब.[आर्थिक वर्ष]", "[", "]"), "आ.ब.|आर्थिक वर्ष|");
        assert_eq!(shown("(क) [code] [name]  (of [day])", "[", "]"), "(क) |code| |name|  (of |day|)");
        assert_eq!(shown("[see [ two\n words ]]", "[", "]"), "[see |two words|]");
        for text in ["", "no field", "[ ] yes", "[1]", "[open", "shut]", "[]"] {
            assert_eq!(shown(text, "[", "]"), "", "{text}");
        }
        assert_eq!(shown("[ ] yes [place]", "[", "]"), "[ ] yes |place|");
    }

    /// Cells with lines around them; those that begin with `*` stand out as headings do.
    fn drawn(rows: &[(u32, &[&str])]) -> SheetView {
        let plain = CellStyle { borders: [true; 4], ..Default::default() };
        let cell = |(i, text): (usize, &&str)| CellView {
            col: i as u32 + 1,
            text: text.trim_start_matches('*').to_owned(),
            style: u32::from(text.starts_with('*')),
            formula: false,
            span: None,
        };
        SheetView {
            name: "S".into(),
            hidden: false,
            columns: vec![60.0; 3],
            styles: vec![plain.clone(), CellStyle { bold: true, ..plain }],
            total_rows: rows.last().map_or(0, |r| r.0),
            pictures: vec![],
            rows: rows
                .iter()
                .map(|(row, cells)| RowView {
                    row: *row,
                    height: 20.0,
                    cells: cells.iter().enumerate().map(cell).collect(),
                })
                .collect(),
        }
    }

    fn found(view: &SheetView) -> Vec<String> {
        places(view, None, &marks("[", "]")).iter().map(|(at, _)| cell_name(at.row, at.col)).collect()
    }

    #[test]
    fn asks_for_a_form_but_not_for_a_list() {
        let form = drawn(&[
            (1, &["*Group", "[group]", "as registered"]),
            (2, &["*Farmer", "[farmer]", "or who can be called"]),
            (3, &["*Place", "[town]-[ward], Hills", "where the work is"]),
            (4, &["*Work", "Well", "one of three"]),
            (5, &["*In English", "[work]", "as on the letter"]),
            (6, &["*Paid", "", "as agreed"]),
        ]);
        assert_eq!(found(&form), ["B1", "B2", "B3", "B5"]);
        let list = drawn(&[
            (1, &["Year [year]"]),
            (3, &["*No", "*Name", "*Land [ha]"]),
            (4, &["[no]", "[name]", "[land]"]),
            (5, &["[no]", "[name]", "[land]"]),
            (7, &["Made by [post]"]),
        ]);
        assert_eq!(found(&list), ["A1", "A7"]);
    }

    #[test]
    fn takes_other_marks() {
        assert_eq!(shown("At {{place}} on {day}", "{{", "}}"), "At |place| on {day}");
        assert_eq!(shown("At «place»", "«", "»"), "At |place|");
        assert_eq!(shown("At %place% on %day%", "%", "%"), "At |place| on |day|");
        assert_eq!(shown("5 % of %place%", "%", "%"), "5 % of |place|");
        assert_eq!(shown("<place>: <18 and >60", "<", ">"), "|place|: <18 and >60");
        assert_eq!(shown("At place", "", ""), "");
    }
}
