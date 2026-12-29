//! A small XML tree that writes back what it read. Office files carry a lot this app
//! knows nothing about (themes, extensions, print settings); keeping every element and
//! attribute as it was is what makes a filled template look exactly like the original.

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
    /// Comments and processing instructions, kept as they were.
    Raw(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    /// With its prefix, as written in the file (`row`, `x:row`).
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone)]
pub struct Document {
    prolog: String,
    pub root: Element,
}

pub fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

impl Element {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Default::default() }
    }

    /// A new element with the same namespace prefix as this one.
    pub fn sibling(&self, local_name: &str) -> Element {
        Element::new(match self.name.split_once(':') {
            Some((prefix, _)) => format!("{prefix}:{local_name}"),
            None => local_name.to_owned(),
        })
    }

    pub fn with_attr(mut self, name: &str, value: impl Into<String>) -> Self {
        self.set_attr(name, value);
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.children = vec![Node::Text(text.into())];
        self
    }

    pub fn with_child(mut self, child: Element) -> Self {
        self.children.push(Node::Element(child));
        self
    }

    pub fn is(&self, local_name: &str) -> bool {
        local(&self.name) == local_name
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// An attribute by its name without the prefix (`id` finds `r:id`).
    pub fn attr_local(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| local(n) == name).map(|(_, v)| v.as_str())
    }

    pub fn set_attr(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => *v = value,
            None => self.attrs.push((name.to_owned(), value)),
        }
    }

    pub fn remove_attr(&mut self, name: &str) {
        self.attrs.retain(|(n, _)| n != name);
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            _ => None,
        })
    }

    pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut Element> {
        self.children.iter_mut().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            _ => None,
        })
    }

    pub fn child(&self, local_name: &str) -> Option<&Element> {
        self.elements().find(|e| e.is(local_name))
    }

    pub fn child_mut(&mut self, local_name: &str) -> Option<&mut Element> {
        self.elements_mut().find(|e| e.is(local_name))
    }

    pub fn remove_children(&mut self, local_name: &str) {
        self.children.retain(|n| !matches!(n, Node::Element(e) if e.is(local_name)));
    }

    /// The text of this element and everything in it.
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.push_text(&mut out);
        out
    }

    fn push_text(&self, out: &mut String) {
        for node in &self.children {
            match node {
                Node::Text(t) => out.push_str(t),
                Node::Element(e) => e.push_text(out),
                Node::Raw(_) => {}
            }
        }
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.children = vec![Node::Text(text.into())];
    }

    /// Calls `f` on this element and every element below it.
    pub fn walk_mut(&mut self, f: &mut impl FnMut(&mut Element)) {
        f(self);
        for child in self.elements_mut() {
            child.walk_mut(f);
        }
    }

    fn write(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (name, value) in &self.attrs {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            escape_into(value, true, out);
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for node in &self.children {
            match node {
                Node::Element(e) => e.write(out),
                Node::Text(t) => escape_into(t, false, out),
                Node::Raw(r) => out.push_str(r),
            }
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }
}

fn escape_into(text: &str, attribute: bool, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            // Written plainly, a parser would turn these into a space or drop them.
            '\n' if attribute => out.push_str("&#10;"),
            '\t' if attribute => out.push_str("&#9;"),
            '\r' => out.push_str("&#13;"),
            // Not allowed in XML at all; Excel refuses the whole file.
            '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {}
            c => out.push(c),
        }
    }
}

impl Document {
    pub fn new(root: Element) -> Self {
        Self { prolog: String::new(), root }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|_| Error::bad_template("it is not saved as UTF-8"))?;
        let mut reader = Reader::from_str(text);
        reader.config_mut().trim_text(false);
        let mut prolog = String::new();
        let mut stack: Vec<Element> = Vec::new();
        let bad = |e: &dyn std::fmt::Display| Error::bad_template(format!("part of it is damaged ({e})"));

        loop {
            let event = reader.read_event().map_err(|e| bad(&e))?;
            let node = match event {
                Event::Start(e) => {
                    let mut el = Element::new(name_of(e.name().as_ref()));
                    for a in e.attributes() {
                        let a = a.map_err(|e| bad(&e))?;
                        let value = a.normalized_value(XmlVersion::Implicit1_0).map_err(|e| bad(&e))?;
                        el.attrs.push((name_of(a.key.as_ref()), value.into_owned()));
                    }
                    stack.push(el);
                    continue;
                }
                Event::Empty(e) => {
                    let mut el = Element::new(name_of(e.name().as_ref()));
                    for a in e.attributes() {
                        let a = a.map_err(|e| bad(&e))?;
                        let value = a.normalized_value(XmlVersion::Implicit1_0).map_err(|e| bad(&e))?;
                        el.attrs.push((name_of(a.key.as_ref()), value.into_owned()));
                    }
                    Node::Element(el)
                }
                Event::End(_) => match stack.pop() {
                    Some(el) => Node::Element(el),
                    None => return Err(bad(&"unexpected closing tag")),
                },
                Event::Text(t) => Node::Text(t.xml10_content().into_owned()),
                Event::CData(t) => Node::Text(t.xml10_content().into_owned()),
                Event::GeneralRef(r) => {
                    let c = match r.resolve_char_ref().map_err(|e| bad(&e))? {
                        Some(c) => c,
                        None => match r.xml10_content().as_ref() {
                            "amp" => '&',
                            "lt" => '<',
                            "gt" => '>',
                            "quot" => '"',
                            "apos" => '\'',
                            other => return Err(bad(&format!("unknown entity {other}"))),
                        },
                    };
                    Node::Text(c.to_string())
                }
                Event::Comment(c) => Node::Raw(format!("<!--{}-->", c.xml10_content())),
                Event::Decl(d) => {
                    prolog = format!("<?{}?>\n", &*d);
                    continue;
                }
                Event::PI(p) => Node::Raw(format!("<?{}?>", &*p)),
                // No Office file has one, and entity tricks live there.
                Event::DocType(_) => return Err(bad(&"unexpected DOCTYPE")),
                Event::Eof => return Err(bad(&"it ends too early")),
            };
            match stack.last_mut() {
                Some(parent) => match (parent.children.last_mut(), node) {
                    (Some(Node::Text(last)), Node::Text(more)) => last.push_str(&more),
                    (_, node) => parent.children.push(node),
                },
                None => {
                    if let Node::Element(root) = node {
                        return Ok(Self { prolog, root });
                    }
                }
            }
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = String::with_capacity(4096);
        out.push_str(if self.prolog.is_empty() {
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"
        } else {
            &self.prolog
        });
        self.root.write(&mut out);
        out.into_bytes()
    }
}

fn name_of(bytes: impl AsRef<[u8]>) -> String {
    String::from_utf8_lossy(bytes.as_ref()).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_back_what_it_read() {
        let xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<a:x xmlns:a=\"u\" t=\"1&#10;2 &amp; &quot;3&quot;\"><!--c--><y/> क्र.सं. &lt;b&gt;&#13;\n<z k=\"v\">५</z></a:x>";
        let doc = Document::parse(xml.as_bytes()).unwrap();
        assert_eq!(String::from_utf8(doc.to_bytes()).unwrap(), xml);
        assert_eq!(doc.root.attr("t"), Some("1\n2 & \"3\""));
    }

    #[test]
    fn drops_characters_excel_refuses() {
        let el = Element::new("t").with_text("a\u{1}b\u{b}c");
        let mut out = String::new();
        el.write(&mut out);
        assert_eq!(out, "<t>abc</t>");
    }

    #[test]
    fn refuses_a_doctype() {
        assert!(Document::parse(b"<!DOCTYPE x [<!ENTITY a 'b'>]><x>&a;</x>").is_err());
    }
}
