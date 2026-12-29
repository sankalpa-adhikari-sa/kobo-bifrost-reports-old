//! A sheet as the app draws it: enough of its look for people to recognise their own file.

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;

use super::dom::Element;
use super::fill::{Widths, read_merges};
use super::package::Package;
use super::refs::{CellRef, cell_name};
use super::styles::Styles;
use crate::error::Result;
use crate::report::values::{excel_date_text, trim_number};

pub const MAX_ROWS: u32 = 400;
const MAX_COLS: u32 = 80;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SheetView {
    pub name: String,
    pub hidden: bool,
    /// Width of each shown column, in pixels.
    pub columns: Vec<f64>,
    pub rows: Vec<RowView>,
    pub styles: Vec<CellStyle>,
    /// Rows that exist in the file; more than `rows` when the sheet is long.
    pub total_rows: u32,
    /// Photos over its cells; only read for the result of a report.
    pub pictures: Vec<PictureView>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PictureView {
    /// The cell it starts in, and how far into it, in pixels.
    pub row: u32,
    pub col: u32,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    /// A `data:` address.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RowView {
    pub row: u32,
    pub height: f64,
    pub cells: Vec<CellView>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CellView {
    pub col: u32,
    pub text: String,
    pub style: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub formula: bool,
    /// Columns and rows it covers when merged.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub span: Option<(u32, u32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CellStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub size: f64,
    /// `#rrggbb`
    pub color: Option<String>,
    pub fill: Option<String>,
    pub align: Option<String>,
    pub valign: Option<String>,
    pub wrap: bool,
    /// Text turned on its side.
    pub vertical: bool,
    /// Which edges have a line: top, right, bottom, left.
    pub borders: [bool; 4],
}

/// What the app needs of the workbook-level parts, read once for all sheets.
pub struct Viewer {
    shared: Vec<String>,
    styles: Styles,
    theme: Vec<String>,
}

impl Viewer {
    pub fn new(package: &Package) -> Result<Self> {
        let shared = match package.workbook_part("sharedStrings")? {
            Some(part) if package.get(&part).is_some() => {
                package.document(&part)?.root.elements().map(rich_text).collect()
            }
            _ => vec![],
        };
        let theme = match package.workbook_part("theme")? {
            Some(part) if package.get(&part).is_some() => theme_colors(&package.document(&part)?.root),
            _ => vec![],
        };
        Ok(Self { shared, styles: Styles::load(package)?, theme })
    }

    pub fn sheets(&self, package: &Package) -> Result<Vec<SheetView>> {
        package
            .sheets()?
            .into_iter()
            .map(|entry| Ok(self.sheet(&package.document(&entry.path)?.root, entry.name, entry.hidden)))
            .collect()
    }

    /// The sheets with the photos the app put on them.
    pub fn sheets_with_pictures(&self, package: &Package) -> Result<Vec<SheetView>> {
        let mut views = self.sheets(package)?;
        for (view, entry) in views.iter_mut().zip(package.sheets()?) {
            view.pictures = pictures(package, &entry.path)?;
        }
        Ok(views)
    }

    fn sheet(&self, root: &Element, name: String, hidden: bool) -> SheetView {
        let widths = Widths::read(root);
        let default_height =
            root.child("sheetFormatPr").and_then(|f| f.attr("defaultRowHeight")?.parse().ok()).unwrap_or(15.0);
        let merges = read_merges(root);
        let covered = |r: u32, c: u32| {
            merges
                .iter()
                .any(|(a, b)| (a.row..=b.row).contains(&r) && (a.col..=b.col).contains(&c) && (r, c) != (a.row, a.col))
        };
        let mut rows = Vec::new();
        let mut styles: Vec<CellStyle> = Vec::new();
        let mut known: HashMap<u32, u32> = HashMap::new();
        let mut last_col = 0;
        let mut last_row = 0;
        let mut next = 1;
        for row in root.child("sheetData").iter().flat_map(|d| d.elements()) {
            let r = row.attr("r").and_then(|r| r.parse().ok()).unwrap_or(next);
            next = r + 1;
            let mut cells = Vec::new();
            let mut col = 0;
            for cell in row.elements() {
                col = cell.attr("r").and_then(CellRef::parse).map_or(col + 1, |c| c.col);
                if r > MAX_ROWS || col > MAX_COLS || covered(r, col) {
                    continue;
                }
                let xf = cell.attr("s").and_then(|s| s.parse().ok()).unwrap_or(0);
                let style = *known.entry(xf).or_insert_with(|| {
                    styles.push(self.style(xf));
                    styles.len() as u32 - 1
                });
                let text = self.text(cell, xf);
                let look = &styles[style as usize];
                if text.is_empty() && look.fill.is_none() && look.borders == [false; 4] {
                    // Nothing to see; keep it only as a merged heading's place.
                    if !merges.iter().any(|(a, _)| (a.row, a.col) == (r, col)) {
                        continue;
                    }
                }
                last_col = last_col.max(col);
                let span = merges
                    .iter()
                    .find(|(a, _)| (a.row, a.col) == (r, col))
                    .map(|(a, b)| (b.col.min(MAX_COLS) - a.col + 1, b.row - a.row + 1));
                cells.push(CellView { col, text, style, formula: cell.child("f").is_some(), span });
            }
            if !cells.is_empty() {
                last_row = last_row.max(r);
            }
            if r <= MAX_ROWS {
                let hidden = row.attr("hidden").is_some_and(|h| h == "1" || h == "true");
                let height = row.attr("ht").and_then(|h| h.parse().ok()).unwrap_or(default_height);
                rows.push(RowView { row: r, height: if hidden { 0.0 } else { height * 4.0 / 3.0 }, cells });
            }
        }
        for (_, b) in &merges {
            last_col = last_col.max(b.col.min(MAX_COLS));
        }
        rows.retain(|r: &RowView| r.row <= last_row);
        SheetView {
            name,
            hidden,
            columns: (1..=last_col.max(1)).map(|c| (widths.width(c) * 7.0 + 5.0).min(600.0)).collect(),
            rows,
            styles,
            total_rows: last_row,
            pictures: vec![],
        }
    }

    fn text(&self, cell: &Element, style: u32) -> String {
        let value = cell.child("v").map(|v| v.text()).unwrap_or_default();
        let text = match cell.attr("t") {
            Some("s") => {
                value.trim().parse::<usize>().ok().and_then(|i| self.shared.get(i).cloned()).unwrap_or_default()
            }
            Some("inlineStr") => cell.child("is").map(rich_text).unwrap_or_default(),
            Some("b") => (if value == "1" { "TRUE" } else { "FALSE" }).to_owned(),
            Some("str" | "e" | "d") => value,
            _ => match value.parse::<f64>() {
                Ok(n) => self.number(n, style),
                Err(_) => value,
            },
        };
        if self.styles.font_name(style).is_some_and(is_symbol) { symbol_text(&text) } else { text }
    }

    fn number(&self, n: f64, style: u32) -> String {
        let Some(format) = self.styles.number_format(style) else { return trim_number(n) };
        let text = if self.styles.is_date(style) {
            excel_date_text(n)
        } else {
            let decimals = format
                .split(';')
                .next()
                .and_then(|f| f.split_once('.'))
                .map_or(0, |(_, d)| d.chars().take_while(|c| *c == '0').count());
            if format.contains('%') {
                format!("{:.decimals$}%", n * 100.0)
            } else if format.contains('0') && decimals > 0 {
                format!("{n:.decimals$}")
            } else {
                trim_number(n)
            }
        };
        if format.to_ascii_lowercase().contains("[$-4000439]") || format.contains("[$-2000000]") {
            crate::bs_date::to_nepali_digits(&text)
        } else {
            text
        }
    }

    fn style(&self, index: u32) -> CellStyle {
        let mut out = CellStyle { size: self.styles.font_size(index), ..Default::default() };
        let Some(xf) = self.styles.xf(index) else { return out };
        let id = |name| xf.attr(name).and_then(|v| v.parse().ok()).unwrap_or(0);
        if let Some(font) = self.styles.item("fonts", id("fontId")) {
            let on = |name| font.child(name).is_some_and(|e| !matches!(e.attr("val"), Some("0" | "false" | "none")));
            out.bold = on("b");
            out.italic = on("i");
            out.underline = on("u");
            out.color = font.child("color").and_then(|c| self.color(c));
        }
        if let Some(pattern) = self.styles.item("fills", id("fillId")).and_then(|f| f.child("patternFill"))
            && pattern.attr("patternType") == Some("solid")
        {
            out.fill = pattern.child("fgColor").and_then(|c| self.color(c));
        }
        if let Some(border) = self.styles.item("borders", id("borderId")) {
            for (i, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
                out.borders[i] =
                    border.child(side).and_then(|b| b.attr("style")).is_some_and(|s| !s.is_empty() && s != "none");
            }
        }
        if let Some(alignment) = xf.child("alignment") {
            out.align = match alignment.attr("horizontal") {
                Some("center" | "centerContinuous") => Some("center".into()),
                Some("right") => Some("right".into()),
                Some("left" | "justify") => Some("left".into()),
                _ => None,
            };
            out.valign = alignment.attr("vertical").map(str::to_owned);
            out.wrap = matches!(alignment.attr("wrapText"), Some("1" | "true"));
            out.vertical = matches!(alignment.attr("textRotation"), Some("90" | "180" | "255"));
        }
        out
    }

    fn color(&self, e: &Element) -> Option<String> {
        if let Some(rgb) = e.attr("rgb") {
            let hex = rgb.get(rgb.len().checked_sub(6)?..)?;
            return hex.bytes().all(|b| b.is_ascii_hexdigit()).then(|| format!("#{}", hex.to_lowercase()));
        }
        if let Some(theme) = e.attr("theme").and_then(|t| t.parse::<usize>().ok()) {
            // Excel numbers light and dark the other way round than the theme file lists them.
            let index = match theme {
                0 => 1,
                1 => 0,
                2 => 3,
                3 => 2,
                n => n,
            };
            let base = self.theme.get(index)?;
            let tint = e.attr("tint").and_then(|t| t.parse().ok()).unwrap_or(0.0);
            return Some(tinted(base, tint));
        }
        let indexed = e.attr("indexed")?.parse::<usize>().ok()?;
        const PALETTE: [&str; 8] =
            ["#000000", "#ffffff", "#ff0000", "#00ff00", "#0000ff", "#ffff00", "#ff00ff", "#00ffff"];
        match indexed {
            0..=15 => Some(PALETTE[indexed % 8].to_owned()),
            22 => Some("#c0c0c0".into()),
            23 => Some("#808080".into()),
            _ => None,
        }
    }
}

/// Pictures anchored to one cell, as the app makes them (pictures.rs).
fn pictures(package: &Package, sheet: &str) -> Result<Vec<PictureView>> {
    use base64::Engine;
    let Some(drawing) = package.relationships(sheet)?.into_iter().find(|r| r.kind == "drawing") else {
        return Ok(vec![]);
    };
    if package.get(&drawing.target).is_none() {
        return Ok(vec![]);
    }
    let links = package.relationships(&drawing.target)?;
    let root = package.document(&drawing.target)?.root;
    let one = |anchor: &Element| -> Option<PictureView> {
        let pixels = |text: &str| text.trim().parse::<f64>().ok().map(|n| n / 9525.0);
        let from = anchor.child("from")?;
        let at = |name| from.child(name).map(|e| e.text());
        let size = anchor.child("ext")?;
        let link = anchor.child("pic")?.child("blipFill")?.child("blip")?.attr_local("embed")?.to_owned();
        let bytes = package.get(&links.iter().find(|l| l.id == link)?.target)?;
        let kind = crate::photo::extension(bytes);
        Some(PictureView {
            row: at("row")?.trim().parse::<u32>().ok()? + 1,
            col: at("col")?.trim().parse::<u32>().ok()? + 1,
            left: pixels(&at("colOff")?)?,
            top: pixels(&at("rowOff")?)?,
            width: pixels(size.attr("cx")?)?,
            height: pixels(size.attr("cy")?)?,
            source: format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)),
        })
    };
    Ok(root.elements().filter(|e| e.is("oneCellAnchor")).filter_map(one).filter(|p| p.row <= MAX_ROWS).collect())
}

fn rich_text(e: &Element) -> String {
    let mut out = String::new();
    for child in e.elements() {
        if child.is("t") {
            out.push_str(&child.text());
        } else if child.is("r") {
            let text = child.child("t").map(|t| t.text()).unwrap_or_default();
            let font = child.child("rPr").and_then(|p| p.child("rFont")).and_then(|f| f.attr("val"));
            if font.is_some_and(is_symbol) {
                out.push_str(&symbol_text(&text));
            } else {
                out.push_str(&text);
            }
        }
    }
    out.replace("_x000D_", "").replace('\r', "")
}

pub fn is_symbol(font: &str) -> bool {
    font.eq_ignore_ascii_case("symbol")
}

/// Tick marks as offices type them: letters that only look right in the Symbol font.
fn symbol_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'Ö' | '\u{f0d6}' | '√' => '✓',
            '´' | '\u{f0b4}' => '✗',
            '·' | '\u{f0b7}' => '•',
            c => c,
        })
        .collect()
}

fn theme_colors(root: &Element) -> Vec<String> {
    root.child("themeElements")
        .and_then(|t| t.child("clrScheme"))
        .iter()
        .flat_map(|s| s.elements())
        .map(|c| {
            c.elements()
                .next()
                .and_then(|v| v.attr("lastClr").or_else(|| v.attr("val")))
                .map_or("#000000".to_owned(), |v| format!("#{}", v.to_lowercase()))
        })
        .collect()
}

fn tinted(hex: &str, tint: f64) -> String {
    let channel = |i: usize| {
        let v = hex.get(1 + i * 2..3 + i * 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0) as f64;
        (if tint < 0.0 { v * (1.0 + tint) } else { v + (255.0 - v) * tint }).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02x}{:02x}{:02x}", channel(0), channel(1), channel(2))
}

impl SheetView {
    pub fn cell(&self, row: u32, col: u32) -> Option<&CellView> {
        self.rows.iter().find(|r| r.row == row)?.cells.iter().find(|c| c.col == col)
    }

    pub fn text(&self, row: u32, col: u32) -> &str {
        self.cell(row, col).map_or("", |c| c.text.trim())
    }

    /// For messages: `C7`.
    pub fn name_of(row: u32, col: u32) -> String {
        cell_name(row, col)
    }
}
