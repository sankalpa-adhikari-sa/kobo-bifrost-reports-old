//! Small made-up Word files for tests.

use std::io::{Cursor, Read, Write};

use kobo_bifrost_reports_lib::xlsx::dom::{Document, Element};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

pub fn p(text: &str) -> String {
    format!(
        "<w:p><w:r><w:rPr><w:highlight w:val=\"yellow\"/></w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>"
    )
}

/// An amount whose tag says how it is worked out.
#[allow(dead_code)]
pub fn sum(name: &str, tag: &str) -> String {
    format!(
        "<w:sdt><w:sdtPr><w:alias w:val=\"{name}\"/><w:tag w:val=\"={tag}\"/><w:showingPlcHdr/><w:text/></w:sdtPr>\
         <w:sdtContent><w:r><w:t>[{name}]</w:t></w:r></w:sdtContent></w:sdt>"
    )
}

#[allow(dead_code)]
pub fn row(cells: &[&str]) -> String {
    format!("<w:tr>{}</w:tr>", cells.iter().map(|c| format!("<w:tc>{}</w:tc>", p(c))).collect::<String>())
}

#[allow(dead_code)]
pub fn table(rows: &str) -> String {
    format!("<w:tbl><w:tblPr/><w:tblGrid/>{rows}</w:tbl>")
}

#[allow(dead_code)]
pub fn picture() -> String {
    "<w:p><w:r><w:drawing><wp:inline><wp:extent cx=\"1905000\" cy=\"1905000\"/><wp:docPr id=\"1\" name=\"x\"/><a:graphic>\
     <a:graphicData><pic:pic><pic:blipFill><a:blip r:embed=\"rId9\"/></pic:blipFill><pic:spPr><a:xfrm><a:ext cx=\"1905000\" cy=\"1905000\"/>\
     </a:xfrm></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
        .into()
}

pub fn docx(body: &str) -> Vec<u8> {
    let mut picture = Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 8, image::Rgb([200, 200, 200]))
        .write_to(&mut picture, image::ImageFormat::Png)
        .unwrap();
    let types = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let files: [(&str, Vec<u8>); 5] = [
        ("[Content_Types].xml", format!("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
            <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
            <Default Extension=\"png\" ContentType=\"image/png\"/>\
            <Override PartName=\"/word/document.xml\" ContentType=\"{types}.template.main+xml\"/></Types>").into()),
        ("_rels/.rels", format!("<Relationships xmlns=\"{RELS}\"><Relationship Id=\"rId1\" Type=\"{R}/officeDocument\" \
            Target=\"word/document.xml\"/></Relationships>").into()),
        ("word/_rels/document.xml.rels", format!("<Relationships xmlns=\"{RELS}\"><Relationship Id=\"rId9\" Type=\"{R}/image\" \
            Target=\"media/image1.png\"/></Relationships>").into()),
        ("word/media/image1.png", picture.into_inner()),
        ("word/document.xml", format!("<w:document xmlns:w=\"{W}\" xmlns:r=\"{R}\" \
            xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
            xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
            xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{body}<w:sectPr/></w:body></w:document>").into()),
    ];
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A line for every paragraph and every row of a table, with `|` between cells.
#[allow(dead_code)]
pub fn text_of(file: &[u8]) -> String {
    fn lines(e: &Element, out: &mut String) {
        for c in e.elements() {
            match c.name.as_str() {
                "w:p" => {
                    out.push_str(&c.text());
                    out.push('\n');
                }
                "w:tr" => {
                    let cell = |c: &Element| {
                        let mut text = String::new();
                        lines(c, &mut text);
                        text.trim_end().to_owned()
                    };
                    let cells: Vec<String> = c.elements().filter(|c| c.name == "w:tc").map(cell).collect();
                    out.push_str(&(cells.join("|") + "\n"));
                }
                _ => lines(c, out),
            }
        }
    }
    let mut xml = Vec::new();
    ZipArchive::new(Cursor::new(file)).unwrap().by_name("word/document.xml").unwrap().read_to_end(&mut xml).unwrap();
    let mut out = String::new();
    lines(&Document::parse(&xml).unwrap().root, &mut out);
    out
}
