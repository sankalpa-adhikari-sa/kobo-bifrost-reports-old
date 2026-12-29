//! What the page needs to draw a Word file: close enough to recognise it and find a place in it,
//! without the breaks between its pages.

use std::collections::HashMap;

use base64::Engine;
use serde::Serialize;
use ts_rs::TS;

use super::fill::is_heading;
use super::template::{COPY, PART, PICTURE, Template, blank_of, is_picture};
use crate::bs_date::to_nepali_digits;
use crate::error::Result;
use crate::photo::{extension, fitted};
use crate::report::writing::Writing;
use crate::xlsx::Package;
use crate::xlsx::dom::{Element, Node};

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WordView {
    pub header: Vec<Block>,
    pub body: Vec<Block>,
    pub footer: Vec<Block>,
    pub blanks: Vec<BlankView>,
    pub parts: Vec<PartView>,
    /// Addresses of the pictures, with the pictures in them.
    pub pictures: Vec<String>,
    /// Of the text between the margins, in pixels.
    pub width: f64,
    /// How it usually writes dates and numbers.
    pub writing: Writing,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BlankView {
    pub id: String,
    pub name: String,
    pub part: Option<String>,
    pub picture: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PartView {
    pub id: String,
    pub part: Option<String>,
    pub rows: bool,
    pub copies: u32,
    pub nested: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Block {
    Text(TextBlock),
    Table(TableBlock),
    /// A part that is there several times: the first of them.
    Part {
        id: String,
        blocks: Vec<Block>,
    },
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TextBlock {
    pub align: Align,
    pub heading: bool,
    pub new_page: bool,
    /// Pixels: before and after; from the left, and how much further in the first line starts.
    pub space: (f64, f64),
    pub indent: (f64, f64),
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Justify,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Piece {
    Text {
        text: String,
        look: Look,
    },
    /// By its place in `blanks`.
    Blank {
        blank: u32,
        look: Look,
    },
    Picture {
        /// Its place in `pictures`; none for one that cannot be shown.
        picture: Option<u32>,
        width: f64,
        height: f64,
        blank: Option<u32>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// Pixels.
    pub size: f64,
    pub color: Option<String>,
    pub marked: bool,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableBlock {
    /// Shares of the width.
    pub columns: Vec<f64>,
    pub lines: bool,
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableRow {
    /// The part this row belongs to; its other copies are left away.
    pub part: Option<String>,
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableCell {
    pub columns: u32,
    pub rows: u32,
    pub color: Option<String>,
    pub middle: bool,
    pub blocks: Vec<Block>,
}

/// Word measures in twentieths of a point.
const TWIP: f64 = 96.0 / 1440.0;
const EMU: f64 = 1.0 / 9525.0;
/// A page has no use for a sharper one.
const LONGEST: u32 = 640;

pub fn view_template(template: &Template, nepal: bool) -> Result<WordView> {
    let stories = template.stories.iter().map(|(path, d)| (path.as_str(), &d.root));
    let mut view = draw(&template.package, stories.collect(), Some(template))?;
    let blank = |b: &super::Blank| BlankView {
        id: b.id.clone(),
        name: b.name.clone(),
        part: b.part.clone(),
        picture: b.picture,
    };
    let part = |p: &super::Part| PartView {
        id: p.id.clone(),
        part: p.part.clone(),
        rows: p.rows,
        copies: p.copies as u32,
        nested: p.nested,
    };
    view.blanks = template.blanks.iter().map(blank).collect();
    view.parts = template.parts.iter().map(part).collect();
    view.writing = Writing::of(template, nepal);
    Ok(view)
}

/// A finished file.
pub fn view_file(package: &Package) -> Result<WordView> {
    let main = package.document_path()?;
    let mut paths = vec![main.clone()];
    let links = package.relationships(&main)?;
    paths.extend(links.into_iter().filter(|r| ["header", "footer"].contains(&r.kind.as_str())).map(|r| r.target));
    let documents = paths.iter().map(|p| package.document(p)).collect::<Result<Vec<_>>>()?;
    draw(package, paths.iter().map(String::as_str).zip(documents.iter().map(|d| &d.root)).collect(), None)
}

fn draw(package: &Package, stories: Vec<(&str, &Element)>, template: Option<&Template>) -> Result<WordView> {
    let main = stories[0].0;
    let related = package.relationships(main)?;
    let part = |kind: &str| related.iter().find(|r| r.kind == kind).and_then(|r| package.document(&r.target).ok());
    let mut out = WordView::default();
    let mut artist = Artist {
        package,
        template,
        styles: Styles::read(part("styles").map(|d| d.root)),
        lists: Lists::read(part("numbering").map(|d| d.root)),
        links: HashMap::new(),
        pictures: vec![],
        known: HashMap::new(),
    };
    let body = stories[0].1.child("body");
    // The header and footer of most pages, not those of the first.
    let page = body.and_then(|b| b.elements().filter(|e| e.name == "w:sectPr").last());
    if let Some(page) = page {
        let side = |of: &str, n: &str| page.child(of).and_then(|e| e.attr(n)?.parse::<f64>().ok()).unwrap_or(0.0);
        out.width = (side("pgSz", "w:w") - side("pgMar", "w:left") - side("pgMar", "w:right")) * TWIP;
    }
    if out.width < 100.0 {
        out.width = 600.0;
    }
    let shown = |kind: &str| {
        let link = page?
            .elements()
            .filter(|e| e.is(kind))
            .find(|e| e.attr("w:type").is_none_or(|t| t == "default"))?
            .attr("r:id")?
            .to_owned();
        related.iter().find(|r| r.id == link).map(|r| r.target.clone())
    };
    let (header, footer) = (shown("headerReference"), shown("footerReference"));
    for (path, root) in &stories {
        let place = match *path {
            p if p == main => &mut out.body,
            p if header.as_deref() == Some(p) => &mut out.header,
            p if footer.as_deref() == Some(p) => &mut out.footer,
            _ => continue,
        };
        let links = package.relationships(path)?;
        artist.links = links.into_iter().map(|r| (r.id, r.target)).collect();
        *place = artist.blocks(&root.child("body").unwrap_or(root).children);
    }
    out.pictures = artist.pictures;
    Ok(out)
}

struct Artist<'a> {
    package: &'a Package,
    template: Option<&'a Template>,
    styles: Styles,
    lists: Lists,
    links: HashMap<String, String>,
    pictures: Vec<String>,
    known: HashMap<String, u32>,
}

impl Artist<'_> {
    fn blocks(&mut self, nodes: &[Node]) -> Vec<Block> {
        let mut out = Vec::new();
        for node in nodes {
            let Node::Element(e) = node else { continue };
            match e.name.as_str() {
                "w:p" => {
                    let mut boxes = Vec::new();
                    out.push(Block::Text(self.paragraph(e, &mut boxes)));
                    boxes.iter().for_each(|b| out.extend(self.blocks(b)));
                }
                "w:tbl" => out.push(Block::Table(self.table(e))),
                PART => out.push(Block::Part { id: self.part_id(e), blocks: self.blocks(first_copy(e)) }),
                "w:sdt" => out.extend(self.blocks(e.child("sdtContent").map_or(&[], |c| &c.children))),
                _ => {}
            }
        }
        out
    }

    fn part_id(&self, e: &Element) -> String {
        let index: Option<usize> = e.attr("n").and_then(|n| n.parse().ok());
        index.and_then(|n| Some(self.template?.parts.get(n)?.id.clone())).unwrap_or_default()
    }

    fn paragraph(&mut self, p: &Element, boxes: &mut Vec<Vec<Node>>) -> TextBlock {
        let about = p.child("pPr");
        let style = about.and_then(|a| a.child("pStyle")).and_then(|s| s.attr("w:val")).unwrap_or_default();
        let base = self.styles.of(style);
        let mut shape = base.shape;
        about.into_iter().for_each(|a| shape.read(a));
        let mut out = TextBlock {
            align: shape.align,
            heading: is_heading(p),
            new_page: shape.new_page,
            space: shape.space,
            indent: shape.indent,
            pieces: vec![],
        };
        let list = about.and_then(|a| a.child("numPr"));
        if let Some(number) = list.and_then(|l| self.lists.next(l)) {
            out.pieces.push(Piece::Text { text: format!("{number}\t"), look: base.look.clone() });
        }
        self.pieces(p, &base.look, &mut out, boxes, None);
        out
    }

    fn pieces(
        &mut self,
        e: &Element,
        look: &Look,
        out: &mut TextBlock,
        boxes: &mut Vec<Vec<Node>>,
        blank: Option<u32>,
    ) {
        for child in e.elements() {
            match child.name.as_str() {
                "w:r" => {
                    let mut mine = look.clone();
                    if let Some(about) = child.child("rPr") {
                        if let Some(style) = about.child("rStyle").and_then(|s| s.attr("w:val")) {
                            self.styles.add_look(style, &mut mine, 0);
                        }
                        read_look(about, &mut mine);
                    }
                    self.pieces(child, &mine, out, boxes, blank);
                }
                "w:t" => self.text(&child.text(), look, out),
                "w:tab" => self.text("\t", look, out),
                "w:br" if child.attr("w:type") == Some("page") => {
                    if out.pieces.is_empty() {
                        out.new_page = true;
                    }
                }
                "w:br" | "w:cr" => self.text("\n", look, out),
                PICTURE => {
                    let n = child.attr("n").and_then(|n| n.parse().ok());
                    self.pieces(child, look, out, boxes, n);
                }
                "w:drawing" => {
                    if is_picture(child) {
                        let side = |n: &str| find(child, "extent").and_then(|e| e.attr(n)?.parse::<f64>().ok());
                        let link = find(child, "blip").and_then(|b| b.attr("r:embed")).map(str::to_owned);
                        let picture = link.and_then(|l| self.picture(&l));
                        let (width, height) = (side("cx").unwrap_or(0.0) * EMU, side("cy").unwrap_or(0.0) * EMU);
                        out.pieces.push(Piece::Picture { picture, width, height, blank });
                    }
                    collect_boxes(child, boxes);
                }
                "mc:AlternateContent" => {
                    if let Some(new) = child.child("Choice") {
                        self.pieces(new, look, out, boxes, blank);
                    }
                }
                "w:pPr" | "w:rPr" | "w:sdtPr" | "w:del" | "w:p" => {}
                _ => self.pieces(child, look, out, boxes, blank),
            }
        }
    }

    fn text(&self, text: &str, look: &Look, out: &mut TextBlock) {
        let mut plain = String::new();
        for c in text.chars() {
            match blank_of(c).filter(|_| self.template.is_some()) {
                None => plain.push(c),
                Some(n) => {
                    add_text(&mut out.pieces, &mut plain, look);
                    out.pieces.push(Piece::Blank { blank: n as u32, look: look.clone() });
                }
            }
        }
        add_text(&mut out.pieces, &mut plain, look);
    }

    fn picture(&mut self, link: &str) -> Option<u32> {
        let path = self.links.get(link)?;
        if let Some(n) = self.known.get(path) {
            return Some(*n);
        }
        let (bytes, ..) = fitted(self.package.get(path)?, LONGEST)?;
        let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
        self.pictures.push(format!("data:image/{};base64,{data}", extension(&bytes)));
        let n = self.pictures.len() as u32 - 1;
        self.known.insert(path.clone(), n);
        Some(n)
    }

    fn table(&mut self, t: &Element) -> TableBlock {
        let widths = |g: &Element| -> Vec<f64> {
            g.elements().filter_map(|c| c.attr("w:w")?.parse().ok()).filter(|w| *w > 0.0).collect()
        };
        let columns: Vec<f64> = t.child("tblGrid").map(widths).unwrap_or_default();
        let whole: f64 = columns.iter().sum();
        let style =
            t.child("tblPr").and_then(|p| p.child("tblStyle")).and_then(|s| s.attr("w:val")).unwrap_or_default();
        let own = t.child("tblPr").and_then(|p| p.child("tblBorders"));
        let mut out = TableBlock {
            columns: columns.iter().map(|c| c / whole.max(1.0)).collect(),
            lines: own.map_or_else(|| self.styles.lines(style), has_lines),
            rows: vec![],
        };
        self.rows(&t.children, None, &mut out);
        // Cells joined downwards: the first gets the height, the others are not there.
        let mut open: HashMap<u32, (usize, usize)> = HashMap::new();
        for r in 0..out.rows.len() {
            let mut column = 0;
            let mut c = 0;
            while c < out.rows[r].cells.len() {
                let cell = &out.rows[r].cells[c];
                let (span, joined) = (cell.columns, cell.rows);
                if joined == 0 {
                    if let Some((row, at)) = open.get(&column).copied() {
                        out.rows[row].cells[at].rows += 1;
                    }
                    out.rows[r].cells.remove(c);
                } else {
                    open.insert(column, (r, c));
                    c += 1;
                }
                column += span;
            }
        }
        out
    }

    fn rows(&mut self, nodes: &[Node], part: Option<&str>, out: &mut TableBlock) {
        for node in nodes {
            let Node::Element(e) = node else { continue };
            match e.name.as_str() {
                PART => {
                    let id = self.part_id(e);
                    self.rows(first_copy(e), Some(&id), out);
                }
                "w:sdt" => self.rows(e.child("sdtContent").map_or(&[], |c| &c.children), part, out),
                "w:tr" => {
                    let mut row = TableRow { part: part.map(str::to_owned), cells: vec![] };
                    self.cells(e, &mut row, &mut out.lines);
                    out.rows.push(row);
                }
                _ => {}
            }
        }
    }

    fn cells(&mut self, row: &Element, out: &mut TableRow, lines: &mut bool) {
        for e in row.elements() {
            match e.name.as_str() {
                "w:tc" => {
                    let about = e.child("tcPr");
                    let value = |name: &str| about?.child(name)?.attr("w:val");
                    // `w:vMerge` without a value goes on from the cell above.
                    let joined = about.and_then(|a| a.child("vMerge")).is_some() && value("vMerge") != Some("restart");
                    *lines |= about.and_then(|a| a.child("tcBorders")).is_some_and(has_lines);
                    out.cells.push(TableCell {
                        columns: value("gridSpan").and_then(|v| v.parse().ok()).unwrap_or(1),
                        rows: u32::from(!joined),
                        color: about.and_then(|a| a.child("shd")?.attr("w:fill")).and_then(color),
                        middle: value("vAlign") == Some("center"),
                        blocks: self.blocks(&e.children),
                    });
                }
                "w:sdt" => {
                    if let Some(content) = e.child("sdtContent") {
                        self.cells(content, out, lines);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Word cuts a sentence into many runs that look the same; here they are one again.
fn add_text(pieces: &mut Vec<Piece>, plain: &mut String, look: &Look) {
    let plain = std::mem::take(plain);
    match pieces.last_mut() {
        _ if plain.is_empty() => {}
        Some(Piece::Text { text, look: last }) if last == look => text.push_str(&plain),
        _ => pieces.push(Piece::Text { text: plain, look: look.clone() }),
    }
}

fn first_copy(part: &Element) -> &[Node] {
    part.elements().find(|c| c.name == COPY).map_or(&[], |c| &c.children)
}

fn collect_boxes(e: &Element, out: &mut Vec<Vec<Node>>) {
    for c in e.elements() {
        if c.name == "w:txbxContent" { out.push(c.children.clone()) } else { collect_boxes(c, out) }
    }
}

fn find<'a>(e: &'a Element, name: &str) -> Option<&'a Element> {
    e.elements().find_map(|c| if c.is(name) { Some(c) } else { find(c, name) })
}

fn has_lines(borders: &Element) -> bool {
    borders.elements().any(|b| !matches!(b.attr("w:val"), None | Some("nil" | "none")))
}

fn color(value: &str) -> Option<String> {
    (value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{value}"))
}

/// How a paragraph stands on the page.
#[derive(Debug, Clone, Copy, Default)]
struct Shape {
    align: Align,
    new_page: bool,
    space: (f64, f64),
    indent: (f64, f64),
}

impl Shape {
    fn read(&mut self, about: &Element) {
        let number = |e: &Element, n: &str| e.attr(n).and_then(|v| v.parse::<f64>().ok()).map(|v| v * TWIP);
        if let Some(align) = about.child("jc").and_then(|j| j.attr("w:val")) {
            self.align = match align {
                "center" => Align::Center,
                "right" | "end" => Align::End,
                "both" | "distribute" => Align::Justify,
                _ => Align::Start,
            };
        }
        if let Some(space) = about.child("spacing") {
            self.space.0 = number(space, "w:before").unwrap_or(self.space.0);
            self.space.1 = number(space, "w:after").unwrap_or(self.space.1);
        }
        if let Some(indent) = about.child("ind") {
            self.indent.0 = number(indent, "w:left").or(number(indent, "w:start")).unwrap_or(self.indent.0);
            let first = number(indent, "w:firstLine").or(number(indent, "w:hanging").map(|h| -h));
            self.indent.1 = first.unwrap_or(self.indent.1);
        }
        if let Some(b) = about.child("pageBreakBefore") {
            self.new_page = is_on(b);
        }
    }
}

fn is_on(e: &Element) -> bool {
    !matches!(e.attr("w:val"), Some("0" | "false" | "none" | "off"))
}

fn read_look(about: &Element, look: &mut Look) {
    // Nepali is a "complex script" to Word, with a size and a weight of its own.
    let on = |a: &str, b: &str| about.child(a).or_else(|| about.child(b)).map(is_on);
    look.bold = on("b", "bCs").unwrap_or(look.bold);
    look.italic = on("i", "iCs").unwrap_or(look.italic);
    look.underline = about.child("u").map(is_on).unwrap_or(look.underline);
    let size = about.child("szCs").or_else(|| about.child("sz")).and_then(|s| s.attr("w:val")?.parse::<f64>().ok());
    // Half points.
    look.size = size.map_or(look.size, |s| s / 2.0 * 96.0 / 72.0);
    if let Some(c) = about.child("color").and_then(|c| c.attr("w:val")) {
        look.color = color(c);
    }
    if let Some(mark) = about.child("highlight") {
        look.marked = is_on(mark);
    }
}

#[derive(Default, Clone)]
struct Style {
    look: Look,
    shape: Shape,
}

#[derive(Default)]
struct Styles {
    by_id: HashMap<String, Element>,
    base: Style,
    /// The style of paragraphs that name none.
    usual: String,
}

impl Styles {
    fn read(root: Option<Element>) -> Self {
        let mut out = Self {
            base: Style { look: Look { size: 14.67, ..Default::default() }, ..Default::default() },
            ..Default::default()
        };
        let Some(root) = root else { return out };
        if let Some(defaults) = root.child("docDefaults") {
            if let Some(look) = defaults.child("rPrDefault").and_then(|d| d.child("rPr")) {
                read_look(look, &mut out.base.look);
            }
            if let Some(shape) = defaults.child("pPrDefault").and_then(|d| d.child("pPr")) {
                out.base.shape.read(shape);
            }
        }
        for style in root.elements().filter(|e| e.name == "w:style") {
            let Some(id) = style.attr("w:styleId") else { continue };
            if style.attr("w:type") == Some("paragraph") && style.attr("w:default").is_some_and(|d| d != "0") {
                out.usual = id.to_owned();
            }
            out.by_id.insert(id.to_owned(), style.clone());
        }
        out
    }

    fn of(&self, id: &str) -> Style {
        let mut out = self.base.clone();
        self.add(if id.is_empty() { &self.usual } else { id }, &mut out, 0);
        out
    }

    /// First what a style is based on, then its own.
    fn add(&self, id: &str, to: &mut Style, depth: u8) {
        let Some(style) = self.by_id.get(id).filter(|_| depth < 12) else { return };
        if let Some(base) = style.child("basedOn").and_then(|b| b.attr("w:val")) {
            self.add(base, to, depth + 1);
        }
        style.child("rPr").into_iter().for_each(|r| read_look(r, &mut to.look));
        style.child("pPr").into_iter().for_each(|p| to.shape.read(p));
    }

    fn add_look(&self, id: &str, to: &mut Look, depth: u8) {
        let mut style = Style { look: to.clone(), ..Default::default() };
        self.add(id, &mut style, depth);
        *to = style.look;
    }

    fn lines(&self, id: &str) -> bool {
        let mut id = id.to_owned();
        for _ in 0..12 {
            let Some(style) = self.by_id.get(&id) else { return false };
            if style.child("tblPr").and_then(|p| p.child("tblBorders")).is_some_and(has_lines) {
                return true;
            }
            id = style.child("basedOn").and_then(|b| b.attr("w:val")).unwrap_or_default().to_owned();
        }
        false
    }
}

/// Lists that Word numbers by itself.
#[derive(Default)]
struct Lists {
    /// The kind of number and its pattern, by list and level.
    levels: HashMap<(String, String), (String, String)>,
    counts: HashMap<(String, String), u32>,
}

impl Lists {
    fn read(root: Option<Element>) -> Self {
        let mut out = Self::default();
        let Some(root) = root else { return out };
        let value = |e: &Element, n: &str| e.child(n).and_then(|c| c.attr("w:val")).unwrap_or_default().to_owned();
        for list in root.elements().filter(|e| e.name == "w:num") {
            let (Some(id), kind) = (list.attr("w:numId"), value(list, "abstractNumId")) else { continue };
            let of = root.elements().find(|e| e.name == "w:abstractNum" && e.attr("w:abstractNumId") == Some(&kind));
            for level in of.into_iter().flat_map(Element::elements).filter(|e| e.name == "w:lvl") {
                let at = (id.to_owned(), level.attr("w:ilvl").unwrap_or("0").to_owned());
                out.levels.insert(at, (value(level, "numFmt"), value(level, "lvlText")));
            }
        }
        out
    }

    fn next(&mut self, about: &Element) -> Option<String> {
        let value = |n: &str| about.child(n).and_then(|c| c.attr("w:val")).unwrap_or("0").to_owned();
        let at = (value("numId"), value("ilvl"));
        let (kind, pattern) = self.levels.get(&at)?;
        if kind == "bullet" {
            return Some("•".into());
        }
        let count = self.counts.entry(at.clone()).or_default();
        *count += 1;
        let number = match kind.as_str() {
            "none" => return None,
            "hindiNumbers" => to_nepali_digits(&count.to_string()),
            "hindiConsonants" => {
                crate::report::build::LETTERS.get(*count as usize - 1).map_or(String::new(), |l| (*l).into())
            }
            "lowerLetter" => char::from_u32(96 + *count).map(String::from).unwrap_or_default(),
            _ => count.to_string(),
        };
        let level = at.1.parse::<u32>().unwrap_or(0) + 1;
        Some(pattern.replace(&format!("%{level}"), &number).replace('%', ""))
    }
}
