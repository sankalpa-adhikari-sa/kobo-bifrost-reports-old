//! Photos of submissions: the right way up, and no larger than an Excel file needs.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

/// What an answer to a photo question stands for, with where to get it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    /// Kobo's id of the file; the same photo has it in every download.
    pub id: String,
    /// The file name, written where the photo itself cannot be.
    pub name: String,
    pub url: String,
    /// The server's own smaller copy.
    pub smaller: Option<String>,
}

/// Enough for a photo as wide as a printed page.
const LONGEST: u32 = 1280;

/// Makes a downloaded photo ready to keep. Written anew it also loses what phones hide in it,
/// such as the place it was taken. None when it is not a picture.
pub fn prepare(bytes: &[u8]) -> Option<Vec<u8>> {
    ready(bytes, LONGEST)
}

fn ready(bytes: &[u8], longest: u32) -> Option<Vec<u8>> {
    let mut decoder = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    let turned = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(turned) = turned {
        picture.apply_orientation(turned);
    }
    write(shrink(picture, longest))
}

/// The longest side a scan or a photo of a paper is read at. Larger ones are made smaller anyway.
const LONGEST_TO_READ: u32 = 2576;

/// The same for a paper someone wants read: large enough for small handwriting.
pub fn for_reading(bytes: &[u8]) -> Option<Vec<u8>> {
    ready(bytes, LONGEST_TO_READ)
}

/// A kept photo with its size, made smaller when it is much larger than `longest`.
pub fn fitted(bytes: &[u8], longest: u32) -> Option<(Vec<u8>, u32, u32)> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let (width, height) = reader.into_dimensions().ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    if u64::from(width.max(height)) * 10 <= u64::from(longest) * 13 {
        return Some((bytes.to_vec(), width, height));
    }
    let small = shrink(image::load_from_memory(bytes).ok()?, longest);
    let (width, height) = (small.width(), small.height());
    Some((write(small)?, width, height))
}

pub fn extension(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") { "png" } else { "jpeg" }
}

fn shrink(picture: DynamicImage, longest: u32) -> DynamicImage {
    if picture.width().max(picture.height()) <= longest {
        return picture;
    }
    picture.resize(longest, longest, FilterType::Triangle)
}

/// Signatures are drawn on a see-through background, which a JPEG would turn black.
fn write(picture: DynamicImage) -> Option<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    if picture.color().has_alpha() {
        picture.write_to(&mut out, ImageFormat::Png).ok()?;
    } else {
        picture.to_rgb8().write_with_encoder(JpegEncoder::new_with_quality(&mut out, 85)).ok()?;
    }
    Some(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        let mut picture = RgbImage::from_pixel(width, height, Rgb([0, 0, 200]));
        // Red on the left.
        for y in 0..height {
            for x in 0..width / 4 {
                picture.put_pixel(x, y, Rgb([200, 0, 0]));
            }
        }
        write(picture.into()).unwrap()
    }

    /// A JPEG with the mark phones leave when they were held upright.
    fn turned(bytes: &[u8]) -> Vec<u8> {
        let exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut out = bytes[..2].to_vec();
        out.extend([0xFF, 0xE1]);
        out.extend((exif.len() as u16 + 2).to_be_bytes());
        out.extend(exif);
        out.extend(&bytes[2..]);
        out
    }

    #[test]
    fn turns_and_shrinks() {
        let ready = prepare(&turned(&jpeg(2560, 1920))).unwrap();
        assert!(!ready.windows(4).any(|w| w == b"Exif"));
        let picture = image::load_from_memory(&ready).unwrap().to_rgb8();
        assert_eq!(picture.dimensions(), (960, 1280));
        // Turned a quarter to the right, the left edge is on top.
        assert!(picture.get_pixel(480, 20).0[0] > 150 && picture.get_pixel(480, 1200).0[2] > 150);

        let (small, width, height) = fitted(&ready, 640).unwrap();
        assert_eq!((width, height, extension(&small)), (480, 640, "jpeg"));
        assert!(small.len() < ready.len());
        assert_eq!(fitted(&small, 600).unwrap().0, small, "not worth making smaller");
    }

    #[test]
    fn keeps_signatures_and_refuses_other_files() {
        let signature = RgbaImage::from_pixel(40, 20, Rgba([0, 0, 0, 0]));
        assert_eq!(extension(&prepare(&write(signature.into()).unwrap()).unwrap()), "png");
        assert!(prepare(b"%PDF-1.7").is_none());
        assert!(prepare(&jpeg(50, 50)[..60]).is_none());
    }
}
