//! Cell styles: what the filler needs to know (wrapping, number formats, font sizes), what the
//! on-screen sheet needs (colours, borders), and adding a format when a cell needs its own.

use std::collections::HashMap;

use super::dom::{Document, Element};
use super::package::Package;
use crate::error::Result;

pub struct Styles {
    part: Option<String>,
    doc: Option<Document>,
    formats: HashMap<u32, String>,
    derived: HashMap<(u32, String), u32>,
    changed: bool,
}

const DATE: &str = "yyyy\\-mm\\-dd";
const DATE_TIME: &str = "yyyy\\-mm\\-dd\\ hh:mm";

impl Styles {
    pub fn load(package: &Package) -> Result<Self> {
        let part = package.workbook_part("styles")?;
        let doc = part.as_deref().map(|p| package.document(p)).transpose()?;
        let formats = doc
            .iter()
            .filter_map(|d| d.root.child("numFmts"))
            .flat_map(|n| n.elements())
            .filter_map(|e| Some((e.attr("numFmtId")?.parse().ok()?, e.attr("formatCode")?.to_owned())))
            .collect();
        Ok(Self { part, doc, formats, derived: HashMap::new(), changed: false })
    }

    pub fn save(&self, package: &mut Package) {
        if let (true, Some(part), Some(doc)) = (self.changed, &self.part, &self.doc) {
            package.set(part, doc.to_bytes());
        }
    }

    pub fn root(&self) -> Option<&Element> {
        self.doc.as_ref().map(|d| &d.root)
    }

    pub fn xf(&self, style: u32) -> Option<&Element> {
        self.root()?.child("cellXfs")?.elements().nth(style as usize)
    }

    pub fn item(&self, list: &str, index: u32) -> Option<&Element> {
        self.root()?.child(list)?.elements().nth(index as usize)
    }

    pub fn font(&self, style: u32) -> Option<&Element> {
        self.item("fonts", self.xf(style)?.attr("fontId")?.parse().ok()?)
    }

    pub fn wraps(&self, style: u32) -> bool {
        self.xf(style)
            .and_then(|x| x.child("alignment"))
            .and_then(|a| a.attr("wrapText"))
            .is_some_and(|v| v == "1" || v == "true")
    }

    pub fn font_size(&self, style: u32) -> f64 {
        self.font(style).and_then(|f| f.child("sz")).and_then(|s| s.attr("val")?.parse().ok()).unwrap_or(11.0)
    }

    pub fn font_name(&self, style: u32) -> Option<&str> {
        self.font(style)?.child("name")?.attr("val")
    }

    /// The cell's number format, `None` for General.
    pub fn number_format(&self, style: u32) -> Option<String> {
        let id: u32 = self.xf(style)?.attr("numFmtId")?.parse().ok()?;
        self.formats.get(&id).cloned().or_else(|| built_in(id).map(str::to_owned))
    }

    pub fn is_text(&self, style: u32) -> bool {
        self.number_format(style).as_deref() == Some("@")
    }

    pub fn is_date(&self, style: u32) -> bool {
        self.number_format(style).is_some_and(|f| shows_dates(&f))
    }

    /// The same style, showing a date.
    pub fn as_date(&mut self, style: u32, with_time: bool) -> u32 {
        if self.is_date(style) { style } else { self.with_format(style, if with_time { DATE_TIME } else { DATE }) }
    }

    /// The same style, showing numbers in Nepali digits.
    pub fn as_nepali(&mut self, style: u32) -> u32 {
        let format = self.number_format(style).unwrap_or_else(|| "General".into());
        if format.contains("[$-") || format == "@" {
            return style;
        }
        self.with_format(style, &format!("[$-4000439]{format}"))
    }

    /// The same style for any kind of answer: a mark in a column that looks like one with dates is
    /// no date. Nepali digits stay.
    pub fn neutral(&mut self, style: u32) -> u32 {
        match self.number_format(style) {
            None => style,
            Some(f) if f.contains("[$-4000439]") => self.with_format(style, "[$-4000439]General"),
            Some(_) => self.with_format(style, "General"),
        }
    }

    /// The same style with letters: the Symbol font shows Greek ones instead.
    pub fn with_letters(&mut self, style: u32) -> u32 {
        const KEY: &str = "letters";
        if let Some(&known) = self.derived.get(&(style, KEY.to_owned())) {
            return known;
        }
        let mut names = (0..).map_while(|i| self.item("fonts", i)).filter_map(|f| f.child("name")?.attr("val"));
        let name = names.find(|n| !super::view::is_symbol(n)).unwrap_or("Calibri").to_owned();
        let Some(mut font) = self.font(style).cloned() else { return style };
        for part in ["charset", "family", "scheme"] {
            font.remove_children(part);
        }
        if let Some(n) = font.child_mut("name") {
            n.set_attr("val", name);
        }
        let Some(root) = self.doc.as_mut().map(|d| &mut d.root) else { return style };
        let Some(fonts) = root.child_mut("fonts") else { return style };
        let id = fonts.elements().count();
        fonts.children.push(super::dom::Node::Element(font));
        recount(fonts);
        let Some(xfs) = root.child_mut("cellXfs") else { return style };
        let Some(mut xf) = xfs.elements().nth(style as usize).cloned() else { return style };
        xf.set_attr("fontId", id.to_string());
        xf.set_attr("applyFont", "1");
        let new = xfs.elements().count() as u32;
        xfs.children.push(super::dom::Node::Element(xf));
        recount(xfs);
        self.derived.insert((style, KEY.to_owned()), new);
        self.changed = true;
        new
    }

    fn with_format(&mut self, style: u32, format: &str) -> u32 {
        if let Some(&known) = self.derived.get(&(style, format.to_owned())) {
            return known;
        }
        let id = match self.formats.iter().find(|(_, f)| *f == format) {
            Some((&id, _)) => id,
            None => self.formats.keys().copied().max().unwrap_or(0).max(163) + 1,
        };
        let Some(root) = self.doc.as_mut().map(|d| &mut d.root) else { return style };
        if let std::collections::hash_map::Entry::Vacant(e) = self.formats.entry(id) {
            if root.child("numFmts").is_none() {
                // The schema wants numFmts before everything else.
                let list = root.sibling("numFmts");
                root.children.insert(0, super::dom::Node::Element(list));
            }
            if let Some(list) = root.child_mut("numFmts") {
                let item = list.sibling("numFmt").with_attr("numFmtId", id.to_string()).with_attr("formatCode", format);
                list.children.push(super::dom::Node::Element(item));
                recount(list);
            }
            e.insert(format.to_owned());
        }
        let Some(xfs) = root.child_mut("cellXfs") else { return style };
        let Some(mut xf) = xfs.elements().nth(style as usize).cloned() else { return style };
        xf.set_attr("numFmtId", id.to_string());
        xf.set_attr("applyNumberFormat", "1");
        let new = xfs.elements().count() as u32;
        xfs.children.push(super::dom::Node::Element(xf));
        recount(xfs);
        self.derived.insert((style, format.to_owned()), new);
        self.changed = true;
        new
    }
}

fn recount(list: &mut Element) {
    let n = list.elements().count();
    list.set_attr("count", n.to_string());
}

/// Whether a format code shows a date or a time (`yyyy-mm-dd`, not `0.00" days"`).
fn shows_dates(format: &str) -> bool {
    let mut chars = format.chars();
    let mut in_brackets = false;
    while let Some(c) = chars.next() {
        match c {
            '"' => while chars.next().is_some_and(|c| c != '"') {},
            '\\' | '_' | '*' => {
                chars.next();
            }
            '[' => in_brackets = true,
            ']' => in_brackets = false,
            'y' | 'Y' | 'd' | 'D' | 'h' | 'H' if !in_brackets => return true,
            'm' | 'M' if !in_brackets => return true,
            _ => {}
        }
    }
    false
}

/// The formats Excel knows by number only.
fn built_in(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "mm-dd-yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy h:mm",
        37 | 38 => "#,##0",
        39 | 40 => "#,##0.00",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_date_formats() {
        for f in ["mm-dd-yy", "yyyy\\-mm\\-dd", "[$-409]d-mmm-yy;@", "h:mm"] {
            assert!(shows_dates(f), "{f}");
        }
        for f in ["General", "0.00", "@", "#,##0\" days\"", "[Red]0", "[$-4000439]0"] {
            assert!(!shows_dates(f), "{f}");
        }
    }
}
