//! Writes entries into a template sheet and moves everything around them.

use std::collections::{BTreeMap, HashMap};

use formualizer::workbook::LegacyFormulaEvidence;
use formualizer::{XlsxRecalculateOptions, recalculate_xlsx_bytes};

use super::across::{fill_across, stretch_titles};
use super::dom::{Element, Node};
use super::package::Package;
use super::pictures::{Place, add_pictures};
use super::refs::{Area, At, Block, CellRef, MAX_COL, MAX_ROW, Moves, Plan, cell_name, move_attr, translate};
use super::styles::Styles;
use crate::error::{Error, Result};
use crate::photo::Photo;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum CellValue {
    #[default]
    Empty,
    Number(f64),
    Text(String),
    /// Days since Excel's day 0, with the time as the fraction.
    Date {
        serial: f64,
        with_time: bool,
    },
    /// Shown over the cell, which stays empty.
    Photos(Vec<Photo>),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellOut {
    pub value: CellValue,
    /// Show a number in Nepali digits; it stays a number, so totals still work.
    pub nepali_digits: bool,
}

impl CellOut {
    pub fn text(s: impl Into<String>) -> Self {
        Self { value: CellValue::Text(s.into()), nepali_digits: false }
    }

    pub fn number(n: f64) -> Self {
        Self { value: CellValue::Number(n), nepali_digits: false }
    }
}

#[derive(Debug, Clone, Default)]
pub struct GroupRows {
    /// Heading and subtotal cells, by template row and column.
    pub cells: HashMap<(u32, u32), CellOut>,
    /// One map of column -> value per entry; of row -> value in a list that grows to the right.
    pub entries: Vec<HashMap<u32, CellOut>>,
}

/// What is written in the rows of one list.
#[derive(Debug, Clone)]
pub struct ListFill {
    /// Its rows, or its columns when it grows to the right.
    pub block: Block,
    /// It grows to the right, in these rows: the first and the last.
    pub across: Option<(u32, u32)>,
    pub groups: Vec<GroupRows>,
    /// Make rows taller when their text needs it.
    pub grow_rows: bool,
    /// Its columns whose question nobody was asked (report/columns.rs).
    pub unasked: Vec<u32>,
}

impl ListFill {
    /// The first and last row it has in the template.
    pub fn rows(&self) -> (u32, u32) {
        self.across.unwrap_or((self.block.start(), self.block.end()))
    }

    fn is_valid(&self) -> bool {
        self.block.is_valid()
            && self.across.is_none_or(|(a, b)| a >= 1 && a <= b && b <= MAX_ROW && self.block.end() <= MAX_COL)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SheetFill {
    pub sheet: String,
    /// From top to bottom.
    pub lists: Vec<ListFill>,
    /// Cells outside the lists, by template row and column.
    pub fixed: HashMap<(u32, u32), CellOut>,
    /// The same as in a list, for the rows around them.
    pub grow_rows: bool,
    /// The photos of its cells, by id.
    pub photos: HashMap<String, Vec<u8>>,
}

impl SheetFill {
    /// The lists have rows of their own, and what is written fits on a sheet.
    fn check(&self) -> Result<()> {
        let first = |l: &ListFill| l.across.map_or(l.block.row, |(first, _)| first);
        if let Some(list) = self.lists.iter().find(|l| !l.is_valid()) {
            return Err(Error::msg(format!(
                "The list in row {} of the sheet “{}” is not set up correctly. Choose where it starts again.",
                first(list),
                self.sheet
            )));
        }
        if let Some(two) = self.lists.windows(2).find(|w| w[1].rows().0 <= w[0].rows().1) {
            return Err(Error::msg(format!(
                "Two lists on the sheet “{}” use the same rows: those in row {} and row {}. Change where one of them starts or ends.",
                self.sheet,
                first(&two[0]),
                first(&two[1])
            )));
        }
        let down = self.lists.iter().filter(|l| l.across.is_none());
        let entries: u64 = down.flat_map(|l| &l.groups).map(|g| g.entries.len() as u64).sum();
        if entries + self.lists.last().map_or(0, |l| u64::from(l.rows().1)) > u64::from(MAX_ROW) {
            return Err(Error::msg("There are more answers than fit in one Excel sheet."));
        }
        Ok(())
    }
}

/// A row of a list is made this tall for a photo, in points, unless the template has it taller.
const PHOTO_ROW: f64 = 75.0;
const TALL_ENOUGH: f64 = 45.0;
/// Pixels in a point.
const PIXELS: f64 = 4.0 / 3.0;

pub(super) struct Writer<'a> {
    styles: &'a mut Styles,
    widths: Widths,
    grow: bool,
    default_height: f64,
    /// Heights of the template's rows, where they are set.
    heights: HashMap<u32, f64>,
    pub(super) places: Vec<Place>,
}

/// Fills one sheet. Call it once per sheet, on a template not filled before.
pub fn fill_sheet(package: &mut Package, fill: &SheetFill) -> Result<()> {
    fill.check()?;
    let entry = package
        .sheets()?
        .into_iter()
        .find(|s| s.name == fill.sheet)
        .ok_or_else(|| Error::bad_template(format!("it has no sheet named “{}”", fill.sheet)))?;
    let mut fixed = fill.fixed.clone();
    let mut places = Vec::new();
    // First those that grow to the right: they stay in their rows, so no other list notices.
    let mut right = Vec::new();
    for list in &fill.lists {
        let Some(rows) = list.across else { continue };
        let (across, found) = fill_across(package, &entry.path, fill, list, rows)?;
        places.extend(found);
        let cells = std::mem::take(&mut fixed).into_iter();
        fixed = cells.map(|((r, c), v)| (across.corner((r, c), (r, c)), v)).collect();
        right.push(across);
    }
    stretch_titles(package, &entry.path, fill, &right)?;
    // Then from the bottom up: a list moves only what is under it, so the ones above are still where
    // the template has them. The first run writes all the cells around the lists.
    let mut down = fill.lists.iter().rev().filter(|l| l.across.is_none());
    let mut list = down.next();
    loop {
        let found = fill_rows(package, &entry.path, fill, list, &std::mem::take(&mut fixed))?;
        if let Some(plan) = list.map(plan_of) {
            places.iter_mut().for_each(|p| p.row = plan.below(p.row));
        }
        places.extend(found);
        list = down.next();
        if list.is_none() {
            break;
        }
    }
    // After the template's own pictures found their new rows.
    add_pictures(package, &entry.path, &places, &fill.photos)
}

pub(super) fn plan_of(list: &ListFill) -> Plan {
    let counts: Vec<u32> = list.groups.iter().map(|g| g.entries.len() as u32).collect();
    Plan::new(list.block, &counts)
}

/// Writes one of the lists, or only cells, and moves what is under it. Returns where photos go.
fn fill_rows(
    package: &mut Package,
    path: &str,
    fill: &SheetFill,
    list: Option<&ListFill>,
    fixed: &HashMap<(u32, u32), CellOut>,
) -> Result<Vec<Place>> {
    let mut styles = Styles::load(package)?;
    let mut doc = package.document(path)?;
    let mut rows = take_rows(&mut doc.root)?;
    unshare_formulas(&mut rows);
    let plan = list.map(plan_of);

    let merges = read_merges(&doc.root);
    let mut writer = Writer::new(&mut styles, &doc.root, &rows, fill.grow_rows);
    let mut out: Vec<Element> = Vec::with_capacity(rows.len());
    let sheet_data = doc.root.child("sheetData").cloned().unwrap_or_else(|| doc.root.sibling("sheetData"));
    let blank_row = |r: u32| sheet_data.sibling("row").with_attr("r", r.to_string());
    let no_cells = HashMap::new();

    match list.zip(plan.as_ref()) {
        None => {
            for r in rows_with(&rows, fixed, 1, MAX_ROW) {
                let row = rows.remove(&r).unwrap_or_else(|| blank_row(r));
                out.push(writer.row(row, r, Some(&cells_of(fixed, r)), false, &merges, &|f| f.to_owned()));
            }
        }
        Some((list, plan)) => {
            let b = plan.block;
            let moved = |at: At| move |f: &str| plan.formula(f, &fill.sheet, true, at);
            for r in rows_with(&rows, fixed, 1, b.start() - 1) {
                let row = rows.remove(&r).unwrap_or_else(|| blank_row(r));
                out.push(writer.row(row, r, Some(&cells_of(fixed, r)), false, &merges, &moved(At::Outside)));
            }
            writer.grow = list.grow_rows;
            for (g, placed) in plan.groups.iter().enumerate() {
                let group = list.groups.get(g);
                let section = |r: u32, to: u32, out: &mut Vec<Element>, writer: &mut Writer| {
                    let row = rows.get(&r).cloned().unwrap_or_else(|| blank_row(r));
                    let cells = group.map(|x| cells_of(&x.cells, r)).unwrap_or_default();
                    out.push(writer.row(row, to, Some(&cells), false, &merges, &moved(At::Group(g))));
                };
                for r in b.start()..b.row {
                    section(r, placed.head + r - b.start(), &mut out, &mut writer);
                }
                let pattern = rows.get(&b.row).cloned().unwrap_or_else(|| blank_row(b.row));
                for i in 0..placed.count {
                    let to = placed.data + i;
                    let cells = group.and_then(|x| x.entries.get(i as usize)).unwrap_or(&no_cells);
                    out.push(writer.row(pattern.clone(), to, Some(cells), true, &merges, &moved(At::Entry(g, to))));
                }
                for r in b.last + 1..=b.end() {
                    section(r, placed.foot + r - b.last - 1, &mut out, &mut writer);
                }
            }
            writer.grow = fill.grow_rows;
            for r in rows_with(&rows, fixed, b.end() + 1, MAX_ROW) {
                let row = rows.remove(&r).unwrap_or_else(|| blank_row(r));
                let cells = cells_of(fixed, r);
                out.push(writer.row(row, plan.outside(r), Some(&cells), false, &merges, &moved(At::Outside)));
            }
        }
    }

    let root = &mut doc.root;
    match root.child_mut("sheetData") {
        Some(data) => data.children = out.into_iter().map(Node::Element).collect(),
        None => return Err(Error::bad_template(format!("the sheet “{}” is empty", fill.sheet))),
    }
    // Only a hint for readers, and wrong now.
    root.remove_children("dimension");
    if let Some(plan) = &plan {
        let merges = merges.iter().flat_map(|&(a, b)| move_merge(a, b, plan)).collect();
        // A link on a sample row belonged to the sample.
        let old = |c: CellRef| (plan.block.row..=plan.block.last).contains(&c.row);
        let first = plan.groups.first().map_or(At::Outside, |g| At::Entry(0, g.data));
        move_sheet_parts(root, plan, &fill.sheet, merges, old, first);
        if let Some(breaks) = root.child_mut("rowBreaks") {
            for b in breaks.elements_mut() {
                if let Some(id) = b.attr("id").and_then(|i| i.parse().ok()) {
                    b.set_attr("id", plan.outside(id).to_string());
                }
            }
        }
    }
    let places = writer.places;
    package.set(path, doc.to_bytes());
    styles.save(package);
    if let Some(plan) = &plan {
        move_related_parts(package, path, plan, &fill.sheet)?;
    }
    Ok(places)
}

fn cells_of(cells: &HashMap<(u32, u32), CellOut>, row: u32) -> HashMap<u32, CellOut> {
    cells.iter().filter(|((r, _), _)| *r == row).map(|((_, c), v)| (*c, v.clone())).collect()
}

/// Rows to write between `from` and `to`: those in the template and those that get a value.
fn rows_with(rows: &BTreeMap<u32, Element>, cells: &HashMap<(u32, u32), CellOut>, from: u32, to: u32) -> Vec<u32> {
    if from > to {
        return vec![];
    }
    let mut all: Vec<u32> = rows.range(from..=to).map(|(r, _)| *r).collect();
    all.extend(cells.keys().map(|(r, _)| *r).filter(|r| (from..=to).contains(r)));
    all.sort_unstable();
    all.dedup();
    all
}

/// Takes the rows out of `sheetData`, giving rows and cells the addresses some writers leave out.
pub(super) fn take_rows(root: &mut Element) -> Result<BTreeMap<u32, Element>> {
    let mut rows = BTreeMap::new();
    let mut next = 1;
    let Some(data) = root.child_mut("sheetData") else { return Ok(rows) };
    for node in std::mem::take(&mut data.children) {
        let Node::Element(mut row) = node else { continue };
        let r = row.attr("r").and_then(|r| r.parse().ok()).unwrap_or(next);
        next = r + 1;
        let mut col = 1;
        for cell in row.elements_mut() {
            col = cell.attr("r").and_then(CellRef::parse).map_or(col, |c| c.col);
            cell.set_attr("r", cell_name(r, col));
            col += 1;
        }
        rows.insert(r, row);
    }
    Ok(rows)
}

/// Excel writes a column of like formulas once and lets the other cells point at it. Rows are
/// about to be copied and dropped, so every cell gets its own formula first.
pub(super) fn unshare_formulas(rows: &mut BTreeMap<u32, Element>) {
    let mut masters: HashMap<String, (CellRef, String)> = HashMap::new();
    for row in rows.values_mut() {
        for cell in row.elements_mut() {
            let Some(at) = cell.attr("r").and_then(CellRef::parse) else { continue };
            let Some(f) = cell.child_mut("f") else { continue };
            if f.attr("t") != Some("shared") {
                continue;
            }
            let Some(id) = f.attr("si").map(str::to_owned) else { continue };
            let text = f.text();
            if text.is_empty() {
                if let Some((from, formula)) = masters.get(&id) {
                    f.set_text(translate(formula, at.row as i64 - from.row as i64, at.col as i64 - from.col as i64));
                }
            } else {
                masters.insert(id, (at, text));
            }
            f.attrs.clear();
        }
    }
}

impl<'a> Writer<'a> {
    pub(super) fn new(styles: &'a mut Styles, root: &Element, rows: &BTreeMap<u32, Element>, grow: bool) -> Self {
        let default_height =
            root.child("sheetFormatPr").and_then(|f| f.attr("defaultRowHeight")?.parse().ok()).unwrap_or(15.0);
        let heights = rows.iter().filter_map(|(r, e)| Some((*r, e.attr("ht")?.parse().ok()?))).collect();
        Self { styles, widths: Widths::read(root), grow, default_height, heights, places: Vec::new() }
    }

    /// One row of the output. In a list row, sample values of cells nobody assigned are cleared;
    /// their formulas and looks stay.
    pub(super) fn row(
        &mut self,
        mut row: Element,
        to: u32,
        values: Option<&HashMap<u32, CellOut>>,
        entry: bool,
        merges: &[(CellRef, CellRef)],
        formula: &dyn Fn(&str) -> String,
    ) -> Element {
        let from = row.attr("r").and_then(|r| r.parse().ok()).unwrap_or(to);
        row.set_attr("r", to.to_string());
        row.remove_attr("spans");
        let row_style: Option<u32> = row.attr("s").and_then(|s| s.parse().ok());
        let mut cells: BTreeMap<u32, Element> = BTreeMap::new();
        for cell in std::mem::take(&mut row.children) {
            let Node::Element(mut cell) = cell else { continue };
            let Some(at) = cell.attr("r").and_then(CellRef::parse) else { continue };
            cell.set_attr("r", cell_name(to, at.col));
            if let Some(f) = cell.child_mut("f") {
                let moved = formula(&f.text());
                f.set_text(moved);
                if f.attr("ref").is_some() {
                    f.set_attr("ref", cell_name(to, at.col));
                }
                // The value belongs to the old numbers; it is calculated again at the end.
                cell.remove_children("v");
                cell.remove_attr("t");
            } else if entry {
                clear(&mut cell);
            }
            cells.insert(at.col, cell);
        }
        let mut lines: f64 = 0.0;
        let mut pictures: Vec<(u32, &Vec<Photo>)> = Vec::new();
        for (&col, value) in values.into_iter().flatten() {
            let style = cells
                .get(&col)
                .and_then(|c| c.attr("s")?.parse().ok())
                .or_else(|| {
                    (!cells.contains_key(&col)).then_some(row_style.or_else(|| self.widths.style(col))).flatten()
                })
                .unwrap_or(0);
            let cell = cells.entry(col).or_insert_with(|| row.sibling("c").with_attr("r", cell_name(to, col)));
            clear(cell);
            cell.remove_children("f");
            let style = self.write(cell, value, style);
            if style != 0 {
                cell.set_attr("s", style.to_string());
            }
            if let CellValue::Photos(photos) = &value.value {
                pictures.push((col, photos));
            }
            if let (true, CellValue::Text(text)) = (self.grow, &value.value) {
                // A merged cell is as wide as all its columns; one over several rows has room already.
                let merge = merges.iter().find(|(a, _)| a.row == from && a.col == col);
                let last = merge.map_or(col, |(_, b)| b.col);
                if self.styles.wraps(style) && merge.is_none_or(|(a, b)| a.row == b.row) {
                    lines = lines.max(self.height_of(text, col, last, style));
                }
            }
        }
        if lines > 0.0 {
            let now = row.attr("ht").and_then(|h| h.parse().ok()).unwrap_or(self.default_height);
            if lines > now {
                row.set_attr("ht", format!("{:.2}", lines.min(409.0)));
                row.set_attr("customHeight", "1");
            }
        }
        self.place(&mut row, from, to, pictures, merges);
        row.children = cells.into_values().map(Node::Element).collect();
        row
    }

    /// Makes room for the photos of a row and notes where they go.
    fn place(
        &mut self,
        row: &mut Element,
        from: u32,
        to: u32,
        pictures: Vec<(u32, &Vec<Photo>)>,
        merges: &[(CellRef, CellRef)],
    ) {
        let merge = |col: u32| merges.iter().find(|(a, _)| a.row == from && a.col == col);
        // A box over several rows was made for a picture.
        let flat = pictures.iter().any(|(col, _)| merge(*col).is_none_or(|(a, b)| a.row == b.row));
        let mut height = row.attr("ht").and_then(|h| h.parse().ok()).unwrap_or(self.default_height);
        if self.grow && flat && height < TALL_ENOUGH {
            height = PHOTO_ROW;
            row.set_attr("ht", format!("{height:.2}"));
            row.set_attr("customHeight", "1");
        }
        for (col, photos) in pictures {
            let (last_col, last_row) = merge(col).map_or((col, from), |(_, b)| (b.col, b.row));
            let widths: Vec<f64> = (col..=last_col).map(|c| (self.widths.width(c) * 7.0 + 5.0).floor()).collect();
            let below = (from + 1..=last_row).map(|r| self.heights.get(&r).copied().unwrap_or(self.default_height));
            let heights: Vec<f64> = std::iter::once(height).chain(below).map(|h| h * PIXELS).collect();
            self.places.push(Place { row: to, col, widths, heights, photos: photos.clone() });
        }
    }

    /// Puts a value in a cleared cell and returns the style that shows it properly.
    fn write(&mut self, cell: &mut Element, out: &CellOut, mut style: u32) -> u32 {
        // The Symbol font has a tick and a cross only where these letters are.
        let symbol = self.styles.font_name(style).is_some_and(super::view::is_symbol);
        if let (true, CellValue::Text(s)) = (symbol, &out.value)
            && s.chars().filter(char::is_ascii_alphabetic).count() > 1
        {
            style = self.styles.with_letters(style);
        }
        let text = |cell: &mut Element, s: &str| {
            let s = match s {
                "" => return,
                "✓" if symbol => "Ö",
                "✗" if symbol => "´",
                s => s,
            };
            let t = cell.sibling("t").with_attr("xml:space", "preserve").with_text(s);
            let is = cell.sibling("is").with_child(t);
            cell.set_attr("t", "inlineStr");
            cell.children.push(Node::Element(is));
        };
        let number = |cell: &mut Element, n: f64| {
            let v = cell.sibling("v").with_text(n.to_string());
            cell.children.push(Node::Element(v));
        };
        match &out.value {
            CellValue::Empty | CellValue::Photos(_) => style,
            // Excel stops at 32,767 characters in a cell and calls the file damaged above it.
            CellValue::Text(s) => {
                match s.char_indices().nth(32_767) {
                    Some((end, _)) => text(cell, &s[..end]),
                    None => text(cell, s),
                }
                style
            }
            CellValue::Number(n) if !n.is_finite() => style,
            CellValue::Number(n) if self.styles.is_text(style) => {
                text(cell, &n.to_string());
                style
            }
            CellValue::Number(n) => {
                number(cell, *n);
                if out.nepali_digits { self.styles.as_nepali(style) } else { style }
            }
            CellValue::Date { serial, with_time } => {
                number(cell, *serial);
                let style = self.styles.as_date(style, *with_time);
                if out.nepali_digits { self.styles.as_nepali(style) } else { style }
            }
        }
    }

    /// Points a wrapped text needs, from its column's width. An estimate: only Excel knows the font.
    fn height_of(&self, text: &str, first: u32, last: u32, style: u32) -> f64 {
        let size = self.styles.font_size(style);
        let width: f64 = (first..=last).map(|c| self.widths.width(c)).sum();
        // Column widths count digits of the 11-point default font.
        let fits = (width * 11.0 / size).max(1.0);
        let lines: usize = text.split('\n').map(|part| lines_of(part, fits)).sum();
        if lines <= 1 { 0.0 } else { lines as f64 * size * 1.45 + 3.0 }
    }
}

pub(super) fn clear(cell: &mut Element) {
    if cell.child("f").is_none() {
        cell.children.clear();
        cell.remove_attr("t");
    }
}

/// Lines of a text in a cell where `fits` characters go next to each other. Words stay whole,
/// unless one is wider than the cell.
fn lines_of(text: &str, fits: f64) -> usize {
    let mut lines = 1;
    let mut used = 0.0;
    for word in text.split_whitespace() {
        let wide = visible_chars(word) as f64;
        let space = if used > 0.0 { 1.0 } else { 0.0 };
        if used + space + wide <= fits {
            used += space + wide;
            continue;
        }
        if used > 0.0 {
            lines += 1;
        }
        let more = (wide / fits).ceil().max(1.0) - 1.0;
        lines += more as usize;
        used = wide - more * fits;
    }
    lines
}

/// Characters that take room: Devanagari's vowel signs above and below a letter do not.
fn visible_chars(text: &str) -> usize {
    text.chars()
        .filter(|c| {
            !matches!(*c as u32,
                0x0300..=0x036F | 0x0900..=0x0902 | 0x093A | 0x093C | 0x0941..=0x0948 | 0x094D
                | 0x0951..=0x0957 | 0x0962 | 0x0963 | 0x200B..=0x200D)
        })
        .count()
}

/// Column widths and default styles.
pub struct Widths {
    cols: Vec<(u32, u32, Option<f64>, Option<u32>)>,
    default: f64,
}

impl Widths {
    pub fn read(root: &Element) -> Self {
        let format = root.child("sheetFormatPr");
        let number = |name| format.and_then(|f| f.attr(name)?.parse::<f64>().ok());
        Self {
            default: number("defaultColWidth").or_else(|| number("baseColWidth").map(|w| w + 0.43)).unwrap_or(8.43),
            cols: root
                .child("cols")
                .iter()
                .flat_map(|c| c.elements())
                .filter_map(|c| {
                    let hidden = c.attr("hidden").is_some_and(|h| h == "1" || h == "true");
                    Some((
                        c.attr("min")?.parse().ok()?,
                        c.attr("max")?.parse().ok()?,
                        if hidden { Some(0.0) } else { c.attr("width").and_then(|w| w.parse().ok()) },
                        c.attr("style").and_then(|s| s.parse().ok()),
                    ))
                })
                .collect(),
        }
    }

    pub fn width(&self, col: u32) -> f64 {
        self.cols.iter().find(|c| (c.0..=c.1).contains(&col)).and_then(|c| c.2).unwrap_or(self.default)
    }

    pub fn style(&self, col: u32) -> Option<u32> {
        self.cols.iter().find(|c| (c.0..=c.1).contains(&col)).and_then(|c| c.3)
    }
}

pub fn read_merges(root: &Element) -> Vec<(CellRef, CellRef)> {
    root.child("mergeCells")
        .iter()
        .flat_map(|m| m.elements())
        .filter_map(|m| match Area::parse(m.attr("ref")?)? {
            Area::Range(a, b) => Some((a, b)),
            _ => None,
        })
        .collect()
}

/// Everything on the sheet that names cells: merges, links, validations, coloured rules, filters.
/// `old`: whether a cell is a sample or an old entry. `first`: see `move_rules`.
pub(super) fn move_sheet_parts(
    root: &mut Element,
    moves: &impl Moves,
    sheet: &str,
    merges: Vec<(CellRef, CellRef)>,
    old: impl Fn(CellRef) -> bool,
    first: At,
) {
    if let Some(list) = root.child_mut("mergeCells") {
        let item = list.sibling("mergeCell");
        list.set_attr("count", merges.len().to_string());
        let one = |(a, b)| Node::Element(item.clone().with_attr("ref", Area::Range(a, b).text()));
        list.children = merges.into_iter().map(one).collect();
        if list.children.is_empty() {
            root.remove_children("mergeCells");
        }
    }
    if let Some(links) = root.child_mut("hyperlinks") {
        links.children.retain(|n| {
            !matches!(n, Node::Element(e) if e.attr("ref").and_then(Area::parse).is_some_and(|a| match a {
                Area::Cell(c) | Area::Range(c, _) => old(c),
                Area::Rows(..) | Area::Cols(..) => false,
            }))
        });
        links.walk_mut(&mut |e| move_attr(e, "ref", moves));
        if links.children.is_empty() {
            root.remove_children("hyperlinks");
        }
    }
    move_rules(root, moves, sheet, first);
    if let Some(views) = root.child_mut("sheetViews") {
        // Open at the top instead of wherever the template was left.
        for view in views.elements_mut() {
            view.remove_children("selection");
        }
    }
}

/// What a sheet has for ranges of its cells.
pub(super) const RULES: &[&str] = &[
    "conditionalFormatting",
    "dataValidations",
    "protectedRanges",
    "ignoredErrors",
    "autoFilter",
    "sortState",
    "extLst",
];

pub(super) fn is_formula(e: &Element) -> bool {
    let named = e.is("formula") || e.is("formula1") || e.is("formula2") || (e.is("f") && !e.children.is_empty());
    named && e.elements().next().is_none()
}

/// `first`: where the first cell of a rule is, which its formulas are written for.
pub(super) fn move_rules(root: &mut Element, moves: &impl Moves, sheet: &str, first: At) {
    for part in root.elements_mut().filter(|e| RULES.iter().any(|r| e.is(r))) {
        part.walk_mut(&mut |e| {
            move_attr(e, "sqref", moves);
            move_attr(e, "ref", moves);
            if e.is("sqref") {
                let text = e.text();
                e.set_text(moves.sqref(&text));
            } else if is_formula(e) {
                let text = e.text();
                e.set_text(moves.formula(&text, sheet, true, first));
            }
        });
    }
}

pub(super) fn move_merge(a: CellRef, b: CellRef, plan: &Plan) -> Vec<(CellRef, CellRef)> {
    let block = plan.block;
    let rows = |top: u32, bottom: u32| (CellRef::new(top, a.col), CellRef::new(bottom, b.col));
    let inside = |from: u32, to: u32| a.row >= from && b.row <= to;
    if b.row < block.start() || a.row > block.end() {
        vec![rows(plan.outside(a.row), plan.outside(b.row))]
    } else if a.row == block.row && b.row == block.row {
        plan.groups.iter().flat_map(|g| g.data..g.data + g.count).map(|r| rows(r, r)).collect()
    } else if inside(block.row, block.last) {
        vec![] // old data
    } else if inside(block.start(), block.row - 1) {
        plan.groups.iter().map(|g| rows(g.head + a.row - block.start(), g.head + b.row - block.start())).collect()
    } else if inside(block.last + 1, block.end()) {
        plan.groups.iter().map(|g| rows(g.foot + a.row - block.last - 1, g.foot + b.row - block.last - 1)).collect()
    } else {
        match plan.area(Area::Range(a, b), At::Outside, false) {
            Area::Range(a, b) => vec![rows(a.row, b.row)],
            _ => vec![],
        }
    }
}

/// Things outside the sheet's own part that point into it: other sheets' formulas, names (the
/// print area is one), tables, pictures, notes and charts.
pub(super) fn move_related_parts(
    package: &mut Package,
    sheet_path: &str,
    moves: &impl Moves,
    sheet: &str,
) -> Result<()> {
    let workbook = package.workbook_path()?;
    package.edit(&workbook, |root| {
        if let Some(names) = root.child_mut("definedNames") {
            for n in names.elements_mut() {
                let text = n.text();
                let name = n.attr("name").unwrap_or_default().to_owned();
                n.set_text(moves.defined(&name, &text, sheet));
            }
        }
    })?;
    for other in package.sheets()? {
        if other.path != sheet_path {
            package.edit(&other.path, |root| {
                root.walk_mut(&mut |e| {
                    if is_formula(e) {
                        let text = e.text();
                        if !text.is_empty() {
                            e.set_text(moves.formula(&text, sheet, false, At::Outside));
                        }
                    }
                });
            })?;
        }
    }
    let charts: Vec<String> = package
        .names()
        .filter(|n| n.starts_with("xl/charts/chart") && n.ends_with(".xml"))
        .map(str::to_owned)
        .collect();
    for chart in charts {
        package.edit(&chart, |root| {
            root.walk_mut(&mut |e| {
                if e.is("f") && e.elements().next().is_none() {
                    let text = e.text();
                    e.set_text(moves.formula(&text, sheet, false, At::Outside));
                }
            });
        })?;
    }
    for rel in package.relationships(sheet_path)? {
        match rel.kind.as_str() {
            "table" => package.edit(&rel.target, |root| moves.table(root))?,
            "comments" | "threadedComment" => {
                package.edit(&rel.target, |root| {
                    root.walk_mut(&mut |e| {
                        if let Some(at) = e.attr("ref") {
                            // A note is about one cell, also when that cell is written many times.
                            let moved = moves.sqref(at);
                            e.set_attr("ref", moved.split(':').next().unwrap_or_default());
                        }
                    });
                })?
            }
            "drawing" => package.edit(&rel.target, |root| root.walk_mut(&mut |e| move_picture(e, moves)))?,
            "vmlDrawing" => {
                if let Some(vml) = package.get(&rel.target).and_then(|d| std::str::from_utf8(d).ok()) {
                    let moved = move_note_boxes(vml, moves);
                    package.set(&rel.target, moved.into_bytes());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Moves the `from` and `to` of a picture's position, which count from zero.
fn move_picture(anchor: &mut Element, moves: &impl Moves) {
    let number = |corner: &Element, name| corner.child(name)?.text().trim().parse::<u32>().ok();
    let place = |anchor: &Element, name| {
        let corner = anchor.child(name)?;
        Some((number(corner, "row")? + 1, number(corner, "col")? + 1))
    };
    let Some(from) = place(anchor, "from") else { return };
    for name in ["from", "to"] {
        let Some(at) = place(anchor, name) else { continue };
        let (row, col) = moves.corner(from, at);
        for (name, n) in anchor.child_mut(name).into_iter().flat_map(|c| c.elements_mut()).filter_map(|e| {
            let n = if e.is("row") {
                row
            } else if e.is("col") {
                col
            } else {
                return None;
            };
            Some((e, n))
        }) {
            name.set_text((n - 1).to_string());
        }
    }
}

/// The boxes of cell notes are in an old format that is not always valid XML.
fn move_note_boxes(vml: &str, moves: &impl Moves) -> String {
    let fixed = |pattern: &str| regex::Regex::new(pattern).expect("a fixed pattern");
    let tag = |name: &str| fixed(&format!(r"(<x:{name}>)([^<]*)(</x:{name}>)"));
    let (row_tag, col_tag, anchor_tag) = (tag("Row"), tag("Column"), tag("Anchor"));
    let number = |text: &str| text.trim().parse::<u32>().ok();
    fixed(r"(?s)<x:ClientData.*?</x:ClientData>")
        .replace_all(vml, |note: &regex::Captures| {
            let note = &note[0];
            let read = |tag: &regex::Regex| tag.captures(note).and_then(|c| number(&c[2]));
            let mut moved = note.to_owned();
            if let (Some(row), Some(col)) = (read(&row_tag), read(&col_tag)) {
                let at = (row + 1, col + 1);
                let (row, col) = moves.corner(at, at);
                moved = row_tag.replace(&moved, format!("${{1}}{}${{3}}", row - 1)).into_owned();
                moved = col_tag.replace(&moved, format!("${{1}}{}${{3}}", col - 1)).into_owned();
            }
            anchor_tag
                .replace(&moved, |c: &regex::Captures| {
                    // left column, offset, top row, offset, right column, offset, bottom row, offset
                    let mut parts: Vec<String> = c[2].split(',').map(|p| p.trim().to_owned()).collect();
                    let place = |parts: &[String], col: usize, row: usize| {
                        Some((number(parts.get(row)?)? + 1, number(parts.get(col)?)? + 1))
                    };
                    if let (Some(from), Some(to)) = (place(&parts, 0, 2), place(&parts, 4, 6)) {
                        for (at, col, row) in [(from, 0, 2), (to, 4, 6)] {
                            let moved = moves.corner(from, at);
                            (parts[row], parts[col]) = ((moved.0 - 1).to_string(), (moved.1 - 1).to_string());
                        }
                    }
                    format!("{}{}{}", &c[1], parts.join(", "), &c[3])
                })
                .into_owned()
        })
        .into_owned()
}

/// Works out every formula, so totals show in previews, on phones and in programs that do not
/// calculate. When a formula is beyond the engine the file is still right: Excel is told to
/// calculate it on opening. Returns whether the values are in the file.
pub fn recalculate(mut package: Package) -> Result<(Vec<u8>, bool)> {
    package.remove_workbook_part("calcChain")?;
    let workbook = package.workbook_path()?;
    package.edit(&workbook, |root| {
        if root.child("calcPr").is_none() {
            let calc = root.sibling("calcPr");
            // The schema fixes the order; calcPr follows definedNames, or the sheets.
            let after = root
                .children
                .iter()
                .rposition(|n| {
                    matches!(n, Node::Element(e)
                    if ["sheets", "functionGroups", "externalReferences", "definedNames"].iter().any(|s| e.is(s)))
                })
                .map_or(root.children.len(), |i| i + 1);
            root.children.insert(after, Node::Element(calc));
        }
        if let Some(calc) = root.child_mut("calcPr") {
            calc.set_attr("fullCalcOnLoad", "1");
        }
    })?;
    let bytes = package.save()?;
    let mut options = XlsxRecalculateOptions::workbook();
    options.legacy_formulas = LegacyFormulaEvidence::Always;
    let done = std::panic::catch_unwind(|| recalculate_xlsx_bytes(&bytes, options));
    match done {
        Ok(Ok(result)) => Ok((result.bytes, true)),
        Ok(Err(e)) => {
            log::warn!("formulas left for Excel to calculate: {e}");
            Ok((bytes, false))
        }
        Err(_) => Ok((bytes, false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_go_to_the_next_line() {
        assert_eq!(lines_of("", 8.0), 1);
        assert_eq!(lines_of("राम यादव", 8.0), 1);
        // Three lines of 8 have room for all these letters, but not without cutting words.
        assert_eq!(lines_of("सरिता चौधरी, गीता यादव", 8.0), 4);
        assert_eq!(lines_of("a verylongword b", 5.0), 4);
    }
}
