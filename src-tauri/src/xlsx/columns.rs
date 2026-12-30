//! Puts columns into a sheet and takes them out, with everything that points at them. This happens
//! to a template before it is filled, so the rows can move afterwards as they always do.

use std::collections::{BTreeMap, BTreeSet};

use super::dom::{Element, Node};
use super::fill::{RULES, is_formula, move_related_parts, move_rules, read_merges, take_rows, unshare_formulas};
use super::package::Package;
use super::refs::{Area, At, CellRef, MAX_COL, Moves, cell_name, is_on, map_formula, move_attr};
use super::styles::Styles;
use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub enum Columns {
    Added(Added),
    /// These are taken out.
    Gone(BTreeSet<u32>),
}

#[derive(Debug, Clone, Default)]
pub struct Added {
    /// The number of the new column. The one that had it comes after it.
    pub col: u32,
    /// What it stands next to and looks like, as numbered before: one column, or the first and last
    /// of several that the list's row merges into one.
    pub beside: (u32, u32),
    /// What is written in it above the list, by row. An Excel table wants to know its heading.
    pub headings: BTreeMap<u32, String>,
}

impl Added {
    fn is_after(&self) -> bool {
        self.col > self.beside.1
    }
}

/// Whether a range that ends right beside a new column takes it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// As Excel does it: no.
    Stays,
    /// When it is about more than the column beside it: a title over the whole list.
    Grows,
    Always,
}

impl Columns {
    /// The new number of a column, `None` when it is gone.
    pub fn to(&self, col: u32) -> Option<u32> {
        match self {
            Columns::Added(new) => Some(if col >= new.col { (col + 1).min(MAX_COL) } else { col }),
            Columns::Gone(gone) if gone.contains(&col) => None,
            Columns::Gone(_) => Some(self.near(col)),
        }
    }

    /// The new number of a column, or of the next one that is still there.
    fn near(&self, col: u32) -> u32 {
        match self {
            Columns::Added(_) => self.to(col).unwrap_or(col),
            Columns::Gone(gone) => col - gone.range(..col).count() as u32,
        }
    }

    /// How many of the first `count` columns there are now.
    fn among(&self, count: u32) -> u32 {
        match self {
            Columns::Added(new) => count + u32::from(new.col <= count),
            Columns::Gone(gone) => count - gone.range(..=count).count() as u32,
        }
    }

    fn span(&self, a: u32, b: u32, edge: Edge) -> Option<(u32, u32)> {
        match self {
            Columns::Gone(gone) => {
                let first = (a..=b).find(|c| !gone.contains(c))?;
                let last = (a..=b).rev().find(|c| !gone.contains(c))?;
                Some((self.near(first), self.near(last)))
            }
            Columns::Added(new) => {
                let (mut x, mut y) = (self.near(a), self.near(b));
                let (first, last) = new.beside;
                if edge != Edge::Stays {
                    if new.is_after() && b == last && (a < first || edge == Edge::Always) {
                        y = new.col;
                    }
                    if !new.is_after() && a == first && (b > last || edge == Edge::Always) {
                        x = new.col;
                    }
                }
                Some((x, y))
            }
        }
    }

    fn area(&self, area: Area, edge: Edge) -> Option<Area> {
        Some(match area {
            Area::Cell(c) => Area::Cell(CellRef { col: self.to(c.col)?, ..c }),
            Area::Range(a, b) => {
                let (x, y) = self.span(a.col.min(b.col), a.col.max(b.col), edge)?;
                let (x, y) = if a.col <= b.col { (x, y) } else { (y, x) };
                Area::Range(CellRef { col: x, ..a }, CellRef { col: y, ..b })
            }
            Area::Rows(..) => area,
            Area::Cols((a, p), (b, q)) => {
                let (x, y) = self.span(a.min(b), a.max(b), edge)?;
                Area::Cols((x, p), (y, q))
            }
        })
    }

    fn list(&self, sqref: &str, edge: Edge) -> String {
        let moved = sqref.split_whitespace().filter_map(|r| match Area::parse(r) {
            Some(area) => self.area(area, edge).map(|a| a.text()),
            None => Some(r.to_owned()),
        });
        moved.collect::<Vec<_>>().join(" ")
    }

    fn addresses(&self, formula: &str, sheet: &str, here: bool, edge: Edge) -> String {
        map_formula(formula, |named, area, _| is_on(named, sheet, here).then(|| self.area(area, edge)).flatten())
    }

    /// Where a cell goes, in a sheet with these merged cells. The first cell of a merged area holds
    /// what the area shows, so it goes to wherever the area begins now.
    pub fn place(&self, merges: &[(CellRef, CellRef)], row: u32, col: u32) -> Option<u32> {
        match merges.iter().find(|(a, b)| (a.row, a.col) == (row, col) && b.col > a.col) {
            Some((a, b)) => self.span(a.col, b.col, Edge::Grows).map(|(first, _)| first),
            None => self.to(col),
        }
    }

    /// The filter buttons over a list. Which columns are filtered is counted from its first one.
    fn filter(&self, filter: &mut Element) {
        let Some(area) = filter.attr("ref").and_then(Area::parse) else { return };
        let first = |a: &Area| match a {
            Area::Cell(c) => c.col,
            Area::Range(a, b) => a.col.min(b.col),
            _ => 1,
        };
        let Some(moved) = self.area(area, Edge::Always) else {
            filter.set_attr("ref", "");
            return;
        };
        let (from, to) = (first(&area), first(&moved));
        filter.children.retain_mut(|n| {
            let Node::Element(e) = n else { return true };
            let Some(id) = e.attr("colId").and_then(|i| i.parse::<u32>().ok()) else { return true };
            let col = self.to(from + id);
            if let Some(col) = col {
                e.set_attr("colId", (col - to).to_string());
            }
            col.is_some()
        });
        filter.set_attr("ref", moved.text());
    }
}

impl Moves for Columns {
    fn formula(&self, formula: &str, sheet: &str, here: bool, _: At) -> String {
        self.addresses(formula, sheet, here, Edge::Stays)
    }

    fn sqref(&self, sqref: &str) -> String {
        self.list(sqref, Edge::Grows)
    }

    fn defined(&self, name: &str, formula: &str, sheet: &str) -> String {
        let whole = name.ends_with("Print_Area") || name.ends_with("_FilterDatabase");
        self.addresses(formula, sheet, false, if whole { Edge::Always } else { Edge::Stays })
    }

    fn table(&self, root: &mut Element) {
        let Some(Area::Range(a, b)) = root.attr("ref").and_then(Area::parse) else { return };
        let Some((first, last)) = self.span(a.col, b.col, Edge::Always) else { return };
        root.set_attr("ref", format!("{}:{}", cell_name(a.row, first), cell_name(b.row, last)));
        for part in root.elements_mut() {
            if part.is("autoFilter") {
                self.filter(part);
            } else if part.is("sortState") {
                part.walk_mut(&mut |e| move_attr(e, "ref", self));
            }
        }
        prune(root, &["autoFilter", "sortState"]);
        let Some(columns) = root.child_mut("tableColumns") else { return };
        match self {
            Columns::Gone(gone) => {
                let mut col = a.col;
                columns.children.retain(|n| {
                    let stays = !matches!(n, Node::Element(_)) || !gone.contains(&col);
                    col += u32::from(matches!(n, Node::Element(_)));
                    stays
                });
            }
            Columns::Added(new) if (first..=last).contains(&new.col) => {
                let name = free_name(columns, new.headings.get(&a.row).map_or("", String::as_str));
                let id = columns.elements().filter_map(|c| c.attr("id")?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
                let one = columns.sibling("tableColumn").with_attr("id", id.to_string()).with_attr("name", name);
                let at = (new.col - first) as usize;
                let places = columns.children.iter().enumerate().filter(|(_, n)| matches!(n, Node::Element(_)));
                let index = places.map(|(i, _)| i).nth(at).unwrap_or(columns.children.len());
                columns.children.insert(index, Node::Element(one));
            }
            Columns::Added(_) => {}
        }
        let count = columns.elements().count();
        columns.set_attr("count", count.to_string());
        columns.walk_mut(&mut |e| {
            if e.is("calculatedColumnFormula") || e.is("totalsRowFormula") {
                let text = e.text();
                e.set_text(self.addresses(&text, "", true, Edge::Stays));
            }
        });
    }

    fn corner(&self, _: (u32, u32), (row, col): (u32, u32)) -> (u32, u32) {
        (row, self.near(col))
    }
}

/// Every column of an Excel table has another name.
fn free_name(columns: &Element, wanted: &str) -> String {
    let wanted = wanted.trim();
    let taken =
        |name: &str| columns.elements().filter_map(|c| c.attr("name")).any(|n| n.to_lowercase() == name.to_lowercase());
    if !wanted.is_empty() && !taken(wanted) {
        return wanted.to_owned();
    }
    let start = if wanted.is_empty() { "Column" } else { wanted };
    (2..).map(|n| format!("{start}{n}")).find(|n| !taken(n)).unwrap_or_default()
}

/// A sheet as it is in the file, to decide what can be done with its columns.
pub struct Grid {
    pub merges: Vec<(CellRef, CellRef)>,
    sheet: String,
    path: String,
    root: Element,
    rows: BTreeMap<u32, Element>,
}

impl Grid {
    pub fn read(package: &Package, sheet: &str) -> Result<Self> {
        let path = path_of(package, sheet)?;
        let mut root = package.document(&path)?.root;
        let mut rows = take_rows(&mut root)?;
        unshare_formulas(&mut rows);
        Ok(Self { merges: read_merges(&root), sheet: sheet.to_owned(), path, root, rows })
    }

    /// The column of a list that a cell in its row is in: more than one when they are merged.
    pub fn column_at(&self, row: u32, col: u32) -> (u32, u32) {
        let here = |(a, b): &&(CellRef, CellRef)| (a.row..=b.row).contains(&row) && (a.col..=b.col).contains(&col);
        self.merges.iter().find(here).map_or((col, col), |(a, b)| (a.col, b.col))
    }

    /// The rows with something in one of the columns.
    pub fn rows_in(&self, cols: (u32, u32)) -> impl Iterator<Item = (u32, u32)> {
        let at = |e: &Element| e.attr("r").and_then(CellRef::parse).map(|c| c.col);
        self.rows.iter().flat_map(move |(r, row)| {
            row.elements()
                .filter(|c| c.elements().any(|v| !v.text().is_empty()))
                .filter_map(at)
                .filter(move |c| (cols.0..=cols.1).contains(c))
                .map(move |c| (*r, c))
        })
    }

    /// Whether a cell adds up or counts these columns and nothing else, so it goes with them.
    pub fn is_only_about(&self, row: u32, col: u32, cols: (u32, u32)) -> bool {
        let name = cell_name(row, col);
        let cell = self.rows.get(&row).and_then(|r| r.elements().find(|c| c.attr("r") == Some(name.as_str())));
        let Some(formula) = cell.and_then(|c| c.child("f")).map(Element::text) else { return false };
        let inside = |c: u32| (cols.0..=cols.1).contains(&c);
        let (mut about, mut others) = (false, false);
        map_formula(&formula, |named, area, _| {
            let here = is_on(named, &self.sheet, true)
                && match area {
                    Area::Cell(c) => inside(c.col),
                    Area::Range(a, b) => inside(a.col) && inside(b.col),
                    Area::Cols((a, _), (b, _)) => inside(a) && inside(b),
                    Area::Rows(..) => false,
                };
            about |= here;
            others |= !here;
            None
        });
        about && !others
    }

    /// Those of the columns that something which stays cannot do without: a formula that uses one
    /// by itself, a chart, a note. `except`: rows that are written anew.
    pub fn needed(&self, package: &Package, gone: &BTreeSet<u32>, except: &[u32]) -> Result<BTreeSet<u32>> {
        let columns = Columns::Gone(gone.clone());
        let mut needed = BTreeSet::new();
        let mut formulas: Vec<String> = Vec::new();
        let mut look = |formula: String, here: bool| {
            map_formula(&formula, |named, area, _| {
                if is_on(named, &self.sheet, here) && columns.area(area, Edge::Stays).is_none() {
                    needed.extend(cols_of(&area, gone));
                }
                None
            });
            formulas.push(formula);
        };
        for (r, row) in self.rows.iter().filter(|(r, _)| !except.contains(r)) {
            for cell in row.elements() {
                let at = cell.attr("r").and_then(CellRef::parse);
                if let (Some(at), Some(f)) = (at, cell.child("f"))
                    && columns.place(&self.merges, *r, at.col).is_some()
                {
                    look(f.text(), true);
                }
            }
        }
        for part in self.root.elements().filter(|e| RULES.iter().any(|r| e.is(r))) {
            formulas_in(part, &|e| goes(e, &columns), &mut |f| look(f, true));
        }
        let workbook = package.document(&package.workbook_path()?)?;
        for name in workbook.root.child("definedNames").iter().flat_map(|n| n.elements()) {
            look(name.text(), false);
        }
        for other in package.sheets()?.iter().filter(|s| s.path != self.path) {
            formulas_in(&package.document(&other.path)?.root, &|_| false, &mut |f| look(f, false));
        }
        for part in package.names().filter(|n| n.starts_with("xl/charts/chart") && n.ends_with(".xml")) {
            formulas_in(&package.document(part)?.root, &|_| false, &mut |f| look(f, false));
        }
        for rel in package.relationships(&self.path)? {
            match rel.kind.as_str() {
                "comments" | "threadedComment" => {
                    let mut notes = package.document(&rel.target)?.root;
                    notes.walk_mut(&mut |e| {
                        if let Some(area) = e.attr("ref").and_then(Area::parse) {
                            needed.extend(cols_of(&area, gone));
                        }
                    });
                }
                "table" => {
                    let table = package.document(&rel.target)?.root;
                    let Some(Area::Range(a, b)) = table.attr("ref").and_then(Area::parse) else { continue };
                    if columns.span(a.col, b.col, Edge::Stays).is_none() {
                        needed.extend(a.col..=b.col);
                    }
                    let names = table.child("tableColumns").iter().flat_map(|c| c.elements()).collect::<Vec<_>>();
                    for (col, name) in (a.col..).zip(names).filter(|(col, _)| gone.contains(col)) {
                        let used = format!("{}]", name.attr("name").unwrap_or_default().to_lowercase());
                        if formulas.iter().any(|f| f.to_lowercase().contains(&used)) {
                            needed.insert(col);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(needed)
    }
}

fn path_of(package: &Package, sheet: &str) -> Result<String> {
    let found = package.sheets()?.into_iter().find(|s| s.name == sheet);
    found.map(|s| s.path).ok_or_else(|| Error::bad_template(format!("it has no sheet named “{sheet}”")))
}

fn cols_of(area: &Area, among: &BTreeSet<u32>) -> Vec<u32> {
    let (a, b) = match area {
        Area::Cell(c) => (c.col, c.col),
        Area::Range(a, b) => (a.col.min(b.col), a.col.max(b.col)),
        Area::Cols((a, _), (b, _)) => (*a.min(b), *a.max(b)),
        Area::Rows(..) => return vec![],
    };
    among.range(a..=b).copied().collect()
}

/// Whether a rule is only about columns that go.
fn goes(e: &Element, columns: &Columns) -> bool {
    let all = |list: &str| !list.trim().is_empty() && columns.list(list, Edge::Stays).is_empty();
    e.attr("sqref").is_some_and(all)
        || e.attr("ref").is_some_and(all)
        || e.elements().any(|c| c.is("sqref") && all(&c.text()))
}

fn formulas_in(e: &Element, skip: &impl Fn(&Element) -> bool, f: &mut impl FnMut(String)) {
    if skip(e) {
        return;
    }
    if is_formula(e) {
        f(e.text());
    }
    for child in e.elements() {
        formulas_in(child, skip, f);
    }
}

/// Changes the columns of a sheet. For a new column in an Excel table: the row of its heading, and
/// what has to be written there.
pub fn change(package: &mut Package, sheet: &str, columns: &Columns) -> Result<Option<(u32, String)>> {
    let path = path_of(package, sheet)?;
    let mut styles = Styles::load(package)?;
    let mut doc = package.document(&path)?;
    let root = &mut doc.root;
    let mut rows = take_rows(root)?;
    unshare_formulas(&mut rows);
    let merges = read_merges(root);
    let out: Vec<Node> = rows
        .into_iter()
        .map(|(r, row)| Node::Element(change_row(row, r, sheet, columns, &merges, &mut styles)))
        .collect();
    if let Some(data) = root.child_mut("sheetData") {
        data.children = out;
    }
    root.remove_children("dimension");
    change_widths(root, columns);
    change_merges(root, columns, &merges);
    for filter in root.elements_mut().filter(|e| e.is("autoFilter")) {
        columns.filter(filter);
    }
    // Done above, and its range would grow a second time.
    let filters: Vec<Option<String>> =
        root.elements().filter(|e| e.is("autoFilter")).map(|e| e.attr("ref").map(str::to_owned)).collect();
    move_rules(root, columns, sheet, At::Outside);
    for (filter, range) in root.elements_mut().filter(|e| e.is("autoFilter")).zip(filters) {
        filter.set_attr("ref", range.unwrap_or_default());
    }
    if let Some(links) = root.child_mut("hyperlinks") {
        links.walk_mut(&mut |e| move_attr(e, "ref", columns));
    }
    prune(root, &[RULES, &["hyperlinks"]].concat());
    if let Some(breaks) = root.child_mut("colBreaks") {
        for b in breaks.elements_mut() {
            if let Some(id) = b.attr("id").and_then(|i| i.parse().ok()) {
                b.set_attr("id", columns.among(id).max(1).to_string());
            }
        }
    }
    for view in root.child_mut("sheetViews").into_iter().flat_map(|v| v.elements_mut()) {
        change_view(view, columns);
    }
    package.set(&path, doc.to_bytes());
    styles.save(package);
    move_related_parts(package, &path, columns, sheet)?;

    let Columns::Added(new) = columns else { return Ok(None) };
    for rel in package.relationships(&path)?.into_iter().filter(|r| r.kind == "table") {
        let table = package.document(&rel.target)?.root;
        let Some(Area::Range(a, b)) = table.attr("ref").and_then(Area::parse) else { continue };
        if (a.col..=b.col).contains(&new.col) && table.attr("headerRowCount") != Some("0") {
            let column = table.child("tableColumns").and_then(|c| c.elements().nth((new.col - a.col) as usize));
            return Ok(column.and_then(|c| Some((a.row, c.attr("name")?.to_owned()))));
        }
    }
    Ok(None)
}

fn change_row(
    mut row: Element,
    r: u32,
    sheet: &str,
    columns: &Columns,
    merges: &[(CellRef, CellRef)],
    styles: &mut Styles,
) -> Element {
    row.remove_attr("spans");
    let mut cells: BTreeMap<u32, Element> = BTreeMap::new();
    let mut first_of_merged: Vec<(u32, Element)> = Vec::new();
    let mut new = None;
    for node in std::mem::take(&mut row.children) {
        let Node::Element(mut cell) = node else { continue };
        let Some(at) = cell.attr("r").and_then(CellRef::parse) else { continue };
        if let Some(f) = cell.child_mut("f") {
            let text = f.text();
            if !text.is_empty() {
                f.set_text(columns.formula(&text, sheet, true, At::Outside));
            }
            // The cells of an array formula.
            if let Some(range) = f.attr("ref").map(|r| columns.list(r, Edge::Stays)) {
                f.set_attr("ref", range);
            }
        }
        let mut blank = cell.sibling("c");
        blank.attrs = cell.attrs.iter().filter(|(n, _)| n == "s").cloned().collect();
        if let Columns::Added(added) = columns
            && at.col == if added.is_after() { added.beside.1 } else { added.beside.0 }
        {
            let mut one = blank.clone();
            if let Some(style) = one.attr("s").and_then(|s| s.parse().ok()) {
                one.set_attr("s", styles.neutral(style).to_string());
            }
            new = Some((added.col, one));
        }
        let (plain, placed) = (columns.to(at.col), columns.place(merges, r, at.col));
        match (plain, placed) {
            (Some(to), Some(first)) if to != first => {
                cells.insert(to, blank);
                first_of_merged.push((first, cell));
            }
            (None, Some(first)) => first_of_merged.push((first, cell)),
            (Some(to), _) => {
                cells.insert(to, cell);
            }
            (None, None) => {}
        }
    }
    cells.extend(new);
    cells.extend(first_of_merged);
    row.children = cells
        .into_iter()
        .map(|(col, mut cell)| {
            // Attributes have no order, but every writer puts the address first.
            cell.remove_attr("r");
            cell.attrs.insert(0, ("r".to_owned(), cell_name(r, col)));
            Node::Element(cell)
        })
        .collect();
    row
}

fn change_widths(root: &mut Element, columns: &Columns) {
    let Some(list) = root.child_mut("cols") else { return };
    list.children.retain_mut(|n| {
        let Node::Element(e) = n else { return true };
        let number = |name| e.attr(name).and_then(|v| v.parse::<u32>().ok());
        let (Some(a), Some(b)) = (number("min"), number("max")) else { return true };
        let Some((mut x, mut y)) = columns.span(a, b, Edge::Stays) else { return false };
        if let Columns::Added(new) = columns {
            let like = if new.is_after() { new.beside.1 } else { new.beside.0 };
            if (a..=b).contains(&like) {
                (x, y) = (x.min(new.col), y.max(new.col));
            }
        }
        e.set_attr("min", x.to_string());
        e.set_attr("max", y.to_string());
        true
    });
    if list.elements().next().is_none() {
        root.remove_children("cols");
    }
}

fn change_merges(root: &mut Element, columns: &Columns, merges: &[(CellRef, CellRef)]) {
    let Some(list) = root.child_mut("mergeCells") else { return };
    let mut all: Vec<(CellRef, CellRef)> = Vec::new();
    for &(a, b) in merges {
        if let Some((x, y)) = columns.span(a.col, b.col, Edge::Grows)
            && (x < y || a.row < b.row)
        {
            all.push((CellRef { col: x, ..a }, CellRef { col: y, ..b }));
        }
        // A heading over two rows: the new column has one too.
        if let Columns::Added(new) = columns
            && (a.col, b.col) == new.beside
            && a.row < b.row
        {
            all.push((CellRef { col: new.col, ..a }, CellRef { col: new.col, ..b }));
        }
    }
    let item = list.sibling("mergeCell");
    list.set_attr("count", all.len().to_string());
    list.children =
        all.into_iter().map(|(a, b)| Node::Element(item.clone().with_attr("ref", Area::Range(a, b).text()))).collect();
    if list.children.is_empty() {
        root.remove_children("mergeCells");
    }
}

/// Where the sheet opens, and what stays in sight while scrolling.
fn change_view(view: &mut Element, columns: &Columns) {
    let corner = |e: &mut Element| {
        if let Some(at) = e.attr("topLeftCell").and_then(CellRef::parse) {
            e.set_attr("topLeftCell", CellRef { col: columns.near(at.col), ..at }.name());
        }
    };
    corner(view);
    view.remove_children("selection");
    let Some(pane) = view.child_mut("pane") else { return };
    corner(pane);
    if !pane.attr("state").is_some_and(|s| s.starts_with("frozen")) {
        return;
    }
    let Some(kept) = pane.attr("xSplit").and_then(|x| x.parse::<u32>().ok()) else { return };
    match columns.among(kept) {
        0 if pane.attr("ySplit").is_none() => view.remove_children("pane"),
        0 => {
            pane.remove_attr("xSplit");
            pane.set_attr("activePane", "bottomLeft");
        }
        now => pane.set_attr("xSplit", now.to_string()),
    }
}

/// Takes out the rules and links in these parts that are about no cell any more.
fn prune(root: &mut Element, parts: &[&str]) {
    root.children.retain_mut(|n| match n {
        Node::Element(e) if parts.iter().any(|p| e.is(p)) => keep(e),
        _ => true,
    });
}

/// Whether an element is still about something, after taking out what is not from inside it.
fn keep(e: &mut Element) -> bool {
    let nowhere = |e: &Element| {
        e.attr("sqref") == Some("")
            || e.attr("ref") == Some("")
            || e.elements().any(|c| c.is("sqref") && c.text().trim().is_empty())
    };
    if nowhere(e) {
        return false;
    }
    let before = e.elements().count();
    e.children.retain_mut(|n| match n {
        Node::Element(c) => keep(c),
        _ => true,
    });
    let after = e.elements().count();
    if after != before && e.attr("count").is_some() {
        e.set_attr("count", after.to_string());
    }
    after == before || after > 0
}

/// Hides columns that have to stay for a formula.
pub fn hide(package: &mut Package, sheet: &str, cols: &BTreeSet<u32>) -> Result<()> {
    let path = path_of(package, sheet)?;
    package.edit(&path, |root| {
        if root.child("cols").is_none() {
            let list = root.sibling("cols");
            let data = root.children.iter().position(|n| matches!(n, Node::Element(e) if e.is("sheetData")));
            root.children.insert(data.unwrap_or(0), Node::Element(list));
        }
        let Some(list) = root.child_mut("cols") else { return };
        let item = list.sibling("col");
        let mut all: Vec<(u32, u32, Element)> = list
            .elements()
            .filter_map(|e| Some((e.attr("min")?.parse().ok()?, e.attr("max")?.parse().ok()?, e.clone())))
            .collect();
        for &col in cols {
            let found = all.iter().position(|(a, b, _)| (*a..=*b).contains(&col));
            let (a, b, like) = match found {
                Some(i) => all.remove(i),
                None => (col, col, item.clone().with_attr("width", "9.14")),
            };
            all.extend((a < col).then(|| (a, col - 1, like.clone())));
            all.extend((col < b).then(|| (col + 1, b, like.clone())));
            all.push((col, col, like.with_attr("hidden", "1")));
        }
        all.sort_by_key(|(a, _, _)| *a);
        list.children = all
            .into_iter()
            .map(|(a, b, e)| Node::Element(e.with_attr("min", a.to_string()).with_attr("max", b.to_string())))
            .collect();
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn added(col: u32, beside: (u32, u32)) -> Columns {
        Columns::Added(Added { col, beside, ..Default::default() })
    }

    fn gone(cols: &[u32]) -> Columns {
        Columns::Gone(cols.iter().copied().collect())
    }

    #[test]
    fn formulas_follow_a_new_column() {
        let c = added(4, (3, 3)); // a new D, after C
        let f = |s| c.formula(s, "Marks", true, At::Outside);
        assert_eq!(f("SUM(B7:E7)+$D$2+C1"), "SUM(B7:F7)+$E$2+C1");
        assert_eq!(f("SUM(B7:C7)"), "SUM(B7:C7)", "as in Excel, a range that ends before it does not grow");
        assert_eq!(f("Other!D1+Marks!D1+SUM(D:E)+COUNTA($5:$5)"), "Other!D1+Marks!E1+SUM(E:F)+COUNTA($5:$5)");
    }

    #[test]
    fn titles_grow_and_neighbours_do_not() {
        let after = added(10, (9, 9));
        assert_eq!(after.sqref("A1:I1 I7:I9 A5:C5"), "A1:J1 I7:I9 A5:C5");
        assert_eq!(after.defined("_xlnm.Print_Area", "Marks!$A$1:$I$14", "Marks"), "Marks!$A$1:$J$14");
        let before = added(1, (1, 1));
        assert_eq!(before.sqref("A1:I1 A7:A9 B2"), "A1:J1 B7:B9 C2");
    }

    #[test]
    fn what_is_left_closes_up() {
        let c = gone(&[2, 4, 5]);
        let f = |s| c.formula(s, "Marks", true, At::Outside);
        assert_eq!(f("SUM(A7:F7)+F1+SUM(D1:F1)+C$2"), "SUM(A7:C7)+C1+SUM(C1:C1)+B$2");
        assert_eq!(c.sqref("D7:E9 A1:F1 B2 F3"), "A1:C1 C3");
        assert_eq!((c.among(3), c.near(4), c.to(4), c.to(6)), (2, 3, None, Some(3)));
    }
}
