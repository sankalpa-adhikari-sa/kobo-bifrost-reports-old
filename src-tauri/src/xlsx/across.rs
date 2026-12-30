//! Fills a list that grows to the right: every entry gets a column of its own. Only cells in the
//! rows of the list move, as with "Insert, shift cells right" in Excel.

use std::collections::{BTreeMap, HashMap};

use super::dom::{Element, Node};
use super::fill::{
    CellOut, ListFill, SheetFill, Widths, Writer, clear, move_merge, move_related_parts, move_sheet_parts, plan_of,
    read_merges, take_rows, unshare_formulas,
};
use super::package::Package;
use super::pictures::Place;
use super::refs::{Across, Area, At, CellRef, MAX_COL, Moves, cell_name};
use super::styles::Styles;
use crate::error::{Error, Result};

/// Writes one list. Returns how it moved the cells after it, and where photos go.
pub(super) fn fill_across(
    package: &mut Package,
    path: &str,
    fill: &SheetFill,
    list: &ListFill,
    rows: (u32, u32),
) -> Result<(Across, Vec<Place>)> {
    let mut across = Across { plan: plan_of(list), rows, end: 0 };
    refuse_table(package, path, fill, &across)?;
    let mut styles = Styles::load(package)?;
    let mut doc = package.document(path)?;
    let root = &mut doc.root;
    let mut all = take_rows(root)?;
    unshare_formulas(&mut all);
    let block = across.plan.block;
    let last = all.range(rows.0..=rows.1).flat_map(|(_, row)| cols_of(row)).map(|(c, _)| c).max().unwrap_or(0);
    let end = i64::from(last.max(block.end())) + across.plan.shift;
    if end > i64::from(MAX_COL) {
        return Err(Error::msg("There are more answers than fit next to each other in one Excel sheet."));
    }
    across.end = end as u32;
    let across = across;

    let merges = read_merges(root);
    // One text over all of the entries, such as a title: it stays one.
    let written = |r: u32| list.groups.iter().flat_map(|g| &g.entries).any(|e| e.contains_key(&r));
    let is_title = |a: &CellRef, b: &CellRef| {
        let all = a.col == block.row && b.col > block.row && b.col >= block.last;
        all && across.has_row(a.row) && across.has_row(b.row) && !(a.row..=b.row).any(written)
    };
    let titles: Vec<u32> = merges.iter().filter(|(a, b)| is_title(a, b)).flat_map(|(a, b)| a.row..=b.row).collect();
    let merges: Vec<(CellRef, CellRef)> = merges
        .iter()
        .flat_map(|&(a, b)| {
            if b.row < rows.0 || a.row > rows.1 || b.col < block.start() {
                vec![(a, b)]
            } else if !across.has_row(a.row) || !across.has_row(b.row) {
                vec![] // half of it would move
            } else if is_title(&a, &b) {
                match across.area(Area::Range(a, b), At::Outside, false) {
                    Area::Range(a, b) => vec![(a, b)],
                    _ => vec![],
                }
            } else {
                let moved = move_merge(a.turned(), b.turned(), &across.plan);
                moved.into_iter().map(|(a, b)| (a.turned(), b.turned())).collect()
            }
        })
        .collect();

    // Nothing else on the sheet uses the columns that move, so their widths move with them.
    let elsewhere = |r: u32, c: u32| !across.has_row(r) && c > block.row;
    let alone = !fill.fixed.keys().any(|&(r, c)| elsewhere(r, c))
        && !all.iter().any(|(r, row)| cols_of(row).any(|(c, cell)| elsewhere(*r, c) && is_filled(cell)));
    set_widths(root, &across, last, alone);

    let mut writer = Writer::new(&mut styles, root, &all, list.grow_rows);
    let sheet_data = root.child("sheetData").cloned().unwrap_or_else(|| root.sibling("sheetData"));
    for r in rows.0..=rows.1 {
        let in_group = |g: &super::GroupRows| g.cells.keys().any(|(row, _)| *row == r);
        if written(r) || list.groups.iter().any(in_group) {
            all.entry(r).or_insert_with(|| sheet_data.sibling("row").with_attr("r", r.to_string()));
        }
    }
    let mut out: Vec<Node> = Vec::with_capacity(all.len());
    for (r, mut row) in all {
        let moved = |f: &str| across.formula(f, &fill.sheet, true, At::Outside);
        let row = if across.has_row(r) {
            spread(&mut row, r, &across, &fill.sheet, titles.contains(&r));
            writer.row(row, r, Some(&values_of(list, &across, r)), false, &merges, &str::to_owned)
        } else {
            writer.row(row, r, None, false, &merges, &moved)
        };
        out.push(Node::Element(row));
    }
    let places = writer.places;
    match root.child_mut("sheetData") {
        Some(data) => data.children = out,
        None => return Err(Error::bad_template(format!("the sheet “{}” is empty", fill.sheet))),
    }
    // Only a hint for readers, and wrong now.
    root.remove_children("dimension");
    let old = |c: CellRef| across.has_row(c.row) && (block.row..=block.last).contains(&c.col);
    let first = across.plan.groups.first().map_or(At::Outside, |g| At::Entry(0, g.data));
    move_sheet_parts(root, &across, &fill.sheet, merges, old, first);
    package.set(path, doc.to_bytes());
    styles.save(package);
    move_related_parts(package, path, &across, &fill.sheet)?;
    Ok((across, places))
}

/// The columns of an Excel table have names, each in a list of its own.
fn refuse_table(package: &Package, path: &str, fill: &SheetFill, across: &Across) -> Result<()> {
    for rel in package.relationships(path)?.into_iter().filter(|r| r.kind == "table") {
        let table = package.document(&rel.target)?.root;
        let Some(Area::Range(a, b)) = table.attr("ref").and_then(Area::parse) else { continue };
        if a.row <= across.rows.1 && b.row >= across.rows.0 && b.col >= across.plan.block.start() {
            return Err(Error::msg(format!(
                "The list in row {} of the sheet “{}” is in an Excel table, which cannot grow to the right. In Excel, click the table, choose “Convert to Range” under “Table Design”, and replace the file of this report.",
                across.rows.0, fill.sheet
            )));
        }
    }
    Ok(())
}

fn cols_of(row: &Element) -> impl Iterator<Item = (u32, &Element)> {
    row.elements().filter_map(|c| Some((c.attr("r").and_then(CellRef::parse)?.col, c)))
}

fn is_filled(cell: &Element) -> bool {
    cell.elements().any(|v| !v.text().is_empty())
}

/// Puts the cells of a row where they go, with one copy of the list's cell for every entry. Sample
/// values are cleared; formulas and looks stay.
fn spread(row: &mut Element, r: u32, across: &Across, sheet: &str, title: bool) {
    let plan = &across.plan;
    let block = plan.block;
    let mut cells: BTreeMap<u32, Element> = BTreeMap::new();
    for node in std::mem::take(&mut row.children) {
        let Node::Element(cell) = node else { continue };
        let Some(col) = cell.attr("r").and_then(CellRef::parse).map(|c| c.col) else { continue };
        let mut put = |to: u32, at: At, sample: bool| {
            let mut cell = cell.clone();
            cell.set_attr("r", cell_name(r, to));
            if let Some(f) = cell.child_mut("f") {
                let moved = across.formula(&f.text(), sheet, true, at);
                f.set_text(moved);
            }
            if sample {
                clear(&mut cell);
            }
            cells.insert(to, cell);
        };
        if col < block.start() || col > block.end() {
            put(plan.outside(col), At::Outside, false);
            continue;
        }
        for (g, placed) in plan.groups.iter().enumerate() {
            if col < block.row {
                put(placed.head + col - block.start(), At::Group(g), false);
            } else if col > block.last {
                put(placed.foot + col - block.last - 1, At::Group(g), false);
            } else if col == block.row {
                for i in 0..placed.count {
                    let to = placed.data + i;
                    put(to, At::Entry(g, to), !title || g + i as usize > 0);
                }
            }
        }
    }
    row.children = cells.into_values().map(Node::Element).collect();
}

/// What is written in a row, by the column it goes to.
fn values_of(list: &ListFill, across: &Across, r: u32) -> HashMap<u32, CellOut> {
    let block = across.plan.block;
    let mut out = HashMap::new();
    for (group, placed) in list.groups.iter().zip(&across.plan.groups) {
        for ((_, col), value) in group.cells.iter().filter(|((row, _), _)| *row == r) {
            let to = match *col {
                c if c < block.row => placed.head + c - block.start(),
                c => placed.foot + c - block.last - 1,
            };
            out.insert(to, value.clone());
        }
        let entries = placed.data..placed.data + placed.count;
        out.extend(entries.zip(&group.entries).filter_map(|(to, e)| Some((to, e.get(&r)?.clone()))));
    }
    out
}

/// Every new column is as wide as the one in the template. `last`: the last column with a cell in the
/// rows of the list. Where other rows have something in these columns too, they only get wider.
fn set_widths(root: &mut Element, across: &Across, last: u32, alone: bool) {
    let plan = &across.plan;
    let block = plan.block;
    // The column of the template that one of the file looks like.
    let source = |col: u32| {
        for g in &plan.groups {
            if (g.head..g.data).contains(&col) {
                return block.start() + col - g.head;
            }
            if (g.data..g.data + g.count).contains(&col) {
                return block.row;
            }
            if (g.foot..g.foot + block.end() - block.last).contains(&col) {
                return block.last + 1 + col - g.foot;
            }
        }
        if col < block.start() { col } else { (i64::from(col) - plan.shift) as u32 }
    };
    let widths = Widths::read(root);
    let Some(list) = root.child_mut("cols") else { return };
    let mut named: Vec<(u32, u32, Element)> = Vec::new();
    for e in list.elements() {
        let number = |name| e.attr(name).and_then(|v| v.parse::<u32>().ok());
        let (Some(a), Some(b)) = (number("min"), number("max")) else { continue };
        named.push((a, b, e.clone()));
    }
    let as_in = |col: u32| named.iter().find(|(a, b, _)| (*a..=*b).contains(&col)).map(|(_, _, e)| e.clone());
    let until = across.end.max(last);
    let item = list.sibling("col");
    let mut cols: Vec<Node> = Vec::new();
    let mut add = |mut e: Element, a: u32, b: u32| {
        e.set_attr("min", a.to_string());
        e.set_attr("max", b.to_string());
        cols.push(Node::Element(e));
    };
    for col in 1..=until {
        let like = source(col);
        if alone {
            if let Some(e) = as_in(like) {
                add(e, col, col);
            }
            continue;
        }
        let wanted = widths.width(like);
        let mut own = as_in(col);
        if wanted > widths.width(col) {
            let e = own.get_or_insert_with(|| item.clone());
            e.set_attr("width", wanted.to_string());
            e.set_attr("customWidth", "1");
        }
        if let Some(e) = own {
            add(e, col, col);
        }
    }
    for (a, b, e) in &named {
        if *b > until {
            add(e.clone(), (*a).max(until + 1), *b);
        }
    }
    list.children = cols;
    if list.children.is_empty() {
        root.remove_children("cols");
    }
}

/// A title that is merged over the lists gets as wide as they are now. Not where something stands in
/// the way, or where another list keeps its columns.
pub(super) fn stretch_titles(package: &mut Package, path: &str, fill: &SheetFill, lists: &[Across]) -> Result<()> {
    if lists.is_empty() || lists.len() < fill.lists.len() {
        return Ok(());
    }
    let mut doc = package.document(path)?;
    let root = &mut doc.root;
    let mut rows = take_rows(root)?;
    let mut merges = read_merges(root);
    for i in 0..merges.len() {
        let (a, b) = merges[i];
        let over = |l: &Across| a.col <= l.plan.block.start() && b.col >= l.plan.block.end();
        let grown = lists.iter().filter(|l| over(l));
        let to = grown.map(|l| (i64::from(b.col) + l.plan.shift).min(l.end.into())).max().unwrap_or(0);
        let in_a_list = (a.row..=b.row).any(|r| lists.iter().any(|l| l.has_row(r)));
        if a.col == b.col || to <= i64::from(b.col) || in_a_list {
            continue;
        }
        let new = b.col + 1..=to as u32;
        let taken = fill.fixed.keys().any(|(r, c)| (a.row..=b.row).contains(r) && new.contains(c))
            || merges.iter().any(|(x, y)| x.row <= b.row && y.row >= a.row && x.col <= *new.end() && y.col > b.col)
            || rows
                .range(a.row..=b.row)
                .any(|(_, row)| cols_of(row).any(|(c, cell)| new.contains(&c) && is_filled(cell)));
        if taken {
            continue;
        }
        for (r, row) in rows.range_mut(a.row..=b.row) {
            let mut cells: BTreeMap<u32, Element> = cols_of(row).map(|(c, cell)| (c, cell.clone())).collect();
            let Some(edge) = cells.get(&b.col).map(|c| {
                let mut blank = c.sibling("c");
                blank.attrs = c.attrs.iter().filter(|(n, _)| n == "s").cloned().collect();
                blank
            }) else {
                continue;
            };
            for col in new.clone() {
                let mut cell = edge.clone();
                cell.attrs.insert(0, ("r".to_owned(), cell_name(*r, col)));
                cells.insert(col, cell);
            }
            row.remove_attr("spans");
            row.children = cells.into_values().map(Node::Element).collect();
        }
        merges[i].1.col = *new.end();
    }
    if let Some(data) = root.child_mut("sheetData") {
        data.children = rows.into_values().map(Node::Element).collect();
    }
    if let Some(list) = root.child_mut("mergeCells") {
        let areas =
            list.elements_mut().filter(|e| matches!(e.attr("ref").and_then(Area::parse), Some(Area::Range(..))));
        for (e, (a, b)) in areas.zip(&merges) {
            e.set_attr("ref", Area::Range(*a, *b).text());
        }
    }
    package.set(path, doc.to_bytes());
    Ok(())
}
