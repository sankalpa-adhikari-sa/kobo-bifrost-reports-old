//! Finds the blanks of a Word template, and the parts of it that are there several times: ten rows
//! with the same blanks, or a section for each of five programmes. Such a part is a pattern to
//! write as often as needed, whatever number of copies the template has.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::bs_date::{to_ascii_digits, to_nepali_digits};
use crate::error::{Error, Result};
use crate::xlsx::Package;
use crate::xlsx::dom::{Document, Element, Node};

/// Stand in the tree for what the template says, until it is filled.
pub(super) const PART: &str = "app:part";
pub(super) const COPY: &str = "app:copy";
pub(super) const PICTURE: &str = "app:picture";
/// In place of a tab or a line break in a paragraph's text.
pub(super) const GAP: char = '\u{1}';
/// A blank in a text is one letter that no text has: this one plus the blank's number.
const MARK: u32 = 0xF_0000;

static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[[^\[\]\x01]{1,300}\]").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new("[0-9०-९]+").unwrap());

#[derive(Debug, Clone, Default)]
pub struct Blank {
    /// The parts it is in and its name: `नाम|पद`. Blanks with the same one get the same text.
    pub id: String,
    /// As the template has it, without the brackets.
    pub name: String,
    /// The part it is in.
    pub part: Option<String>,
    pub picture: bool,
    /// Whole sentences are expected.
    pub long: bool,
    /// What its content control offers.
    pub choices: Vec<String>,
    /// How it is worked out, as the tag of its content control says: `=[cost]*50%`.
    pub sum: Option<String>,
    /// The heading of its table column, and what its row is about: the words left of it.
    pub column: String,
    pub row: String,
    /// Which number in its name goes up from copy to copy: `programme 1`, `programme 2`.
    counts: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Part {
    pub id: String,
    /// The part around it.
    pub part: Option<String>,
    /// Rows of a table, not paragraphs.
    pub rows: bool,
    /// How often the template has it.
    pub copies: usize,
    /// It has other parts in it.
    pub nested: bool,
    /// Which of its numbers go up from copy to copy.
    counts: Vec<usize>,
}

pub struct Template {
    pub(super) package: Package,
    /// The text itself, then headers and footers.
    pub(super) stories: Vec<(String, Document)>,
    pub blanks: Vec<Blank>,
    pub parts: Vec<Part>,
}

impl Template {
    pub fn open(bytes: &[u8]) -> Result<Self> {
        let package = Package::open(bytes)?;
        let mut reader = Reader::default();
        let mut stories = stories(&package)?;
        for (_, document) in &mut stories {
            let body = document.root.child("body").is_some();
            let place = if body { document.root.child_mut("body").unwrap() } else { &mut document.root };
            let nodes = std::mem::take(&mut place.children);
            place.children = reader.list(nodes, &Around { repeats: body, ..Default::default() });
        }
        Ok(Self { package, stories, blanks: reader.blanks, parts: reader.parts })
    }

    /// All it says, with the names of its blanks in brackets.
    pub fn words(&self) -> String {
        let mut out = String::new();
        for (_, document) in &self.stories {
            for c in own_text(&document.root.children, true).chars() {
                match blank_of(c).and_then(|n| self.blanks.get(n)) {
                    Some(blank) => out.push_str(&format!("[{}]", blank.name)),
                    None => out.push(if c == GAP { '\t' } else { c }),
                }
            }
        }
        out.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
    }

    pub fn extension(&self) -> &'static str {
        if self.package.has_macros() { "docm" } else { "docx" }
    }

    /// Mostly in the script of Nepali, which Hindi and others have too.
    pub fn is_devanagari(&self) -> bool {
        let text = own_text(&self.stories[0].1.root.children, true);
        let letters = text.chars().filter(|c| ('\u{900}'..='\u{97f}').contains(c)).count();
        letters * 3 > text.chars().filter(|c| c.is_alphabetic()).count()
    }

    /// "And" in the language it is in, as far as the app knows it.
    pub fn and(&self) -> Option<&'static str> {
        if self.is_devanagari() {
            return Some(" तथा ");
        }
        let text = own_text(&self.stories[0].1.root.children, true).to_lowercase();
        let english = text.split(|c: char| !c.is_alphanumeric()).any(|w| ["the", "of", "and"].contains(&w));
        english.then_some(" and ")
    }
}

/// The text of a Word file itself, then its headers and footers, with their places in the file.
pub(super) fn stories(package: &Package) -> Result<Vec<(String, Document)>> {
    let main = package.document_path()?;
    let mut paths = vec![main.clone()];
    let links = package.relationships(&main)?;
    paths.extend(links.into_iter().filter(|r| ["header", "footer"].contains(&r.kind.as_str())).map(|r| r.target));
    paths.dedup();
    let read = |path: String| {
        let document = package.document(&path)?;
        if !document.root.name.starts_with("w:") {
            return Err(Error::bad_template("it was made by another program. Open it in Word, save it, and try again"));
        }
        Ok((path, document))
    };
    paths.into_iter().map(read).collect()
}

/// Where in the template the reader is.
#[derive(Clone, Default)]
struct Around {
    /// What the ids of blanks here start with.
    within: String,
    part: Option<String>,
    /// The headings of the table's columns, for its rows.
    columns: Option<Vec<String>>,
    column: String,
    row: String,
    /// Not in headers: what is there twice belongs there twice.
    repeats: bool,
}

#[derive(Default)]
struct Reader {
    blanks: Vec<Blank>,
    parts: Vec<Part>,
    /// The cell it is in, and the first cell of each blank in this table.
    cell: usize,
    seen: HashMap<String, usize>,
}

impl Reader {
    /// Paragraphs and tables, or the rows of a table.
    fn list(&mut self, nodes: Vec<Node>, around: &Around) -> Vec<Node> {
        let patterns: Vec<String> = nodes.iter().map(pattern).collect();
        let mut out = Vec::with_capacity(nodes.len());
        let mut at = 0;
        while at < nodes.len() {
            let found = if around.repeats { repeats(&patterns[at..]) } else { None };
            let single = || (around.repeats && around.columns.is_some() && is_entry(&nodes[at])).then_some((1, 1));
            match found.or_else(single) {
                // The whole of what it was asked about is one copy: look inside.
                Some((size, copies))
                    if size * copies <= nodes.len() - at
                        && !(size == nodes.len() && copies == 1 && around.part.is_some()) =>
                {
                    out.push(self.part(&nodes[at..at + size * copies], size, around));
                    at += size * copies;
                }
                _ => {
                    out.push(self.node(nodes[at].clone(), around));
                    at += 1;
                }
            }
        }
        out
    }

    fn part(&mut self, nodes: &[Node], size: usize, around: &Around) -> Node {
        let copies: Vec<&[Node]> = nodes.chunks(size).collect();
        let first = own_text(copies[0], true);
        let name = brackets(&first).next().map_or("picture".into(), |r| clean(&first[r]));
        let taken = |id: &str| self.parts.iter().any(|p| p.id == id);
        let id = (1..)
            .map(|n| if n == 1 { format!("{}{name}", around.within) } else { format!("{}{name}#{n}", around.within) })
            .find(|id| !taken(id))
            .unwrap_or_default();
        let index = self.parts.len();
        let rows = around.columns.is_some();
        self.parts.push(Part {
            id: id.clone(),
            part: around.part.clone(),
            rows,
            copies: copies.len(),
            ..Default::default()
        });

        let inner = Around { within: format!("{id}|"), part: Some(id), ..around.clone() };
        let mine = self.blanks.len();
        let read = self.list(copies[0].to_vec(), &inner);
        self.parts[index].nested = self.parts.len() > index + 1;

        // The other copies are read only to see which numbers go up.
        let others: Vec<(Vec<Blank>, Vec<Node>)> = copies[1..]
            .iter()
            .map(|c| {
                let mut other = Reader::default();
                let nodes = other.list(c.to_vec(), &inner);
                (other.blanks, nodes)
            })
            .collect();
        for (i, blank) in self.blanks[mine..].iter_mut().enumerate() {
            let names: Vec<&str> = others.iter().filter_map(|(b, _)| Some(b.get(i)?.name.as_str())).collect();
            blank.counts = counting(&blank.name, &names).first().copied();
        }
        let texts: Vec<String> = others.iter().map(|(_, n)| own_text(n, true)).collect();
        let text = own_text(&read, true);
        self.parts[index].counts = match texts.is_empty() {
            // A row on its own, with a number in front.
            true => vec![0],
            false => counting(&text, &texts.iter().map(String::as_str).collect::<Vec<_>>()),
        };

        let copy = |nodes: Vec<Node>| Node::Element(Element { children: nodes, ..Element::new(COPY) });
        let mut children = vec![copy(read)];
        children.extend(copies[1..].iter().map(|c| copy(c.to_vec())));
        Node::Element(Element { children, ..Element::new(PART).with_attr("n", index.to_string()) })
    }

    fn node(&mut self, node: Node, around: &Around) -> Node {
        let Node::Element(mut e) = node else { return node };
        match e.name.as_str() {
            "w:p" => self.paragraph(&mut e, around),
            "w:tbl" => {
                let mut columns = e.elements().find(|r| r.name == "w:tr").map(cell_texts).unwrap_or_default();
                // Then the first row is no heading.
                if columns.iter().any(|c| brackets(c).next().is_some()) {
                    columns.clear();
                }
                let inner = Around { columns: Some(columns), ..around.clone() };
                let outside = (self.cell, std::mem::take(&mut self.seen));
                e.children = self.list(std::mem::take(&mut e.children), &inner);
                (self.cell, self.seen) = outside;
            }
            "w:tr" => {
                let columns = around.columns.clone().unwrap_or_default();
                let texts = cell_texts(&e);
                self.cells(&mut e, around, &columns, &texts, &mut 0);
            }
            _ => e.children = self.list(std::mem::take(&mut e.children), &Around { columns: None, ..around.clone() }),
        }
        Node::Element(e)
    }

    /// The cells of a row, also those inside a content control.
    fn cells(&mut self, e: &mut Element, around: &Around, columns: &[String], texts: &[String], n: &mut usize) {
        for child in e.elements_mut() {
            if child.name == "w:tc" {
                let words = |t: &&String| t.chars().any(char::is_alphabetic) && brackets(t).next().is_none();
                let row = texts[..(*n).min(texts.len())].iter().rev().find(words).cloned().unwrap_or_default();
                // Two columns are a word and what belongs to it, not a list.
                let named = columns.len() == 2 && !row.is_empty();
                let column = columns.get(*n).filter(|_| !named).cloned().unwrap_or_default();
                let inner = Around { columns: None, column, row, ..around.clone() };
                self.cell += 1;
                child.children = self.list(std::mem::take(&mut child.children), &inner);
                *n += 1;
            } else if child.name.starts_with("w:sdt") && child.name != "w:sdtPr" {
                self.cells(child, around, columns, texts, n);
            }
        }
    }

    fn paragraph(&mut self, p: &mut Element, around: &Around) {
        self.pictures(p, around, None);
        let text = own_text(std::slice::from_ref(&Node::Element(p.clone())), false);
        let mut found: Vec<(Range<usize>, String)> = brackets(&text).map(|r| (r.clone(), clean(&text[r]))).collect();
        let mut controls = Vec::new();
        open_controls(p, &mut 0, &mut controls);
        for Control { range, name, .. } in &controls {
            // A control that shows its hint, "Click to enter text", is a blank as a whole.
            if !found.iter().any(|(r, _)| r.start < range.end && range.start < r.end) && !range.is_empty() {
                found.push((range.clone(), clean(name)));
            }
        }
        found.sort_by_key(|(r, _)| r.start);
        let mut changes = Vec::new();
        for (range, name) in found {
            let control = controls.iter().find(|c| c.range.start <= range.start && range.end <= c.range.end);
            let (choices, sum) = control.map(|c| (c.choices.clone(), c.sum.clone())).unwrap_or_default();
            let long = choices.is_empty() && (name.chars().count() > 24 || name.contains("लेख्नु"));
            let mark = char::from_u32(MARK + self.blanks.len() as u32).unwrap_or(' ');
            let blank = self.blank(name, around);
            self.blanks.push(Blank { long, choices, sum, ..blank });
            changes.push((range, mark.to_string()));
        }
        replace(p, &changes);
        // Text boxes have paragraphs of their own.
        let inner = Around { columns: None, ..around.clone() };
        in_boxes(p, &mut |list| list.children = self.list(std::mem::take(&mut list.children), &inner));
    }

    fn blank(&mut self, name: String, around: &Around) -> Blank {
        let mut id = format!("{}{name}", around.within);
        // "Number" in two cells of a table is about two things, but the date of the letter stays
        // the same where people sign.
        let said_before = !self.seen.contains_key(&id) && self.blanks.iter().any(|b| b.id == id);
        if self.cell > 0 && !said_before {
            let cell = self.cell;
            let free = |id: &String| self.seen.get(id).is_none_or(|c| *c == cell);
            id = (1..).map(|n| if n == 1 { id.clone() } else { format!("{id}#{n}") }).find(free).unwrap_or_default();
            self.seen.insert(id.clone(), cell);
        }
        Blank {
            id,
            name,
            part: around.part.clone(),
            column: around.column.clone(),
            row: around.row.clone(),
            ..Default::default()
        }
    }

    /// Any picture can give its place to a photo.
    fn pictures(&mut self, e: &mut Element, around: &Around, control: Option<&str>) {
        let title =
            (e.name == "w:sdt").then(|| Some(e.child("sdtPr")?.child("alias")?.attr("w:val")?.to_owned())).flatten();
        let control = title.as_deref().or(control);
        for child in e.elements_mut() {
            if child.name == "w:drawing" {
                if !is_picture(child) {
                    continue;
                }
                let before = self.blanks.iter().filter(|b| b.picture && b.part == around.part).count();
                let id = if before == 0 { "picture".into() } else { format!("picture {}", before + 1) };
                let index = self.blanks.len();
                self.blanks.push(Blank {
                    id: format!("{}{id}", around.within),
                    name: control.map(clean).unwrap_or_default(),
                    part: around.part.clone(),
                    picture: true,
                    ..Default::default()
                });
                let drawing = std::mem::take(child);
                *child = Element::new(PICTURE).with_attr("n", index.to_string()).with_child(drawing);
            } else if child.name != "w:txbxContent" && child.name != "mc:Fallback" {
                self.pictures(child, around, control);
            }
        }
    }
}

/// Calls `f` for the text boxes in a paragraph.
fn in_boxes(e: &mut Element, f: &mut impl FnMut(&mut Element)) {
    for child in e.elements_mut() {
        if child.name == "w:txbxContent" { f(child) } else { in_boxes(child, f) }
    }
}

pub(super) fn is_picture(drawing: &Element) -> bool {
    fn has(e: &Element, name: &str) -> bool {
        e.is(name) || e.elements().any(|c| has(c, name))
    }
    has(drawing, "blip") && !has(drawing, "txbxContent")
}

/// The number of the blank that a letter stands for.
pub(super) fn blank_of(c: char) -> Option<usize> {
    let n = (c as u32).checked_sub(MARK)?;
    (n < 0xFFFE).then_some(n as usize)
}

impl Blank {
    /// What to show while nobody filled it: its name with the number of this copy.
    pub(super) fn text(&self, copy: usize) -> String {
        match self.counts {
            Some(n) => format!("[{}]", count_up(&self.name, &[n], copy)),
            None => format!("[{}]", self.name),
        }
    }
}

impl Part {
    /// Gives a copy its numbers. The number that stands in front of a row comes back.
    pub(super) fn count(&self, nodes: &mut [Node], copy: usize) {
        let mut seen = 0;
        each_paragraph(nodes, &mut |p| {
            let text = own_text(std::slice::from_ref(&Node::Element(p.clone())), false);
            let mut changes = Vec::new();
            for m in NUMBER.find_iter(&text) {
                if copy > 0 && self.counts.contains(&seen) {
                    changes.push((m.range(), raised(m.as_str(), copy)));
                }
                seen += 1;
            }
            replace(p, &changes);
        });
    }

    /// Its numbers like `5.1`, as (5, the last of them in the template).
    pub(super) fn numbering(&self, nodes: &[Node]) -> Vec<(usize, usize)> {
        let text = own_text(nodes, true);
        let numbers: Vec<regex::Match> = NUMBER.find_iter(&text).collect();
        let value = |m: &regex::Match| to_ascii_digits(m.as_str()).parse::<usize>().ok();
        let of = |n: &usize| {
            let (before, last) = (numbers.get(n.checked_sub(1)?)?, numbers.get(*n)?);
            (&text[before.end()..last.start()] == ".").then_some((value(before)?, value(last)? + self.copies - 1))
        };
        let mut out: Vec<(usize, usize)> = self.counts.iter().filter_map(of).collect();
        out.dedup();
        out
    }

    /// The first number that goes up, for the first copy: rows seldom start at another than 1.
    pub(super) fn first_number(&self, nodes: &[Node]) -> usize {
        let text = own_text(nodes, true);
        let first = self.counts.first().and_then(|n| NUMBER.find_iter(&text).nth(*n));
        first.and_then(|m| to_ascii_digits(m.as_str()).parse().ok()).unwrap_or(1)
    }
}

pub(super) fn each_paragraph(nodes: &mut [Node], f: &mut impl FnMut(&mut Element)) {
    for node in nodes {
        if let Node::Element(e) = node {
            if e.name == "w:p" {
                f(e);
            }
            each_paragraph(&mut e.children, f);
        }
    }
}

/// Which numbers of a text go up by one from copy to copy.
fn counting(first: &str, others: &[&str]) -> Vec<usize> {
    let numbers = |t: &str| -> Vec<u64> {
        NUMBER.find_iter(t).map(|m| to_ascii_digits(m.as_str()).parse().unwrap_or(u64::MAX / 2)).collect()
    };
    if others.is_empty() {
        return vec![];
    }
    let others: Vec<Vec<u64>> = others.iter().map(|t| numbers(t)).collect();
    let goes_up = |i: usize, n: u64| others.iter().enumerate().all(|(k, o)| o.get(i) == Some(&(n + k as u64 + 1)));
    numbers(first).into_iter().enumerate().filter(|(i, n)| goes_up(*i, *n)).map(|(i, _)| i).collect()
}

fn count_up(text: &str, counts: &[usize], copy: usize) -> String {
    let mut n = 0;
    NUMBER
        .replace_all(text, |c: &regex::Captures| {
            n += 1;
            if counts.contains(&(n - 1)) { raised(&c[0], copy) } else { c[0].to_owned() }
        })
        .into_owned()
}

/// `०९` raised by one is `१०`.
fn raised(number: &str, by: usize) -> String {
    let plain = to_ascii_digits(number);
    let next = format!("{:0width$}", plain.parse::<u64>().unwrap_or(0) + by as u64, width = plain.len());
    if plain == number { next } else { to_nepali_digits(&next) }
}

/// After sections 5.1 to 5.3 in place of the template's five, 5.6 is 5.4: `(5, 5)` moves by -2.
pub(super) fn renumber(p: &mut Element, moved: &[((usize, usize), isize)]) {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:^\s*|(?:तालिका|चित्र|तस्बिर|खण्ड|बुँदा|table|figure|section)\s*)([0-9०-९]+)\.([0-9०-९]+)")
            .unwrap()
    });
    let text = own_text(std::slice::from_ref(&Node::Element(p.clone())), false);
    let value = |t: &str| to_ascii_digits(t).parse::<usize>().unwrap_or_default();
    let mut changes = Vec::new();
    for c in HEADING.captures_iter(&text) {
        let (Some(section), Some(last)) = (c.get(1), c.get(2)) else { continue };
        let after = text[last.end()..].chars().next();
        // A date or a longer code is something else.
        if after == Some('.') && text[last.end() + 1..].starts_with(|c: char| c.is_numeric()) {
            continue;
        }
        let of =
            |((s, end), _): &&((usize, usize), isize)| *s == value(section.as_str()) && value(last.as_str()) > *end;
        if let Some((_, by)) = moved.iter().find(of) {
            let new = value(last.as_str()).saturating_add_signed(*by).to_string();
            let nepali = last.as_str().starts_with(|c: char| !c.is_ascii());
            changes.push((last.range(), if nepali { to_nepali_digits(&new) } else { new }));
        }
    }
    replace(p, &changes);
}

/// The blanks in a text, brackets included.
fn brackets(text: &str) -> impl Iterator<Item = Range<usize>> {
    BRACKETS.find_iter(text).map(|m| m.range()).filter(|r| {
        // Not a reference [1] or a box to tick [x].
        let inside = text[r.start + 1..r.end - 1].trim();
        inside.chars().count() > 1 && inside.chars().any(char::is_alphabetic)
    })
}

pub(super) fn clean(name: &str) -> String {
    let name = name.strip_prefix('[').and_then(|n| n.strip_suffix(']')).unwrap_or(name).replace(['|', '@'], "/");
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A piece of a paragraph's text, in the order it is read. `f` also gets a run's tabs and breaks.
fn pieces<'a>(e: &'a Element, f: &mut impl FnMut(&'a Element)) {
    for child in e.elements() {
        match child.name.as_str() {
            "w:t" | "w:tab" | "w:br" | "w:cr" => f(child),
            // Tab stops are not tabs, and deleted text is not text.
            "w:pPr"
            | "w:rPr"
            | "w:sdtPr"
            | "w:p"
            | "w:tbl"
            | "w:del"
            | PICTURE
            | "w:drawing"
            | "w:pict"
            | "mc:AlternateContent" => {}
            _ => pieces(child, f),
        }
    }
}

/// The text of paragraphs, one after another; with `deep` also that of the ones inside.
pub(super) fn own_text(nodes: &[Node], deep: bool) -> String {
    fn add(e: &Element, deep: bool, out: &mut String) {
        if e.name == "w:p" {
            pieces(e, &mut |piece| match piece.name.as_str() {
                "w:t" => piece.children.iter().for_each(|n| {
                    if let Node::Text(t) = n {
                        out.push_str(t);
                    }
                }),
                _ => out.push(GAP),
            });
            if !deep {
                return;
            }
            out.push('\n');
        }
        e.elements().for_each(|c| add(c, deep, out));
    }
    let mut out = String::new();
    for node in nodes {
        if let Node::Element(e) = node {
            add(e, deep, &mut out);
        }
    }
    out
}

/// Writes other texts in place of ranges of a paragraph's text. A text that was spread over
/// several runs takes the look of the first.
pub(super) fn replace(p: &mut Element, changes: &[(Range<usize>, String)]) {
    fn walk(e: &mut Element, at: &mut usize, changes: &[(Range<usize>, String)]) {
        for child in e.elements_mut() {
            match child.name.as_str() {
                "w:t" => {
                    let old = child.text();
                    let (start, end) = (*at, *at + old.len());
                    *at = end;
                    let mut new = String::new();
                    let mut from = start;
                    for (range, text) in changes.iter().filter(|(r, _)| r.start < end && start < r.end) {
                        new.push_str(&old[from.max(start) - start..range.start.max(from) - start]);
                        if range.start >= start {
                            new.push_str(text);
                        }
                        from = range.end.min(end);
                    }
                    new.push_str(&old[from - start..]);
                    if new != old {
                        child.set_attr("xml:space", "preserve");
                        child.set_text(new);
                    }
                }
                "w:tab" | "w:br" | "w:cr" => *at += GAP.len_utf8(),
                "w:pPr"
                | "w:rPr"
                | "w:sdtPr"
                | "w:p"
                | "w:tbl"
                | "w:del"
                | PICTURE
                | "w:drawing"
                | "w:pict"
                | "mc:AlternateContent" => {}
                _ => walk(child, at, changes),
            }
        }
    }
    if !changes.is_empty() {
        walk(p, &mut 0, changes);
    }
}

/// A content control that still shows its hint.
struct Control {
    range: Range<usize>,
    name: String,
    choices: Vec<String>,
    sum: Option<String>,
}

fn open_controls(e: &Element, at: &mut usize, out: &mut Vec<Control>) {
    for child in e.elements() {
        match child.name.as_str() {
            "w:t" => *at += child.text().len(),
            "w:tab" | "w:br" | "w:cr" => *at += GAP.len_utf8(),
            "w:pPr"
            | "w:rPr"
            | "w:sdtPr"
            | "w:p"
            | "w:tbl"
            | "w:del"
            | PICTURE
            | "w:drawing"
            | "w:pict"
            | "mc:AlternateContent" => {}
            "w:sdt" => {
                let start = *at;
                open_controls(child, at, out);
                let Some(about) = child.child("sdtPr").filter(|p| p.child("showingPlcHdr").is_some()) else { continue };
                let list = about.child("comboBox").or_else(|| about.child("dropDownList"));
                let choices = list
                    .into_iter()
                    .flat_map(Element::elements)
                    .filter_map(|i| i.attr("w:displayText").or(i.attr("w:value")))
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
                    .collect();
                let says = |name: &str| about.child(name).and_then(|a| a.attr("w:val"));
                let sum = says("tag").and_then(|t| t.trim().strip_prefix('=')).map(|t| t.trim().to_owned());
                let title = says("alias").or(says("tag").filter(|_| sum.is_none()));
                let name = title
                    .map_or_else(|| child.child("sdtContent").map(Element::text).unwrap_or_default(), str::to_owned);
                out.push(Control { range: start..*at, name, choices, sum });
            }
            _ => open_controls(child, at, out),
        }
    }
}

/// What makes two parts of a template the same: their words and blanks, whatever their numbers.
fn pattern(node: &Node) -> String {
    fn add(e: &Element, out: &mut String) {
        match e.name.as_str() {
            "w:p" => {
                let text = own_text(std::slice::from_ref(&Node::Element(e.clone())), false);
                out.push_str(&NUMBER.replace_all(&text, "#"));
                out.push('\n');
            }
            "w:drawing" => out.push(if is_picture(e) { '\u{2}' } else { '\u{3}' }),
            // Its other version, for older programs.
            "mc:Fallback" => return,
            "w:tbl" | "w:tr" | "w:tc" => out.push('\u{4}'),
            _ => {}
        }
        e.elements().for_each(|c| add(c, out));
    }
    let mut out = String::new();
    if let Node::Element(e) = node {
        add(e, &mut out);
    }
    out
}

/// Whether the same thing is there several times from here on: how many nodes it is, and how often.
fn repeats(patterns: &[String]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for size in 1..=(patterns.len() / 2).min(80) {
        let unit = &patterns[..size];
        let copies = patterns.chunks_exact(size).take_while(|c| *c == unit).count();
        let longer = best.is_none_or(|(s, c)| size * copies > s * c);
        if copies > 1 && longer && unit.iter().any(|p| brackets(p).next().is_some()) {
            best = Some((size, copies));
        }
    }
    best
}

/// One row that is meant to be repeated: a number, and nothing but blanks in the other cells.
fn is_entry(row: &Node) -> bool {
    let Node::Element(row) = row else { return false };
    if row.name != "w:tr" {
        return false;
    }
    let cells = cell_texts(row);
    let number = |t: &String| {
        NUMBER.find(t.trim().trim_end_matches('.')).is_some_and(|m| m.len() == t.trim().trim_end_matches('.').len())
    };
    cells.len() > 1
        && cells.first().is_some_and(number)
        && cells[1..].iter().all(|t| t.trim().is_empty() || brackets(t).next().is_some())
        && cells[1..].iter().any(|t| brackets(t).next().is_some())
}

fn cell_texts(row: &Element) -> Vec<String> {
    let mut out = Vec::new();
    for e in row.elements() {
        match e.name.as_str() {
            "w:tc" => out.push(own_text(&e.children, true).replace([GAP, '\n'], " ").trim().to_owned()),
            "w:sdt" => out.extend(e.child("sdtContent").map(cell_texts).unwrap_or_default()),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(xml: &str) -> Vec<Node> {
        let whole = format!("<w:body>{xml}</w:body>");
        Document::parse(whole.as_bytes()).unwrap().root.children
    }

    fn read(xml: &str) -> (Reader, Vec<Node>) {
        let mut reader = Reader::default();
        let nodes = reader.list(parse(xml), &Around { repeats: true, ..Default::default() });
        (reader, nodes)
    }

    fn row(cells: &[&str]) -> String {
        let cells: String =
            cells.iter().map(|c| format!("<w:tc><w:p><w:r><w:t>{c}</w:t></w:r></w:p></w:tc>")).collect();
        format!("<w:tr>{cells}</w:tr>")
    }

    #[test]
    fn finds_blanks_spread_over_runs() {
        let (reader, nodes) = read(
            "<w:p><w:r><w:t>श्री [ना</w:t></w:r><w:r><w:t>म] र [</w:t></w:r><w:r><w:t>पद], [1] [x]</w:t></w:r></w:p>",
        );
        let names: Vec<&str> = reader.blanks.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["नाम", "पद"]);
        assert_eq!(own_text(&nodes, false), "श्री \u{F0000} र \u{F0001}, [1] [x]");
    }

    #[test]
    fn takes_a_control_nobody_filled_for_a_blank() {
        let control = |hint: &str| {
            format!(
                "<w:p><w:sdt><w:sdtPr><w:alias w:val=\"District\"/>{hint}<w:comboBox><w:listItem w:displayText=\"North\"/></w:comboBox></w:sdtPr>\
                 <w:sdtContent><w:r><w:t>Choose an item</w:t></w:r></w:sdtContent></w:sdt></w:p>"
            )
        };
        let (reader, _) = read(&control("<w:showingPlcHdr/>"));
        assert_eq!((reader.blanks[0].name.as_str(), reader.blanks[0].choices.len()), ("District", 1));
        assert!(read(&control("")).0.blanks.is_empty(), "it is filled in");
        let sum = control("<w:tag w:val=\"= [a]*50%\"/><w:showingPlcHdr/>");
        assert_eq!(read(&sum).0.blanks[0].sum.as_deref(), Some("[a]*50%"));
    }

    #[test]
    fn finds_sections_with_rows_in_them() {
        let section = |n: &str| {
            let rows: String = ["१", "२", "३"].iter().map(|i| row(&[i, "[नाम]"])).collect();
            format!(
                "<w:p><w:r><w:t>५.{n} [कार्यक्रम {n} को नाम]</w:t></w:r></w:p><w:tbl>{}{rows}</w:tbl>",
                row(&["क्र.सं.", "फर्मको नाम"])
            )
        };
        let (reader, nodes) = read(&format!("<w:p/>{}{}<w:p/>", section("१"), section("२")));
        let parts: Vec<(&str, usize, bool, bool)> =
            reader.parts.iter().map(|p| (p.id.as_str(), p.copies, p.rows, p.nested)).collect();
        assert_eq!(parts, [("कार्यक्रम १ को नाम", 2, false, true), ("कार्यक्रम १ को नाम|नाम", 3, true, false)]);
        assert_eq!(reader.blanks[1].id, "कार्यक्रम १ को नाम|नाम|नाम");
        assert_eq!(reader.blanks[1].column, "फर्मको नाम");
        assert_eq!(reader.blanks[0].text(3), "[कार्यक्रम ४ को नाम]");
        assert_eq!(nodes.len(), 3);
        // ५ stays and १ goes up.
        assert_eq!(reader.parts[0].counts, [1]);
        assert_eq!(reader.parts[1].counts, [0]);
    }

    #[test]
    fn one_row_of_blanks_is_a_list() {
        let head = row(&["S.N.", "Name", "Remarks"]);
        let (reader, _) = read(&format!("<w:tbl>{head}{}</w:tbl>", row(&["1.", "[Name]", ""])));
        assert_eq!((reader.parts.len(), reader.parts[0].copies), (1, 1));
        let (reader, _) = read(&format!("<w:tbl>{head}{}</w:tbl>", row(&["1.", "Visit order", "[Pages]"])));
        assert!(reader.parts.is_empty(), "this row is about one thing");
    }

    #[test]
    fn a_name_in_two_cells_is_two_blanks() {
        let head = row(&["S.N.", "Paper", "Pages"]);
        let one = row(&["1", "Visit order", "[Pages]"]);
        let (reader, _) = read(&format!("<w:tbl>{head}{one}{}</w:tbl>", row(&["2", "Photos", "[Pages] of [Pages]"])));
        let blanks: Vec<(&str, &str, &str)> =
            reader.blanks.iter().map(|b| (b.id.as_str(), b.column.as_str(), b.row.as_str())).collect();
        let second = ("Pages#2", "Pages", "Photos");
        assert_eq!(blanks, [("Pages", "Pages", "Visit order"), second, second]);
        let (reader, _) = read(&format!("<w:tbl>{}{}</w:tbl>", row(&["Date", "[Day]"]), row(&["Place", "[Place]"])));
        assert_eq!((reader.blanks[1].column.as_str(), reader.blanks[1].row.as_str()), ("", "Place"));
        let signed = format!("<w:tbl>{}</w:tbl>", row(&["Office: [Day]", "Farmer: [Day]"]));
        let (reader, _) = read(&format!("<w:p><w:r><w:t>On [Day]</w:t></w:r></w:p>{signed}"));
        assert_eq!(reader.blanks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["Day", "Day", "Day"]);
    }

    #[test]
    fn numbers_go_up_as_they_are_written() {
        assert_eq!((raised("०९", 1), raised("9", 2), raised("१", 11)), ("१०".into(), "11".into(), "१२".into()));
        assert_eq!(counting("५.१ (२०८३)", &["५.२ (२०८३)", "५.३ (२०८३)"]), [1]);
        assert!(counting("१ १", &["१ ५"]).is_empty());
    }
}
