//! A report's setup in one file, for a colleague: a zip with the design and the Excel or Word template.
//! It holds no submissions and no token.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::error::{Error, Result};
use crate::report::model::Design;

/// Raised when an older app could no longer read the file.
const FORMAT: u32 = 4;
/// What the first version can still read: a report without fields that people write into.
const WITHOUT_BLANKS: u32 = 3;
/// The file comes from outside: a small one could unpack to more than the memory holds.
const LARGEST: u64 = 100 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shared {
    format: u32,
    pub name: String,
    pub form_uid: String,
    pub form_name: String,
    pub template_name: String,
    pub design: Design,
}

impl Shared {
    pub fn new(name: String, form_uid: String, form_name: String, template_name: String, mut design: Design) -> Self {
        // What was written into the last file is about its people, and stays here.
        if let Some(word) = &mut design.word {
            word.written.clear();
            word.without.clear();
            word.chosen.clear();
        }
        design.blanks.written.clear();
        design.blanks.without.clear();
        let format = if design.blank_names().is_empty() { WITHOUT_BLANKS } else { FORMAT };
        Self { format, name, form_uid, form_name, template_name, design }
    }

    /// Every form it uses, once: its own first, then the ones it adds answers from.
    pub fn forms(&self) -> Vec<(&str, &str)> {
        let mut forms = vec![(self.form_uid.as_str(), self.form_name.as_str())];
        for link in &self.design.links {
            if !forms.iter().any(|(uid, _)| *uid == link.form_uid) {
                forms.push((&link.form_uid, &link.form_name));
            }
        }
        forms
    }

    pub fn pack(&self, template: &[u8]) -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("report.json", SimpleFileOptions::default()).map_err(Error::other)?;
        zip.write_all(&serde_json::to_vec_pretty(self)?)?;
        zip.start_file("template", SimpleFileOptions::default()).map_err(Error::other)?;
        zip.write_all(template)?;
        Ok(zip.finish().map_err(Error::other)?.into_inner())
    }

    pub fn unpack(bytes: &[u8]) -> Result<(Self, Vec<u8>)> {
        let wrong = || Error::msg("This is not a shared report. Choose a file that ends in .koboreport.");
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| wrong())?;
        let mut part = |name: &str| -> Result<Vec<u8>> {
            let mut text = Vec::new();
            zip.by_name(name).map_err(|_| wrong())?.take(LARGEST + 1).read_to_end(&mut text).map_err(|_| wrong())?;
            if text.len() as u64 > LARGEST { Err(Error::msg("This file is too large.")) } else { Ok(text) }
        };
        let json = part("report.json")?;
        // Before the rest, which a newer app may write in another way.
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        if serde_json::from_slice::<Format>(&json).map_err(|_| wrong())?.format > FORMAT {
            return Err(Error::msg(
                "This report was shared from a newer version of the app. Update the app, then open it again.",
            ));
        }
        Ok((serde_json::from_slice(&json).map_err(|_| wrong())?, part("template")?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_other_files() {
        assert!(Shared::unpack(b"hello").unwrap_err().to_string().contains(".koboreport"));
        let mut shared = Shared::new("a".into(), "f".into(), "F".into(), "t.xlsx".into(), Design::default());
        assert_eq!(Shared::unpack(&shared.pack(b"xy").unwrap()).unwrap().1, b"xy");
        shared.format = FORMAT + 1;
        assert!(Shared::unpack(&shared.pack(b"xy").unwrap()).unwrap_err().to_string().contains("newer"));
    }
}
