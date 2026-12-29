//! The zip around an Excel or Word file: its parts, how they point at each other, and saving them
//! again.

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::dom::{Document, Element};
use crate::error::{Error, Result};

const MAX_FILE: usize = 60 << 20;
const MAX_EXPANDED: u64 = 512 << 20;

#[derive(Clone)]
pub struct Package {
    parts: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone)]
pub struct SheetEntry {
    pub name: String,
    pub path: String,
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct Relationship {
    pub id: String,
    pub kind: String,
    pub target: String,
}

impl Package {
    pub fn open(bytes: &[u8]) -> Result<Self> {
        if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
            return Err(Error::bad_template(
                "it is in an old format (.xls or .doc) or locked with a password. Open it in Excel or Word, remove any password and save it as .xlsx or .docx",
            ));
        }
        if bytes.len() > MAX_FILE {
            return Err(Error::bad_template("it is larger than 60 MB"));
        }
        let mut zip =
            ZipArchive::new(Cursor::new(bytes)).map_err(|_| Error::bad_template("it is not an Excel or Word file"))?;
        let mut parts = Vec::with_capacity(zip.len());
        let mut total = 0u64;
        for i in 0..zip.len() {
            let entry = zip.by_index(i).map_err(|_| Error::bad_template("it is damaged"))?;
            if entry.is_dir() {
                continue;
            }
            let name =
                entry.name().map_err(|_| Error::bad_template("it is damaged"))?.trim_start_matches('/').to_owned();
            let mut data = Vec::new();
            entry
                .take(MAX_EXPANDED - total + 1)
                .read_to_end(&mut data)
                .map_err(|_| Error::bad_template("it is damaged"))?;
            total += data.len() as u64;
            if total > MAX_EXPANDED {
                return Err(Error::bad_template("it is too large"));
            }
            parts.push((name, data));
        }
        let package = Self { parts };
        if !package.is_word() {
            package.workbook_path()?;
        }
        Ok(package)
    }

    pub fn is_word(&self) -> bool {
        self.document_path().is_ok()
    }

    /// The part with the text of a Word file.
    pub fn document_path(&self) -> Result<String> {
        self.relationships("")?
            .into_iter()
            .find(|r| r.kind == "officeDocument" && r.target.ends_with(".xml") && r.target.contains("document"))
            .map(|r| r.target)
            .ok_or_else(|| Error::bad_template("it is not a Word document (.docx)"))
    }

    pub fn save(&self) -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in &self.parts {
            zip.start_file(name.as_str(), options).map_err(Error::other)?;
            zip.write_all(data)?;
        }
        Ok(zip.finish().map_err(Error::other)?.into_inner())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|(n, _)| n.as_str())
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        // Part names are compared without case, and a few writers rely on it.
        self.parts.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, d)| d.as_slice())
    }

    pub fn set(&mut self, name: &str, data: Vec<u8>) {
        match self.parts.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
            Some((_, d)) => *d = data,
            None => self.parts.push((name.to_owned(), data)),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.parts.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    }

    pub fn document(&self, name: &str) -> Result<Document> {
        Document::parse(self.get(name).ok_or_else(|| Error::bad_template(format!("{name} is missing")))?)
    }

    /// Reads a part, lets `f` change it and puts it back. Does nothing when there is no such part.
    pub fn edit(&mut self, name: &str, f: impl FnOnce(&mut Element)) -> Result<()> {
        if self.get(name).is_some() {
            let mut doc = self.document(name)?;
            f(&mut doc.root);
            self.set(name, doc.to_bytes());
        }
        Ok(())
    }

    pub fn workbook_path(&self) -> Result<String> {
        self.relationships("")?
            .into_iter()
            .find(|r| r.kind == "officeDocument" && r.target.ends_with(".xml") && r.target.contains("workbook"))
            .map(|r| r.target)
            .ok_or_else(|| Error::bad_template("it is not an Excel workbook (.xlsx) or a Word document (.docx)"))
    }

    /// The parts `part` points at; `""` is the package itself. Targets come back as full part names.
    pub fn relationships(&self, part: &str) -> Result<Vec<Relationship>> {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        let rels = if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") };
        if self.get(&rels).is_none() {
            return Ok(vec![]);
        }
        Ok(self
            .document(&rels)?
            .root
            .elements()
            .filter(|e| e.attr("TargetMode") != Some("External"))
            .filter_map(|e| {
                Some(Relationship {
                    id: e.attr("Id")?.to_owned(),
                    kind: e.attr("Type")?.rsplit('/').next()?.to_owned(),
                    target: resolve(dir, e.attr("Target")?),
                })
            })
            .collect())
    }

    /// Points `part` at another part, by its full name, and returns the id of the link.
    pub fn add_relationship(&mut self, part: &str, kind: &str, target: &str) -> Result<String> {
        const LIST: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
        const KIND: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        let rels = if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") };
        if self.get(&rels).is_none() {
            self.set(&rels, Document::new(Element::new("Relationships").with_attr("xmlns", LIST)).to_bytes());
        }
        let mut link = String::new();
        self.edit(&rels, |root| {
            let taken = |id: &str| root.elements().any(|e| e.attr("Id") == Some(id));
            link = (1..).map(|n| format!("rId{n}")).find(|id| !taken(id)).unwrap_or_default();
            let new = root
                .sibling("Relationship")
                .with_attr("Id", link.as_str())
                .with_attr("Type", format!("{KIND}/{kind}"))
                .with_attr("Target", format!("/{target}"));
            root.children.push(super::dom::Node::Element(new));
        })?;
        Ok(link)
    }

    /// A name for a new part that is not taken: `xl/media/photo` gives `xl/media/photo1.png`.
    pub fn free_name(&self, start: &str, ending: &str) -> String {
        (1..).map(|n| format!("{start}{n}.{ending}")).find(|n| self.get(n).is_none()).unwrap_or_default()
    }

    /// Says what one part is.
    pub fn set_type(&mut self, part: &str, kind: &str) -> Result<()> {
        self.edit("[Content_Types].xml", |root| {
            let new = root.sibling("Override").with_attr("PartName", format!("/{part}")).with_attr("ContentType", kind);
            root.children.push(super::dom::Node::Element(new));
        })
    }

    /// Says what parts with an ending are, unless the file already does.
    pub fn set_default_type(&mut self, ending: &str, kind: &str) -> Result<()> {
        self.edit("[Content_Types].xml", |root| {
            let known =
                |e: &Element| e.is("Default") && e.attr("Extension").is_some_and(|x| x.eq_ignore_ascii_case(ending));
            if !root.elements().any(known) {
                let new = root.sibling("Default").with_attr("Extension", ending).with_attr("ContentType", kind);
                root.children.insert(0, super::dom::Node::Element(new));
            }
        })
    }

    pub fn sheets(&self) -> Result<Vec<SheetEntry>> {
        let path = self.workbook_path()?;
        let rels = self.relationships(&path)?;
        let workbook = self.document(&path)?;
        let sheets = workbook.root.child("sheets").ok_or_else(|| Error::bad_template("it has no sheets"))?;
        Ok(sheets
            .elements()
            .filter_map(|s| {
                let id = s.attr_local("id")?;
                let rel = rels.iter().find(|r| r.id == id)?;
                // Chart sheets and old macro sheets have no cells to fill.
                (rel.kind == "worksheet").then(|| SheetEntry {
                    name: s.attr("name").unwrap_or_default().to_owned(),
                    path: rel.target.clone(),
                    hidden: s.attr("state").is_some_and(|v| v != "visible"),
                })
            })
            .collect())
    }

    /// The path of the one workbook-level part of a kind (`styles`, `sharedStrings`, `theme`).
    pub fn workbook_part(&self, kind: &str) -> Result<Option<String>> {
        let path = self.workbook_path()?;
        Ok(self.relationships(&path)?.into_iter().find(|r| r.kind == kind).map(|r| r.target))
    }

    /// Takes a workbook-level part out, with everything that points at it.
    pub fn remove_workbook_part(&mut self, kind: &str) -> Result<()> {
        let Some(part) = self.workbook_part(kind)? else { return Ok(()) };
        let workbook = self.workbook_path()?;
        let (dir, file) = workbook.rsplit_once('/').unwrap_or(("", &workbook));
        let rels = if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") };
        self.edit(&rels, |root| {
            root.children.retain(|n| {
                !matches!(n, super::dom::Node::Element(e)
                    if e.attr("Type").is_some_and(|t| t.rsplit('/').next() == Some(kind)))
            });
        })?;
        self.edit("[Content_Types].xml", |root| {
            root.children.retain(|n| {
                !matches!(n, super::dom::Node::Element(e)
                    if e.attr("PartName").is_some_and(|p| p.trim_start_matches('/').eq_ignore_ascii_case(&part)))
            });
        })?;
        self.remove(&part);
        Ok(())
    }

    /// A template file (.xltx, .dotx) opens as "a new copy of"; a report should open as itself.
    pub fn make_plain(&mut self) -> Result<()> {
        self.edit("[Content_Types].xml", |root| {
            root.walk_mut(&mut |e| {
                if let Some(kind) = e.attr("ContentType") {
                    let plain = kind
                        .replace("spreadsheetml.template.main", "spreadsheetml.sheet.main")
                        .replace("ms-excel.template.macroEnabled", "ms-excel.sheet.macroEnabled")
                        .replace("wordprocessingml.template.main", "wordprocessingml.document.main")
                        .replace("ms-word.template.macroEnabledTemplate", "ms-word.document.macroEnabled");
                    if plain != kind {
                        e.set_attr("ContentType", plain);
                    }
                }
            });
        })
    }

    pub fn has_macros(&self) -> bool {
        self.names().any(|n| n.to_ascii_lowercase().ends_with("vbaproject.bin"))
    }
}

fn resolve(dir: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }
    let mut path: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for step in target.split('/') {
        match step {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            s => path.push(s),
        }
    }
    path.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_targets() {
        assert_eq!(resolve("xl", "worksheets/sheet1.xml"), "xl/worksheets/sheet1.xml");
        assert_eq!(resolve("xl/worksheets", "../drawings/drawing1.xml"), "xl/drawings/drawing1.xml");
        assert_eq!(resolve("xl", "/xl/styles.xml"), "xl/styles.xml");
    }

    #[test]
    fn explains_old_files() {
        let err = Package::open(&[0xD0, 0xCF, 0x11, 0xE0, 0, 0]).err().unwrap().to_string();
        assert!(err.contains(".xls"), "{err}");
    }
}
