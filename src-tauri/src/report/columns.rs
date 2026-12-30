//! The columns of a report that are not as in its file: those someone added, and those nobody was
//! asked for.

use std::collections::{BTreeSet, HashMap};

use super::model::{CellContent, Design, Digits, Part, SheetDesign};
use super::suggest::{Layout, find_layout};
use crate::bs_date::to_ascii_digits;
use crate::error::Result;
use crate::xlsx::columns::{Added, Columns, Grid, change, hide};
use crate::xlsx::refs::{CellRef, MAX_COL};
use crate::xlsx::view::{MAX_ROWS, SheetView, Viewer};
use crate::xlsx::{CellOut, CellValue, Package, SheetFill, fill_sheet};

/// Cells of a sheet with what is written in them.
type Cells = HashMap<(u32, u32), CellOut>;

/// Puts the added columns of a design into its template. Every address in the design counts them.
/// Returns the headings that an Excel table needs as they are now, by sheet and cell.
pub fn add(package: &mut Package, design: &Design) -> Result<Vec<(String, u32, u32)>> {
    let mut fixed = Vec::new();
    for sheet in design.sheets.iter().filter(|s| !s.added.is_empty()) {
        // Another version of the file may not have the sheet.
        let Some(view) = view_of(package, &sheet.name)? else { continue };
        let numbers = find_layout(&view).and_then(|l| Numbers::find(&view, &l));
        let mut cells = Cells::new();
        let mut added = sheet.added.clone();
        added.sort_by_key(|a| a.col);
        for new in added.iter().filter(|a| (1..=MAX_COL).contains(&a.col)) {
            let after = new.col > 1 && !new.like_next;
            let like = if after { new.col - 1 } else { new.col };
            let row = sheet.list.as_ref().map(|l| l.row);
            let beside = row
                .map(|r| Ok::<_, crate::error::Error>(Grid::read(package, &sheet.name)?.column_at(r, like)))
                .transpose()?
                // Inside of merged cells it only makes them wider.
                .filter(|(a, b)| like == if after { *b } else { *a })
                .unwrap_or((like, like));
            let headings = headings(sheet, new.col);
            cells.extend(headings.iter().map(|(r, text)| ((*r, new.col), CellOut::text(text))));
            let columns = Columns::Added(Added { col: new.col, beside, headings });
            if let Some((row, heading)) = change(package, &sheet.name, &columns)? {
                cells.insert((row, new.col), CellOut::text(heading));
                fixed.push((sheet.name.clone(), row, new.col));
            }
        }
        if let (Some(numbers), Some(now)) = (numbers, view_of(package, &sheet.name)?) {
            let mut cols: BTreeSet<u32> = filled(&now, numbers.row).map(|(col, _)| col).collect();
            cols.extend(added.iter().map(|a| a.col));
            cells.extend(numbers.write(cols));
        }
        fill_sheet(package, &SheetFill { sheet: sheet.name.clone(), fixed: cells, ..Default::default() })?;
    }
    Ok(fixed)
}

fn view_of(package: &Package, sheet: &str) -> Result<Option<SheetView>> {
    Ok(Viewer::new(package)?.sheets(package)?.into_iter().find(|s| s.name == sheet))
}

/// The plain texts above the list in a column, by row.
fn headings(sheet: &SheetDesign, col: u32) -> std::collections::BTreeMap<u32, String> {
    let above = sheet.list.as_ref().map_or(u32::MAX, |l| l.group.as_ref().and_then(|g| g.head_row).unwrap_or(l.row));
    let text = |content: &CellContent| -> Option<String> {
        let texts = content.parts.iter().map(|p| match p {
            Part::Text { text } => Some(text.as_str()),
            _ => None,
        });
        texts.collect::<Option<String>>().filter(|t| !t.trim().is_empty())
    };
    let cells = sheet.cells.iter().filter_map(|(at, content)| Some((CellRef::parse(at)?, text(content)?)));
    cells.filter(|(at, _)| at.col == col && at.row < above).map(|(at, text)| (at.row, text)).collect()
}

fn filled(view: &SheetView, row: u32) -> impl Iterator<Item = (u32, &str)> {
    let cells = view.rows.iter().filter(move |r| r.row == row).flat_map(|r| &r.cells);
    cells.map(|c| (c.col, c.text.trim())).filter(|(_, t)| !t.is_empty())
}

/// The row under the headings in which some forms number their columns: 1, 2, 3…
struct Numbers {
    row: u32,
    nepali: bool,
}

impl Numbers {
    fn find(view: &SheetView, layout: &Layout) -> Option<Self> {
        let row = layout.header.1 + 1;
        let texts: Vec<&str> = filled(view, row).map(|(_, t)| t).collect();
        let counts = texts.iter().enumerate().all(|(i, t)| to_ascii_digits(t) == (i + 1).to_string());
        let nepali = texts.iter().any(|t| t.chars().any(|c| ('०'..='९').contains(&c)));
        (texts.len() >= 3 && counts && row < layout.head_row.unwrap_or(layout.row)).then_some(Self { row, nepali })
    }

    fn write(&self, cols: impl IntoIterator<Item = u32>) -> Cells {
        let one = |n: usize| match self.nepali {
            true => CellOut::text(Digits::Nepali.write(n.to_string())),
            false => CellOut::number(n as f64),
        };
        cols.into_iter().enumerate().map(|(i, col)| ((self.row, col), one(i + 1))).collect()
    }
}

/// Takes the columns nobody was asked for out of the sheet, before it is filled. One with something
/// else in it, such as a line for a signature under the list, stays; one that a formula uses is
/// hidden. `view`: the sheet as the package has it.
pub fn leave_out(package: &mut Package, view: &SheetView, fill: &mut SheetFill) -> Result<()> {
    let Some(block) = fill.block.filter(|_| !fill.unasked.is_empty()) else { return Ok(()) };
    let grid = Grid::read(package, &fill.sheet)?;
    let layout = find_layout(view).filter(|l| l.header.1 < block.start());
    let header = layout.map_or(block.start() - 1, |l| l.header.0);
    // What stands there belongs to the column: its heading, and old entries.
    let own = |r: u32| (header..block.start()).contains(&r) || (block.row..=block.last).contains(&r);

    // A cell the report writes counts as what it writes.
    let written = |r: u32, c: u32| -> Option<bool> {
        let in_groups = fill.groups.iter().filter_map(|g| g.cells.get(&(r, c)));
        let mut all = fill.fixed.get(&(r, c)).into_iter().chain(in_groups).peekable();
        all.peek()?;
        Some(all.any(|cell| !is_empty(cell)))
    };
    let holds = |r: u32, c: u32, cols: (u32, u32)| {
        written(r, c).unwrap_or_else(|| {
            let blank = r <= MAX_ROWS && view.text(r, c).is_empty();
            !grid.is_only_about(r, c, cols) && !blank
        })
    };

    let mut gone: BTreeSet<u32> = BTreeSet::new();
    let mut taken: Vec<(u32, u32)> = Vec::new();
    for &col in &fill.unasked {
        let cols = grid.column_at(block.row, col);
        let mut next = gone.clone();
        next.extend(cols.0..=cols.1);
        // What a merged area shows moves along, as long as a part of it is left.
        let lost = |a: &CellRef, b: &CellRef| (a.col..=b.col).all(|c| next.contains(&c));
        let merged = |r: u32, c: u32| {
            grid.merges.iter().any(|(a, b)| (a.row..=b.row).contains(&r) && (a.col..=b.col).contains(&c))
        };
        let near = |a: &CellRef, b: &CellRef| a.col <= cols.1 && b.col >= cols.0;
        let mut areas = grid.merges.iter().filter(|(a, b)| !own(a.row) && near(a, b) && lost(a, b));
        let mapped = fill.fixed.keys().chain(fill.groups.iter().flat_map(|g| g.cells.keys())).copied();
        let mut cells = grid
            .rows_in(cols)
            .chain(mapped.filter(|(_, c)| (cols.0..=cols.1).contains(c)))
            .filter(|(r, c)| !own(*r) && !merged(*r, *c));
        if areas.any(|(a, _)| holds(a.row, a.col, cols)) || cells.any(|(r, c)| holds(r, c, cols)) {
            continue;
        }
        if next != gone {
            taken.push(cols);
            gone = next;
        }
    }

    let numbers = layout.and_then(|l| Numbers::find(view, &l));
    let mut hidden: BTreeSet<u32> = BTreeSet::new();
    loop {
        let needed = grid.needed(package, &gone, numbers.as_ref().map(|n| n.row))?;
        if needed.is_empty() {
            break;
        }
        for (a, b) in taken.extract_if(.., |(a, b)| needed.range(*a..=*b).next().is_some()) {
            gone.retain(|c| !(a..=b).contains(c));
            hidden.extend(a..=b);
        }
    }

    let columns = Columns::Gone(gone);
    let place = |(r, c): (u32, u32)| Some((r, columns.place(&grid.merges, r, c)?));
    let moved = |cells: &mut Cells| {
        *cells = std::mem::take(cells).into_iter().filter_map(|(at, cell)| Some((place(at)?, cell))).collect();
    };
    if let Some(numbers) = &numbers {
        let left = filled(view, numbers.row).filter_map(|(c, _)| columns.to(c));
        let left: Vec<u32> = left.filter(|c| !hidden.iter().any(|h| columns.to(*h) == Some(*c))).collect();
        let written = numbers.write(left);
        moved(&mut fill.fixed);
        fill.fixed.extend(written);
    } else {
        moved(&mut fill.fixed);
    }
    for group in &mut fill.groups {
        moved(&mut group.cells);
        for entry in &mut group.entries {
            let cells = std::mem::take(entry).into_iter();
            *entry = cells.filter_map(|(c, cell)| Some((place((block.row, c))?.1, cell))).collect();
        }
    }
    change(package, &fill.sheet, &columns)?;
    let hidden: BTreeSet<u32> = hidden.into_iter().filter_map(|c| columns.to(c)).collect();
    if hidden.is_empty() { Ok(()) } else { hide(package, &fill.sheet, &hidden) }
}

pub(super) fn is_empty(cell: &CellOut) -> bool {
    match &cell.value {
        CellValue::Empty => true,
        CellValue::Text(t) => t.trim().is_empty(),
        CellValue::Photos(p) => p.is_empty(),
        CellValue::Number(_) | CellValue::Date { .. } => false,
    }
}

/// Whether the heading of an Excel table is in this cell, which cannot be written otherwise.
pub(super) fn is_fixed(fixed: &[(String, u32, u32)], sheet: &str, at: (u32, u32)) -> bool {
    fixed.iter().any(|(s, r, c)| s == sheet && (*r, *c) == at)
}
