//! Cell references, and moving them when a list grows or shrinks or a column comes or goes.
//!
//! A list in a template is one pattern row (plus any old data under it). Filling it puts any
//! number of rows there, so everything that points into or past it has to follow: formulas,
//! merged cells, print areas, tables, pictures.

use formualizer::parse::tokenizer::{TokenStream, TokenSubType, TokenType};

use super::dom::Element;

pub const MAX_ROW: u32 = 1_048_576;
pub const MAX_COL: u32 = 16_384;

/// One-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellRef {
    pub row: u32,
    pub col: u32,
    pub abs_row: bool,
    pub abs_col: bool,
}

pub fn col_name(mut col: u32) -> String {
    let mut out = Vec::new();
    while col > 0 {
        col -= 1;
        out.push(b'A' + (col % 26) as u8);
        col /= 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

pub fn cell_name(row: u32, col: u32) -> String {
    format!("{}{row}", col_name(col))
}

impl CellRef {
    pub fn new(row: u32, col: u32) -> Self {
        Self { row, col, abs_row: false, abs_col: false }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let (abs_col, rest) = strip_dollar(text);
        let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        if letters == 0 || letters > 3 {
            return None;
        }
        let col = parse_col(&rest[..letters])?;
        let (abs_row, digits) = strip_dollar(&rest[letters..]);
        let row = parse_row(digits)?;
        Some(Self { row, col, abs_row, abs_col })
    }

    pub fn name(&self) -> String {
        let d = |abs| if abs { "$" } else { "" };
        format!("{}{}{}{}", d(self.abs_col), col_name(self.col), d(self.abs_row), self.row)
    }
}

fn strip_dollar(text: &str) -> (bool, &str) {
    match text.strip_prefix('$') {
        Some(rest) => (true, rest),
        None => (false, text),
    }
}

fn parse_col(letters: &str) -> Option<u32> {
    if !(1..=3).contains(&letters.len()) || !letters.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let col = letters.bytes().fold(0u32, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A') as u32 + 1);
    (col <= MAX_COL).then_some(col)
}

fn parse_row(digits: &str) -> Option<u32> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|r| (1..=MAX_ROW).contains(r))
}

/// What an address in a formula covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Cell(CellRef),
    Range(CellRef, CellRef),
    /// Whole rows, `$5:$5`: each end's row and whether it is absolute.
    Rows((u32, bool), (u32, bool)),
    /// Whole columns, `$A:$C`, in the same way.
    Cols((u32, bool), (u32, bool)),
}

impl Area {
    pub fn parse(text: &str) -> Option<Self> {
        match text.split_once(':') {
            None => CellRef::parse(text).map(Area::Cell),
            Some((a, b)) => match (CellRef::parse(a), CellRef::parse(b)) {
                (Some(a), Some(b)) => Some(Area::Range(a, b)),
                (None, None) => {
                    let (abs_a, a) = strip_dollar(a);
                    let (abs_b, b) = strip_dollar(b);
                    match (parse_row(a), parse_row(b)) {
                        (Some(a), Some(b)) => Some(Area::Rows((a, abs_a), (b, abs_b))),
                        _ => Some(Area::Cols((parse_col(a)?, abs_a), (parse_col(b)?, abs_b))),
                    }
                }
                _ => None,
            },
        }
    }

    pub fn text(&self) -> String {
        match self {
            Area::Cell(c) => c.name(),
            Area::Range(a, b) => format!("{}:{}", a.name(), b.name()),
            Area::Rows((a, abs_a), (b, abs_b)) => {
                let d = |abs: &bool| if *abs { "$" } else { "" };
                format!("{}{a}:{}{b}", d(abs_a), d(abs_b))
            }
            Area::Cols((a, abs_a), (b, abs_b)) => {
                let d = |abs: &bool| if *abs { "$" } else { "" };
                format!("{}{}:{}{}", d(abs_a), col_name(*a), d(abs_b), col_name(*b))
            }
        }
    }
}

/// `'Sheet 1'!A1` -> (`Some("Sheet 1")`, `A1`, the prefix as written).
fn split_sheet(operand: &str) -> (Option<String>, &str, &str) {
    match operand.rfind('!') {
        None => (None, operand, ""),
        Some(i) => {
            let raw = &operand[..i];
            let name = match raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
                Some(quoted) => quoted.replace("''", "'"),
                None => raw.to_owned(),
            };
            (Some(name), &operand[i + 1..], &operand[..=i])
        }
    }
}

/// Functions that add up or count what they are given: a single cell of the list inside one
/// (`=SUM(H7)`, all there was to select in a template) stands for the whole column of it.
const AGGREGATES: &[&str] = &[
    "SUM",
    "COUNT",
    "COUNTA",
    "COUNTBLANK",
    "AVERAGE",
    "AVERAGEA",
    "MIN",
    "MAX",
    "MEDIAN",
    "PRODUCT",
    "SUBTOTAL",
    "AGGREGATE",
    "COUNTIF",
    "COUNTIFS",
    "SUMIF",
    "SUMIFS",
    "AVERAGEIF",
    "AVERAGEIFS",
    "SUMPRODUCT",
    "STDEV",
    "VAR",
];

/// Rewrites every address in a formula (without its `=`). `f` gets the sheet named with it, the
/// area, and whether it is an argument of an adding-up function; `None` leaves it as written.
pub fn map_formula(formula: &str, mut f: impl FnMut(Option<&str>, Area, bool) -> Option<Area>) -> String {
    let source = format!("={formula}");
    let Ok(tokens) = TokenStream::new(&source) else { return formula.to_owned() };
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    let mut open: Vec<bool> = Vec::new();
    for span in &tokens.spans {
        let Some(value) = source.get(span.start..span.end) else { return formula.to_owned() };
        match (span.token_type, span.subtype) {
            (TokenType::Func, TokenSubType::Open) => {
                let name = value.trim_end_matches('(').trim().to_ascii_uppercase();
                open.push(AGGREGATES.contains(&name.as_str()));
            }
            (TokenType::Paren | TokenType::Array, TokenSubType::Open) => open.push(false),
            (TokenType::Func | TokenType::Paren | TokenType::Array, TokenSubType::Close) => {
                open.pop();
            }
            (TokenType::Operand, TokenSubType::Range) => {
                let (sheet, address, prefix) = split_sheet(value);
                let aggregate = open.last().copied().unwrap_or(false);
                if let Some(new) = Area::parse(address).and_then(|area| f(sheet.as_deref(), area, aggregate)) {
                    out.push_str(source.get(at..span.start).unwrap_or_default());
                    out.push_str(prefix);
                    out.push_str(&new.text());
                    at = span.end;
                }
            }
            _ => {}
        }
    }
    out.push_str(source.get(at..).unwrap_or_default());
    out.strip_prefix('=').map(str::to_owned).unwrap_or(out)
}

/// The formula as it reads when copied `rows` down and `cols` right, as Excel's own copying does.
pub fn translate(formula: &str, rows: i64, cols: i64) -> String {
    let shift = |n: u32, abs: bool, by: i64, max: u32| {
        if abs { n } else { (n as i64 + by).clamp(1, max as i64) as u32 }
    };
    let cell = |c: CellRef| CellRef {
        row: shift(c.row, c.abs_row, rows, MAX_ROW),
        col: shift(c.col, c.abs_col, cols, MAX_COL),
        ..c
    };
    map_formula(formula, |_, area, _| {
        Some(match area {
            Area::Cell(c) => Area::Cell(cell(c)),
            Area::Range(a, b) => Area::Range(cell(a), cell(b)),
            Area::Rows((a, x), (b, y)) => Area::Rows((shift(a, x, rows, MAX_ROW), x), (shift(b, y, rows, MAX_ROW), y)),
            Area::Cols((a, x), (b, y)) => Area::Cols((shift(a, x, cols, MAX_COL), x), (shift(b, y, cols, MAX_COL), y)),
        })
    })
}

/// Whether an address is on a sheet. `named`: the sheet written with it; without one it is on the
/// sheet of its formula, and `here` says whether that is this one.
pub fn is_on(named: Option<&str>, sheet: &str, here: bool) -> bool {
    named.map_or(here, |name| name.to_lowercase() == sheet.to_lowercase())
}

/// Rows or columns of a sheet that go somewhere else, for everything that points at them.
pub trait Moves {
    /// `here`: the formula sits on the sheet that changes, so addresses without a sheet name are
    /// on it too.
    fn formula(&self, formula: &str, sheet: &str, here: bool, at: At) -> String;

    /// Moves a space-separated list of ranges (`sqref`). Empty when all of it is gone.
    fn sqref(&self, sqref: &str) -> String;

    /// A name of the workbook, such as its print area.
    fn defined(&self, _name: &str, formula: &str, sheet: &str) -> String {
        self.formula(formula, sheet, false, At::Outside)
    }

    /// An Excel table on the sheet.
    fn table(&self, root: &mut Element) {
        root.walk_mut(&mut |e| move_attr(e, "ref", self));
    }

    /// The row under the corner of a picture or a note.
    fn row_under(&self, row: u32) -> u32 {
        row
    }

    /// The column under it.
    fn col_under(&self, col: u32) -> u32 {
        col
    }
}

pub fn move_attr(e: &mut Element, name: &str, moves: &(impl Moves + ?Sized)) {
    if let Some(value) = e.attr(name) {
        let moved = moves.sqref(value);
        e.set_attr(name, moved);
    }
}

impl Moves for Plan {
    fn formula(&self, formula: &str, sheet: &str, here: bool, at: At) -> String {
        Plan::formula(self, formula, sheet, here, at)
    }

    fn sqref(&self, sqref: &str) -> String {
        Plan::sqref(self, sqref)
    }

    fn row_under(&self, row: u32) -> u32 {
        if row > self.block.end() { self.outside(row) } else { row }
    }
}

/// The part of a template sheet that repeats, in template rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// First row of a heading repeated above every group.
    pub head: Option<u32>,
    /// The pattern: this row is written once per entry.
    pub row: u32,
    /// Last row of old data, replaced along with the pattern. At least `row`.
    pub last: u32,
    /// Last row of a subtotal repeated under every group.
    pub foot: Option<u32>,
}

impl Block {
    pub fn start(&self) -> u32 {
        self.head.unwrap_or(self.row)
    }

    pub fn end(&self) -> u32 {
        self.foot.unwrap_or(self.last)
    }

    pub fn is_valid(&self) -> bool {
        self.row >= 1
            && self.last >= self.row
            && self.last <= MAX_ROW
            && self.head.is_none_or(|h| h >= 1 && h < self.row)
            && self.foot.is_none_or(|f| f > self.last && f <= MAX_ROW)
    }
}

/// Where one group's rows are written.
#[derive(Debug, Clone, Copy)]
pub struct Placed {
    pub head: u32,
    pub data: u32,
    /// At least 1: an empty list keeps one blank row, so totals still have something to add up.
    pub count: u32,
    pub foot: u32,
}

/// Where every row of the template goes.
#[derive(Debug, Clone)]
pub struct Plan {
    pub block: Block,
    pub groups: Vec<Placed>,
    pub shift: i64,
}

/// Where the formula or range being moved is itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    Outside,
    /// In the heading or subtotal of a group.
    Group(usize),
    /// In the entry written to this row.
    Entry(usize, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    First,
    Last,
}

impl Plan {
    /// `counts`: the entries of each group; no groups is one group without entries.
    pub fn new(block: Block, counts: &[u32]) -> Self {
        let head = block.row - block.start();
        let foot = block.end() - block.last;
        let mut row = block.start();
        let groups: Vec<Placed> = (if counts.is_empty() { &[0][..] } else { counts })
            .iter()
            .map(|&n| {
                let count = n.max(1);
                let placed = Placed { head: row, data: row + head, count, foot: row + head + count };
                row += head + count + foot;
                placed
            })
            .collect();
        Self { block, groups, shift: row as i64 - (block.end() as i64 + 1) }
    }

    pub fn last_row(&self) -> u32 {
        (self.block.end() as i64 + self.shift) as u32
    }

    fn row(&self, r: u32, abs: bool, at: At, side: Side) -> u32 {
        let b = &self.block;
        if r < b.start() {
            return r;
        }
        if r > b.end() {
            return (r as i64 + self.shift).clamp(1, MAX_ROW as i64) as u32;
        }
        let group = match (at, side) {
            (At::Group(g) | At::Entry(g, _), _) => &self.groups[g],
            (At::Outside, Side::First) => &self.groups[0],
            (At::Outside, Side::Last) => &self.groups[self.groups.len() - 1],
        };
        if r < b.row {
            group.head + (r - b.start())
        } else if r > b.last {
            group.foot + (r - b.last - 1)
        } else {
            match (at, side) {
                (At::Entry(_, own), _) if !abs && r == b.row => own,
                (_, Side::First) => group.data,
                (_, Side::Last) => group.data + group.count - 1,
            }
        }
    }

    fn in_data(&self, r: u32) -> bool {
        (self.block.row..=self.block.last).contains(&r)
    }

    pub fn area(&self, area: Area, at: At, aggregate: bool) -> Area {
        let cell = |c: CellRef, side| CellRef { row: self.row(c.row, c.abs_row, at, side), ..c };
        match area {
            Area::Cell(c) if aggregate && self.in_data(c.row) && !matches!(at, At::Entry(..)) => {
                let (a, b) = (cell(c, Side::First), cell(c, Side::Last));
                if a.row == b.row { Area::Cell(a) } else { Area::Range(a, b) }
            }
            Area::Cell(c) => Area::Cell(cell(c, Side::First)),
            Area::Range(a, b) => {
                let (a, b) =
                    if a.row <= b.row { (a, b) } else { (CellRef { row: b.row, ..a }, CellRef { row: a.row, ..b }) };
                Area::Range(cell(a, Side::First), cell(b, Side::Last))
            }
            Area::Rows((a, x), (b, y)) => {
                Area::Rows((self.row(a, x, at, Side::First), x), (self.row(b, y, at, Side::Last), y))
            }
            Area::Cols(..) => area,
        }
    }

    /// Moves the addresses of a formula. `here`: the formula sits on the sheet being filled, so
    /// addresses without a sheet name are on it too.
    pub fn formula(&self, formula: &str, sheet: &str, here: bool, at: At) -> String {
        map_formula(formula, |named, area, aggregate| is_on(named, sheet, here).then(|| self.area(area, at, aggregate)))
    }

    /// Moves a space-separated list of ranges (`sqref`), seen from outside the list.
    pub fn sqref(&self, sqref: &str) -> String {
        sqref
            .split_whitespace()
            .map(|r| match Area::parse(r) {
                Some(Area::Cell(c)) if self.in_data(c.row) => {
                    let moved = self.area(Area::Range(c, c), At::Outside, false);
                    match moved {
                        Area::Range(a, b) if a == b => a.name(),
                        moved => moved.text(),
                    }
                }
                Some(area) => self.area(area, At::Outside, false).text(),
                None => r.to_owned(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Where a row outside the list went; rows of the list stay at its start.
    pub fn outside(&self, r: u32) -> u32 {
        self.row(r, true, At::Outside, Side::First)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Block = Block { head: None, row: 7, last: 7, foot: None };

    #[test]
    fn names_columns() {
        for (n, s) in [(1, "A"), (26, "Z"), (27, "AA"), (702, "ZZ"), (703, "AAA"), (16384, "XFD")] {
            assert_eq!(col_name(n), s);
            assert_eq!(CellRef::parse(&format!("{s}5")).unwrap().col, n);
        }
        assert_eq!(CellRef::parse("SUM"), None);
        assert_eq!(CellRef::parse("XFE1"), None);
        assert_eq!(CellRef::parse("$B$12").unwrap().name(), "$B$12");
    }

    #[test]
    fn a_total_under_the_list_covers_every_entry() {
        let plan = Plan::new(BLOCK, &[5]);
        assert_eq!(plan.shift, 4);
        let f = |s| plan.formula(s, "Marks", true, At::Outside);
        assert_eq!(f("SUM(H7:H7)"), "SUM(H7:H11)");
        assert_eq!(f("SUM(H6:H7)"), "SUM(H6:H11)");
        assert_eq!(f("SUM(H7)"), "SUM(H7:H11)");
        assert_eq!(f("H7*2"), "H7*2");
        assert_eq!(f("H9+Marks!H9+Other!H9"), "H13+Marks!H13+Other!H9");
        assert_eq!(f("\"H9\"&H3"), "\"H9\"&H3");
        assert_eq!(f("IF(COUNTA(C7)>0,B12,\"\")"), "IF(COUNTA(C7:C11)>0,B16,\"\")");
    }

    #[test]
    fn a_formula_in_the_row_follows_its_own_row() {
        let plan = Plan::new(Block { last: 33, ..BLOCK }, &[3]);
        assert_eq!(plan.shift, -24);
        let f = |s| plan.formula(s, "Marks", true, At::Entry(0, 8));
        assert_eq!(f("SUM(K7:T7)"), "SUM(K8:T8)");
        assert_eq!(f("RANK(U7,$U$7:$U$33)"), "RANK(U8,$U$7:$U$9)");
        assert_eq!(f("SUM(H$7:H7)"), "SUM(H$7:H8)");
        assert_eq!(f("U7*$B$3+C40"), "U8*$B$3+C16");
    }

    #[test]
    fn groups_keep_to_themselves() {
        let block = Block { head: Some(6), row: 7, last: 7, foot: Some(8) };
        let plan = Plan::new(block, &[2, 3]);
        // 6 head, 7-8 data, 9 foot, 10 head, 11-13 data, 14 foot; row 9 of the template is now 15.
        assert_eq!(plan.shift, 6);
        assert_eq!(plan.formula("SUM(H7:H7)", "S", true, At::Group(0)), "SUM(H7:H8)");
        assert_eq!(plan.formula("SUM(H7:H7)", "S", true, At::Group(1)), "SUM(H11:H13)");
        assert_eq!(plan.formula("SUM(H7:H7)", "S", true, At::Outside), "SUM(H7:H13)");
        assert_eq!(plan.formula("H9", "S", true, At::Outside), "H15");
        assert_eq!(plan.formula("H8", "S", true, At::Entry(1, 12)), "H14");
    }

    #[test]
    fn an_empty_list_keeps_a_row() {
        let plan = Plan::new(BLOCK, &[]);
        assert_eq!(plan.shift, 0);
        assert_eq!(plan.formula("SUM(H7:H7)", "S", true, At::Outside), "SUM(H7:H7)");
    }

    #[test]
    fn moves_ranges_and_whole_rows() {
        let plan = Plan::new(BLOCK, &[4]);
        assert_eq!(plan.sqref("X7 A1:B2 C9"), "X7:X10 A1:B2 C12");
        assert_eq!(plan.formula("$5:$5", "S", true, At::Outside), "$5:$5");
        assert_eq!(plan.formula("'It''s'!$A$1:$U$12", "It's", false, At::Outside), "'It''s'!$A$1:$U$15");
    }

    #[test]
    fn copies_formulas_like_excel() {
        assert_eq!(translate("SUM(K7:T7)*$B$1+C$2", 3, 1), "SUM(L10:U10)*$B$1+D$2");
        assert_eq!(translate("IF(A1=\"B2\",मूल्य,0)", 1, 0), "IF(A2=\"B2\",मूल्य,0)");
        assert_eq!(translate("SUM(B:B)+COUNTA($A:$C)", 1, 1), "SUM(C:C)+COUNTA($A:$C)");
    }
}
