//! The columns of a report that are not as in its file: those someone added, and those nobody was
//! asked for.

use std::collections::{BTreeSet, HashMap};

use super::model::{CellContent, Design, Digits, ListDesign, Part, SheetDesign};
use super::suggest::{Layout, find_layouts};
use crate::bs_date::to_ascii_digits;
use crate::error::Result;
use crate::xlsx::columns::{Added, Columns, Grid, change, hide};
use crate::xlsx::refs::{CellRef, MAX_COL};
use crate::xlsx::view::{MAX_ROWS, SheetView, Viewer};
use crate::xlsx::{Block, CellOut, CellValue, ListFill, Package, SheetFill, fill_sheet};

/// Cells of a sheet with what is written in them.
type Cells = HashMap<(u32, u32), CellOut>;

/// Puts the added columns of a design into its template. Every address in the design counts them.
/// Returns the headings that an Excel table needs as they are now, by sheet and cell.
pub fn add(package: &mut Package, design: &Design) -> Result<Vec<(String, u32, u32)>> {
    let mut fixed = Vec::new();
    for sheet in design.sheets.iter().filter(|s| !s.added.is_empty()) {
        // Another version of the file may not have the sheet.
        let Some(view) = view_of(package, &sheet.name)? else { continue };
        let numbers = Numbers::all(&view, &find_layouts(&view));
        let mut cells = Cells::new();
        let mut added = sheet.added.clone();
        added.sort_by_key(|a| a.col);
        for new in added.iter().filter(|a| (1..=MAX_COL).contains(&a.col)) {
            let after = new.col > 1 && !new.like_next;
            let like = if after { new.col - 1 } else { new.col };
            let grid = Grid::read(package, &sheet.name)?;
            let beside = sheet
                .lists
                .iter()
                .filter(|l| l.across.is_none())
                .map(|l| grid.column_at(l.row, like))
                // Inside of merged cells it only makes them wider.
                .filter(|(a, b)| like == if after { *b } else { *a })
                .max_by_key(|(a, b)| b - a)
                .unwrap_or((like, like));
            let headings = headings(sheet, new.col);
            cells.extend(headings.iter().map(|(r, text)| ((*r, new.col), CellOut::text(text))));
            let columns = Columns::Added(Added { col: new.col, beside, headings });
            if let Some((row, heading)) = change(package, &sheet.name, &columns)? {
                cells.insert((row, new.col), CellOut::text(heading));
                fixed.push((sheet.name.clone(), row, new.col));
            }
        }
        if let Some(now) = view_of(package, &sheet.name)?.filter(|_| !numbers.is_empty()) {
            for numbers in numbers {
                let mut cols: BTreeSet<u32> = filled(&now, numbers.row).map(|(col, _)| col).collect();
                // Not beside a table that ends before it.
                let cells_there = now.rows.iter().filter(|r| r.row == numbers.row).flat_map(|r| &r.cells);
                let end = cells_there.map(|c| c.col + c.span.map_or(1, |s| s.0)).max().unwrap_or(0);
                cols.extend(added.iter().map(|a| a.col).filter(|col| *col <= end));
                cells.extend(numbers.write(cols));
            }
        }
        fill_sheet(package, &SheetFill { sheet: sheet.name.clone(), fixed: cells, ..Default::default() })?;
    }
    Ok(fixed)
}

fn view_of(package: &Package, sheet: &str) -> Result<Option<SheetView>> {
    Ok(Viewer::new(package)?.sheets(package)?.into_iter().find(|s| s.name == sheet))
}

/// The plain texts above the lists in a column, by row.
fn headings(sheet: &SheetDesign, col: u32) -> std::collections::BTreeMap<u32, String> {
    let starts: Vec<u32> = sheet.lists.iter().filter(|l| l.across.is_none()).map(|l| l.rows().0).collect();
    let above = |r: u32| {
        (starts.is_empty() || starts.iter().any(|start| r < *start))
            && !sheet.lists.iter().map(ListDesign::rows).any(|(first, last)| (first..=last).contains(&r))
    };
    let text = |content: &CellContent| -> Option<String> {
        let texts = content.parts.iter().map(|p| match p {
            Part::Text { text } => Some(text.as_str()),
            _ => None,
        });
        texts.collect::<Option<String>>().filter(|t| !t.trim().is_empty())
    };
    let cells = sheet.cells.iter().filter_map(|(at, content)| Some((CellRef::parse(at)?, text(content)?)));
    cells.filter(|(at, _)| at.col == col && above(at.row)).map(|(at, text)| (at.row, text)).collect()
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
    fn all(view: &SheetView, layouts: &[Layout]) -> Vec<Self> {
        layouts.iter().filter_map(|l| Self::find(view, l)).collect()
    }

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
/// else in it, such as a line for a signature under the list or a column of another list, stays; one
/// that a formula uses is hidden. `view`: the sheet as the package has it.
pub fn leave_out(package: &mut Package, view: &SheetView, fill: &mut SheetFill) -> Result<()> {
    if fill.lists.iter().all(|l| l.unasked.is_empty()) {
        return Ok(());
    }
    let grid = Grid::read(package, &fill.sheet)?;
    let layouts = find_layouts(view);
    let headers: Vec<u32> = (0..fill.lists.len())
        .map(|n| {
            let start = fill.lists[n].rows().0;
            let free = if n == 0 { 1 } else { fill.lists[n - 1].rows().1 + 1 };
            let own = layouts.iter().rev().find(|l| l.header.1 < start && l.header.0 >= free);
            own.map_or(start - 1, |l| l.header.0).max(free)
        })
        .collect();

    // A cell the report writes counts as what it writes.
    let written = |r: u32, c: u32| -> Option<bool> {
        let in_groups = fill.lists.iter().flat_map(|l| &l.groups).filter_map(|g| g.cells.get(&(r, c)));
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
    let unasked = fill.lists.iter().flat_map(|l| l.unasked.iter().map(|c| grid.column_at(l.block.row, *c)));
    // A list that grows to the right uses every column from its first one on.
    let across = fill.lists.iter().filter(|l| l.across.is_some()).map(|l| l.block.start()).min();
    for cols in unasked.collect::<BTreeSet<_>>() {
        if across.is_some_and(|start| cols.1 >= start) {
            continue;
        }
        // Every list that writes something there has to agree.
        let uses = |l: &ListFill| -> Vec<u32> {
            if l.across.is_some() {
                return vec![];
            }
            let entry = l.groups.iter().flat_map(|g| &g.entries).next();
            entry.into_iter().flat_map(|e| e.keys()).copied().filter(|c| (cols.0..=cols.1).contains(c)).collect()
        };
        let used: Vec<Vec<u32>> = fill.lists.iter().map(uses).collect();
        if fill.lists.iter().zip(&used).any(|(l, used)| used.iter().any(|c| !l.unasked.contains(c))) {
            continue;
        }
        // What stands there belongs to the column: its heading, and old entries.
        let own = |r: u32| {
            fill.lists.iter().zip(&headers).zip(&used).any(|((l, header), used)| {
                let b = l.block;
                !used.is_empty() && ((*header..b.start()).contains(&r) || (b.row..=b.last).contains(&r))
            })
        };
        let mut next = gone.clone();
        next.extend(cols.0..=cols.1);
        // What a merged area shows moves along, as long as a part of it is left.
        let lost = |a: &CellRef, b: &CellRef| (a.col..=b.col).all(|c| next.contains(&c));
        let merged = |r: u32, c: u32| {
            grid.merges.iter().any(|(a, b)| (a.row..=b.row).contains(&r) && (a.col..=b.col).contains(&c))
        };
        let near = |a: &CellRef, b: &CellRef| a.col <= cols.1 && b.col >= cols.0;
        let mut areas = grid.merges.iter().filter(|(a, b)| !own(a.row) && near(a, b) && lost(a, b));
        let in_groups = fill.lists.iter().flat_map(|l| &l.groups).flat_map(|g| g.cells.keys());
        let mapped = fill.fixed.keys().chain(in_groups).copied();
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

    let numbers = Numbers::all(view, &layouts);
    let numbered: Vec<u32> = numbers.iter().map(|n| n.row).collect();
    let mut hidden: BTreeSet<u32> = BTreeSet::new();
    loop {
        let needed = grid.needed(package, &gone, &numbered)?;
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
    moved(&mut fill.fixed);
    for numbers in &numbers {
        let left = filled(view, numbers.row).filter_map(|(c, _)| columns.to(c));
        let left: Vec<u32> = left.filter(|c| !hidden.iter().any(|h| columns.to(*h) == Some(*c))).collect();
        fill.fixed.extend(numbers.write(left));
    }
    for list in &mut fill.lists {
        let row = list.block.row;
        for group in &mut list.groups {
            moved(&mut group.cells);
            if list.across.is_some() {
                continue;
            }
            for entry in &mut group.entries {
                let cells = std::mem::take(entry).into_iter();
                *entry = cells.filter_map(|(c, cell)| Some((place((row, c))?.1, cell))).collect();
            }
        }
    }
    for b in fill.lists.iter_mut().filter(|l| l.across.is_some()).map(|l| &mut l.block) {
        let to = |col: u32| columns.to(col).unwrap_or(col);
        *b = Block { head: b.head.map(to), row: to(b.row), last: to(b.last), foot: b.foot.map(to) };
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
