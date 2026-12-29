//! Writes a Word file from a template: what stands for blanks and repeated parts is replaced by
//! what `Answers` says, and nothing else changes.

use std::collections::{HashMap, HashSet};

use super::template::{Blank, COPY, PART, PICTURE, Part, Template, blank_of, own_text, renumber};
use crate::error::Result;
use crate::photo::{extension, fitted};
use crate::report::build::LETTERS;
use crate::xlsx::Package;
use crate::xlsx::dom::{Element, Node};

/// What goes into a blank.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Nobody said. The blank stays, to be filled in Word.
    Open,
    Text(String),
    Photo(Vec<u8>),
    /// The whole line goes; of a picture only the picture itself.
    Gone,
}

pub enum Copies<S> {
    /// As the template has them.
    AsIs,
    /// One for each, with the numbers of the copies going up.
    Each(Vec<S>),
}

/// Where a blank is, for someone who is asked to fill it.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub heading: &'a str,
    /// The words before and after it in its paragraph.
    pub before: &'a str,
    pub after: &'a str,
    /// A paragraph outside of a table with no other blank in it.
    pub line: bool,
}

pub trait Answers {
    /// What a copy of a part is about.
    type Scope: Clone;

    fn value(&mut self, blank: &Blank, scope: &Self::Scope, place: Place) -> Value;

    /// `place.before` is the paragraph above it, `first` the number of its first copy.
    fn copies(&mut self, part: &Part, scope: &Self::Scope, place: Place, first: usize) -> Copies<Self::Scope>;
}

pub fn fill<A: Answers>(template: &Template, answers: &mut A, whole: &A::Scope) -> Result<Package> {
    let mut package = template.package.clone();
    package.make_plain()?;
    let mut pictures = HashMap::new();
    for (path, document) in &template.stories {
        let mut writer = Writer {
            template,
            answers: &mut *answers,
            package: &mut package,
            path,
            pictures: &mut pictures,
            heading: String::new(),
            before: String::new(),
            in_table: false,
            moved: vec![],
        };
        let mut document = document.clone();
        let place = if document.root.child("body").is_some() {
            document.root.child_mut("body").expect("it was there")
        } else {
            &mut document.root
        };
        place.children = writer.nodes(std::mem::take(&mut place.children), whole)?;
        make_unique(&mut document.root);
        package.set(path, document.to_bytes());
    }
    Ok(package)
}

struct Writer<'a, A: Answers> {
    template: &'a Template,
    answers: &'a mut A,
    package: &'a mut Package,
    /// The part of the package this text is in, which has its own links to pictures.
    path: &'a str,
    /// Pictures that are in the file already, by their contents.
    pictures: &'a mut HashMap<Vec<u8>, String>,
    heading: String,
    /// The last paragraph with words in it.
    before: String,
    in_table: bool,
    /// Numbers of headings that changed because a part has more or fewer copies now.
    moved: Vec<((usize, usize), isize)>,
}

impl<A: Answers> Writer<'_, A> {
    fn nodes(&mut self, nodes: Vec<Node>, scope: &A::Scope) -> Result<Vec<Node>> {
        let mut out = Vec::with_capacity(nodes.len());
        // Lines that went from a list numbered (क), (ख)… since it began.
        let mut gone = 0;
        for node in nodes {
            let Node::Element(mut e) = node else {
                out.push(node);
                continue;
            };
            match e.name.as_str() {
                PART => out.extend(self.part(e, scope)?),
                "w:p" => {
                    let written = self.paragraph(e, scope)?;
                    if written.is_empty() {
                        gone += 1;
                    }
                    for mut p in written {
                        if gone > 0 && !letter_back(&mut p, gone) {
                            gone = 0;
                        }
                        out.push(Node::Element(p));
                    }
                }
                _ => {
                    let table = e.name == "w:tbl";
                    let outside = self.in_table;
                    self.in_table |= table;
                    e.children = self.nodes(std::mem::take(&mut e.children), scope)?;
                    self.in_table = outside;
                    // Word refuses a table without rows, and a cell without a paragraph.
                    if table && !e.elements().any(|r| r.name == "w:tr" || r.name == "w:sdt") {
                        continue;
                    }
                    if e.name == "w:tc" && !e.elements().last().is_some_and(|p| p.name == "w:p" || p.name == "w:sdt") {
                        e.children.push(Node::Element(Element::new("w:p")));
                    }
                    out.push(Node::Element(e));
                }
            }
        }
        Ok(out)
    }

    fn part(&mut self, e: Element, scope: &A::Scope) -> Result<Vec<Node>> {
        let index: usize = e.attr("n").and_then(|n| n.parse().ok()).unwrap_or_default();
        let template = self.template;
        let part = &template.parts[index];
        let mut copies: Vec<Vec<Node>> = e
            .children
            .into_iter()
            .filter_map(|c| if let Node::Element(c) = c { Some(c.children) } else { None })
            .collect();
        let first = part.first_number(&copies[0]);
        let place = Place { heading: &self.heading, before: &self.before, after: "", line: false };
        match self.answers.copies(part, scope, place, first) {
            Copies::AsIs => {
                let rest = copies.split_off(1);
                let mut out = copies.pop().unwrap_or_default();
                self.reopen(&mut out);
                out.extend(rest.into_iter().flatten());
                Ok(out)
            }
            Copies::Each(scopes) => {
                let mut out = Vec::new();
                let by = scopes.len() as isize - part.copies as isize;
                let numbering = if part.rows || by == 0 { vec![] } else { part.numbering(&copies[0]) };
                for (copy, scope) in scopes.iter().enumerate() {
                    let mut nodes = copies[0].clone();
                    part.count(&mut nodes, copy);
                    self.number_blanks(&mut nodes, copy);
                    out.extend(self.nodes(nodes, scope)?);
                }
                self.moved.extend(numbering.into_iter().map(|n| (n, by)));
                Ok(out)
            }
        }
    }

    /// Remembers in the picture blanks and controls which copy they are in now.
    fn number_blanks(&mut self, nodes: &mut [Node], copy: usize) {
        each_element(nodes, &mut |e| match e.name.as_str() {
            // Word would fill every copy with the same words.
            "w:sdtPr" => {
                e.remove_children("dataBinding");
                e.remove_children("id");
            }
            "w:r" => e.set_attr("app:copy", copy.to_string()),
            _ => {}
        });
    }

    /// Puts the blanks of the template back.
    fn reopen(&self, nodes: &mut Vec<Node>) {
        let mut out = Vec::with_capacity(nodes.len());
        for node in std::mem::take(nodes) {
            let Node::Element(mut e) = node else {
                out.push(node);
                continue;
            };
            match e.name.as_str() {
                PART => {
                    let mut copies = e.children.into_iter().filter_map(|c| match c {
                        Node::Element(c) if c.name == COPY => Some(c.children),
                        _ => None,
                    });
                    let mut first = copies.next().unwrap_or_default();
                    self.reopen(&mut first);
                    out.extend(first);
                    out.extend(copies.flatten());
                    continue;
                }
                PICTURE => {
                    out.extend(e.children);
                    continue;
                }
                "w:t" => {
                    let text = e.text();
                    if text.chars().any(|c| blank_of(c).is_some()) {
                        e.set_text(self.with_blanks(&text, 0));
                    }
                }
                _ => self.reopen(&mut e.children),
            }
            out.push(Node::Element(e));
        }
        *nodes = out;
    }

    fn with_blanks(&self, text: &str, copy: usize) -> String {
        text.chars()
            .map(|c| match blank_of(c).and_then(|n| self.template.blanks.get(n)) {
                Some(blank) => blank.text(copy),
                None => c.to_string(),
            })
            .collect()
    }

    /// None when its line goes, several when someone wrote several lines in a paragraph of its own.
    fn paragraph(&mut self, mut p: Element, scope: &A::Scope) -> Result<Vec<Element>> {
        renumber(&mut p, &self.moved);
        let node = Node::Element(p.clone());
        let text = own_text(std::slice::from_ref(&node), false);
        let marks: Vec<usize> = text.chars().filter_map(blank_of).collect();
        let mut values: HashMap<usize, Value> = HashMap::new();
        for (at, c) in text.char_indices() {
            let Some(blank) = blank_of(c).and_then(|n| Some((n, self.template.blanks.get(n)?))) else { continue };
            let words = |t: &str| self.with_blanks(t, 0).replace('\u{1}', " ");
            let (before, after) = (words(&text[..at]), words(&text[at + c.len_utf8()..]));
            let line = marks.len() == 1 && !self.in_table;
            let place = Place { heading: &self.heading, before: &before, after: &after, line };
            values.insert(blank.0, self.answers.value(blank.1, scope, place));
        }
        if values.values().any(|v| *v == Value::Gone) {
            return Ok(vec![]);
        }
        let last = marks.len() == 1 && text.trim_end().chars().next_back().is_some_and(|c| blank_of(c).is_some());
        let lines: Vec<String> = match values.values().next() {
            Some(Value::Text(t)) if last => t.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect(),
            _ => vec![],
        };
        let mut out = Vec::new();
        if lines.len() > 1 {
            let before = text.find(|c| blank_of(c).is_some()).unwrap_or_default();
            for (n, line) in lines.into_iter().enumerate() {
                let mut copy = p.clone();
                if n > 0 {
                    // The words in front of it are said once.
                    super::template::replace(&mut copy, &[(0..before, String::new())]);
                    // Under the text of the first one, not under its letter.
                    let about = copy.child_mut("pPr").and_then(|a| a.child_mut("ind"));
                    if let Some(indent) = about.filter(|_| before > 0) {
                        indent.remove_attr("w:hanging");
                        indent.remove_attr("w:hangingChars");
                    }
                }
                self.write(&mut copy, &HashMap::from([(marks[0], Value::Text(line))]), scope)?;
                out.push(copy);
            }
        } else {
            self.write(&mut p, &values, scope)?;
            out.push(p);
        }
        for p in &out {
            let text = own_text(&[Node::Element(p.clone())], false).replace('\u{1}', " ");
            let text = text.trim();
            if !text.is_empty() && !self.in_table {
                if is_heading(p) {
                    self.heading = text.to_owned();
                }
                self.before = text.to_owned();
            }
        }
        Ok(out)
    }

    /// Puts the values in place, below one element of a paragraph.
    fn write(&mut self, e: &mut Element, values: &HashMap<usize, Value>, scope: &A::Scope) -> Result<()> {
        let mut out = Vec::with_capacity(e.children.len());
        for node in std::mem::take(&mut e.children) {
            let Node::Element(mut child) = node else {
                out.push(node);
                continue;
            };
            match child.name.as_str() {
                "w:txbxContent" => {
                    let outside = std::mem::replace(&mut self.in_table, true);
                    child.children = self.nodes(std::mem::take(&mut child.children), scope)?;
                    self.in_table = outside;
                    if child.children.is_empty() {
                        child.children.push(Node::Element(Element::new("w:p")));
                    }
                }
                PICTURE => {
                    let index: usize = child.attr("n").and_then(|n| n.parse().ok()).unwrap_or_default();
                    let template = self.template;
                    let place = Place { heading: &self.heading, before: "", after: "", line: false };
                    let value = self.answers.value(&template.blanks[index], scope, place);
                    let Some(Node::Element(mut drawing)) = child.children.pop() else { continue };
                    match value {
                        Value::Photo(bytes) => {
                            self.photo(&mut drawing, &bytes)?;
                            out.push(Node::Element(drawing.with_attr("app:filled", "")));
                        }
                        Value::Gone => {}
                        _ => out.push(Node::Element(drawing)),
                    }
                    continue;
                }
                "w:r" => {
                    self.run(&mut child, values);
                    self.write(&mut child, values, scope)?;
                }
                "w:sdt" => {
                    self.write(&mut child, values, scope)?;
                    // Left around finished words, a control could put its own back: some copy
                    // what another place in the file says.
                    if is_filled(&child) {
                        let content = child.child_mut("sdtContent").map(|c| std::mem::take(&mut c.children));
                        out.extend(content.unwrap_or_default());
                        continue;
                    }
                }
                _ => self.write(&mut child, values, scope)?,
            }
            out.push(Node::Element(child));
        }
        e.children = out;
        Ok(())
    }

    fn run(&mut self, run: &mut Element, values: &HashMap<usize, Value>) {
        let copy = run.attr("app:copy").and_then(|c| c.parse().ok()).unwrap_or_default();
        run.remove_attr("app:copy");
        let is_mark = |c: char| blank_of(c).is_some();
        let words: String = run.elements().filter(|t| t.name == "w:t").map(Element::text).collect();
        if !words.chars().any(is_mark) {
            return;
        }
        let only_blanks = words.chars().all(is_mark);
        let mut filled = false;
        let mut out = Vec::with_capacity(run.children.len());
        for node in std::mem::take(&mut run.children) {
            match node {
                Node::Element(t) if t.name == "w:t" => {
                    let mut text = String::new();
                    for c in t.text().chars() {
                        match blank_of(c) {
                            None => text.push(c),
                            Some(n) => match values.get(&n) {
                                Some(Value::Text(value)) => {
                                    text.push_str(value);
                                    filled = true;
                                }
                                _ => text.push_str(&self.template.blanks[n].text(copy)),
                            },
                        }
                    }
                    for (i, line) in text.split('\n').enumerate() {
                        if i > 0 {
                            out.push(Node::Element(Element::new("w:br")));
                        }
                        for (j, piece) in line.split('\t').enumerate() {
                            if j > 0 {
                                out.push(Node::Element(Element::new("w:tab")));
                            }
                            if !piece.is_empty() {
                                let t = Element::new("w:t").with_attr("xml:space", "preserve").with_text(piece);
                                out.push(Node::Element(t));
                            }
                        }
                    }
                }
                node => out.push(node),
            }
        }
        run.children = out;
        if filled {
            run.set_attr("app:filled", "");
            // The mark that something is still missing there.
            if let Some(look) = run.child_mut("rPr").filter(|_| only_blanks) {
                look.remove_children("highlight");
                look.children.retain(
                    |n| !matches!(n, Node::Element(e) if e.is("rStyle") && e.attr("w:val") == Some("PlaceholderText")),
                );
            }
        }
    }

    /// Shows a photo where the template's picture is, as large as fits there.
    fn photo(&mut self, drawing: &mut Element, bytes: &[u8]) -> Result<()> {
        /// Word measures pictures in units of 1/9525 of a pixel.
        const EMU: f64 = 9525.0;
        let size = find(drawing, "extent").map(|e| {
            let side = |n: &str| e.attr(n).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            (side("cx"), side("cy"))
        });
        let Some((width, height)) = size.filter(|(w, h)| *w > 0.0 && *h > 0.0) else { return Ok(()) };
        // Printed at about 200 dots to the inch.
        let Some((bytes, w, h)) = fitted(bytes, (width.max(height) / EMU * 2.1) as u32) else { return Ok(()) };
        let scale = (width / f64::from(w)).min(height / f64::from(h));
        let (cx, cy) = ((f64::from(w) * scale).round() as i64, (f64::from(h) * scale).round() as i64);
        let ending = extension(&bytes);
        let part = match self.pictures.get(&bytes) {
            Some(part) => part.clone(),
            None => {
                let part = self.package.free_name("word/media/photo", ending);
                self.package.set(&part, bytes.clone());
                self.package.set_default_type(ending, &format!("image/{ending}"))?;
                self.pictures.insert(bytes, part.clone());
                part
            }
        };
        let link = self.package.add_relationship(self.path, "image", &part)?;
        drawing.walk_mut(&mut |e| {
            let sized = e.is("extent") || (e.is("ext") && e.attr("cx").is_some());
            if sized {
                e.set_attr("cx", cx.to_string());
                e.set_attr("cy", cy.to_string());
            } else if e.is("blip") {
                // It may have pointed at a sharper version of the old picture.
                e.children.clear();
                e.set_attr("r:embed", link.clone());
                e.remove_attr("r:link");
            } else if e.is("blipFill") {
                e.remove_children("srcRect");
            }
        });
        Ok(())
    }
}

fn find<'a>(e: &'a Element, name: &str) -> Option<&'a Element> {
    e.elements().find_map(|c| if c.is(name) { Some(c) } else { find(c, name) })
}

fn each_element(nodes: &mut [Node], f: &mut impl FnMut(&mut Element)) {
    for node in nodes {
        if let Node::Element(e) = node {
            e.walk_mut(f);
        }
    }
}

fn is_filled(e: &Element) -> bool {
    e.attr("app:filled").is_some() || e.elements().any(is_filled)
}

pub(super) fn is_heading(p: &Element) -> bool {
    let Some(about) = p.child("pPr") else { return false };
    let style = about.child("pStyle").and_then(|s| s.attr("w:val")).unwrap_or_default().to_lowercase();
    about.child("outlineLvl").is_some() || style.starts_with("heading") || style.starts_with("title")
}

/// `(घ)` becomes `(ग)` after a line above it went. Says whether the paragraph starts with a letter.
fn letter_back(p: &mut Element, by: usize) -> bool {
    let text = own_text(&[Node::Element(p.clone())], false);
    let start = text.trim_start_matches([' ', '\u{1}', '\t']);
    let at = text.len() - start.len();
    let mut letters = start.chars();
    let (open, letter, close) = (letters.next(), letters.next(), letters.next());
    let (Some('('), Some(letter), Some(')')) = (open, letter, close) else { return false };
    let Some(place) = LETTERS.iter().position(|l| l.chars().eq([letter])) else { return false };
    if let Some(new) = place.checked_sub(by).and_then(|p| LETTERS.get(p)) {
        let from = at + 1;
        super::template::replace(p, &[(from..from + letter.len_utf8(), new.to_string())]);
    }
    true
}

/// Copies of a part have the same ids inside, which Word calls a damaged file.
fn make_unique(root: &mut Element) {
    fn walk(e: &mut Element, seen: &mut HashSet<(String, String)>, drawings: &mut u32) {
        e.remove_attr("app:filled");
        e.remove_attr("app:copy");
        for name in ["w14:paraId", "w14:textId"] {
            if e.attr(name).is_some_and(|id| !seen.insert((name.into(), id.to_owned()))) {
                e.remove_attr(name);
            }
        }
        if e.is("docPr") {
            *drawings += 1;
            e.set_attr("id", drawings.to_string());
        }
        e.children.retain(|n| {
            let Node::Element(c) = n else { return true };
            let id = c.attr("w:id").unwrap_or_default().to_owned();
            match c.name.as_str() {
                "w:bookmarkStart" => seen.insert(("bookmark".into(), id)),
                "w:bookmarkEnd" => seen.insert(("end".into(), id)),
                "w:id" => seen.insert(("control".into(), c.attr("w:val").unwrap_or_default().to_owned())),
                _ => true,
            }
        });
        e.elements_mut().for_each(|c| walk(c, seen, drawings));
    }
    walk(root, &mut HashSet::new(), &mut 0);
}
