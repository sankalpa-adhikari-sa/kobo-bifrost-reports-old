//! Puts photos over the cells they belong to. In Excel a picture lies on a sheet's drawing, which
//! says at which cell it starts and how large it is.

use std::collections::HashMap;

use super::dom::{Document, Element, Node};
use super::package::Package;
use crate::error::Result;
use crate::photo::{Photo, extension, fitted};

/// Excel measures drawings in units of 1/9525 of a pixel.
const EMU: f64 = 9525.0;
const MARGIN: f64 = 3.0;
/// Pixels to keep however small the cell is: people enlarge photos to look at them.
const SMALLEST: f64 = 640.0;

const MAIN: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const LINKS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A cell with photos, and the room there: the widths of its columns and heights of its rows in
/// pixels, more than one of each when it is merged.
#[derive(Debug, Clone)]
pub struct Place {
    pub row: u32,
    pub col: u32,
    pub widths: Vec<f64>,
    pub heights: Vec<f64>,
    pub photos: Vec<Photo>,
}

impl Place {
    /// Width and height for each photo; several stand next to each other.
    fn slot(&self) -> (f64, f64) {
        let width = self.widths.iter().sum::<f64>() / self.photos.len().max(1) as f64;
        ((width - 2.0 * MARGIN).max(1.0), (self.heights.iter().sum::<f64>() - 2.0 * MARGIN).max(1.0))
    }
}

pub fn add_pictures(
    package: &mut Package,
    sheet: &str,
    places: &[Place],
    photos: &HashMap<String, Vec<u8>>,
) -> Result<()> {
    if places.is_empty() {
        return Ok(());
    }
    // One file for each photo, sharp enough for the largest place it is shown at.
    let mut sizes: HashMap<&str, f64> = HashMap::new();
    for place in places {
        let (width, height) = place.slot();
        for photo in &place.photos {
            let size = sizes.entry(&photo.id).or_insert(SMALLEST);
            *size = size.max(width.max(height) * 2.5);
        }
    }

    let drawing = drawing_of(package, sheet)?;
    let mut doc = package.document(&drawing)?;
    let mut next = 1 + highest_id(&doc.root);
    let mut files: HashMap<&str, (String, f64, f64)> = HashMap::new();
    for place in places {
        let (width, height) = place.slot();
        for (i, photo) in place.photos.iter().enumerate() {
            if !files.contains_key(photo.id.as_str()) {
                let kept = photos.get(&photo.id);
                let Some((bytes, w, h)) = kept.and_then(|b| fitted(b, sizes[photo.id.as_str()] as u32)) else {
                    continue;
                };
                let ending = extension(&bytes);
                let part = package.free_name("xl/media/photo", ending);
                package.set(&part, bytes);
                package.set_default_type(ending, &format!("image/{ending}"))?;
                let link = package.add_relationship(&drawing, "image", &part)?;
                files.insert(&photo.id, (link, f64::from(w), f64::from(h)));
            }
            let (link, w, h) = &files[photo.id.as_str()];
            let scale = (width / w).min(height / h);
            let (shown_w, shown_h) = (w * scale, h * scale);
            // In the middle of its room.
            let x = i as f64 * (width + 2.0 * MARGIN) + MARGIN + (width - shown_w) / 2.0;
            let y = MARGIN + (height - shown_h) / 2.0;
            let picture = anchor(&doc.root, place, (x, y), (shown_w, shown_h), next, link, &photo.name);
            doc.root.children.push(Node::Element(picture));
            next += 1;
        }
    }
    package.set(&drawing, doc.to_bytes());
    Ok(())
}

/// The drawing of a sheet, made when it has none.
fn drawing_of(package: &mut Package, sheet: &str) -> Result<String> {
    if let Some(r) = package.relationships(sheet)?.into_iter().find(|r| r.kind == "drawing")
        && package.get(&r.target).is_some()
    {
        return Ok(r.target);
    }
    let part = package.free_name("xl/drawings/drawing", "xml");
    let root = Element::new("xdr:wsDr").with_attr("xmlns:xdr", DRAWING).with_attr("xmlns:a", MAIN);
    package.set(&part, Document::new(root).to_bytes());
    package.set_type(&part, "application/vnd.openxmlformats-officedocument.drawing+xml")?;
    let link = package.add_relationship(sheet, "drawing", &part)?;
    package.edit(sheet, |root| {
        // The schema fixes the order of a sheet's parts, and Excel insists on it.
        const AFTER: [&str; 9] = [
            "legacyDrawing",
            "legacyDrawingHF",
            "drawingHF",
            "picture",
            "oleObjects",
            "controls",
            "webPublishItems",
            "tableParts",
            "extLst",
        ];
        let at = root
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if AFTER.iter().any(|a| e.is(a))))
            .unwrap_or(root.children.len());
        let drawing = root.sibling("drawing").with_attr("xmlns:r", LINKS).with_attr("r:id", link);
        root.children.insert(at, Node::Element(drawing));
    })?;
    Ok(part)
}

fn highest_id(drawing: &Element) -> u32 {
    let own = drawing.attr("id").filter(|_| drawing.is("cNvPr")).and_then(|i| i.parse().ok()).unwrap_or(0);
    drawing.elements().map(highest_id).fold(own, u32::max)
}

/// Which of several columns or rows a distance ends in, and how far into it.
fn step_into(sizes: &[f64], mut distance: f64) -> (u32, f64) {
    for (i, size) in sizes.iter().enumerate() {
        if distance < *size || i + 1 == sizes.len() {
            return (i as u32, distance);
        }
        distance -= size;
    }
    (0, distance)
}

fn anchor(root: &Element, place: &Place, at: (f64, f64), size: (f64, f64), id: u32, link: &str, name: &str) -> Element {
    let emu = |pixels: f64| ((pixels * EMU).round() as i64).to_string();
    let x = |name: &str| root.sibling(name);
    let a = |name: &str| Element::new(format!("a:{name}"));
    let (right, dx) = step_into(&place.widths, at.0);
    let (down, dy) = step_into(&place.heights, at.1);
    let extent = |e: Element| e.with_attr("cx", emu(size.0)).with_attr("cy", emu(size.1));
    x("oneCellAnchor")
        .with_attr("xmlns:a", MAIN)
        .with_attr("xmlns:r", LINKS)
        .with_child(
            // Counted from zero.
            x("from")
                .with_child(x("col").with_text((place.col - 1 + right).to_string()))
                .with_child(x("colOff").with_text(emu(dx)))
                .with_child(x("row").with_text((place.row - 1 + down).to_string()))
                .with_child(x("rowOff").with_text(emu(dy))),
        )
        .with_child(extent(x("ext")))
        .with_child(
            x("pic")
                .with_child(
                    x("nvPicPr")
                        .with_child(x("cNvPr").with_attr("id", id.to_string()).with_attr("name", name))
                        .with_child(x("cNvPicPr").with_child(a("picLocks").with_attr("noChangeAspect", "1"))),
                )
                .with_child(
                    x("blipFill")
                        .with_child(a("blip").with_attr("r:embed", link))
                        .with_child(a("stretch").with_child(a("fillRect"))),
                )
                .with_child(
                    x("spPr")
                        .with_child(
                            a("xfrm")
                                .with_child(a("off").with_attr("x", "0").with_attr("y", "0"))
                                .with_child(extent(a("ext"))),
                        )
                        .with_child(a("prstGeom").with_attr("prst", "rect").with_child(a("avLst"))),
                ),
        )
        .with_child(x("clientData"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_column_under_a_distance() {
        assert_eq!(step_into(&[50.0, 30.0, 40.0], 10.0), (0, 10.0));
        assert_eq!(step_into(&[50.0, 30.0, 40.0], 85.0), (2, 5.0));
        assert_eq!(step_into(&[50.0], 70.0), (0, 70.0));
    }
}
