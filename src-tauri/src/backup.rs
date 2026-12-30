//! Everything a person set up, in one file, for another computer or a bad day: a zip with the
//! reports, their Excel and Word templates, the corrected answers and what was written about people.
//! No token and no submissions, but it is about people, so the file is for its owner only.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::db::{Correction, Fact};
use crate::error::{Error, Result};
use crate::report::model::Design;
use crate::schedule::Schedule;

/// Raised when an older app could no longer read the file.
const FORMAT: u32 = 4;
/// What the first version can still read: reports without fields that people write into.
const WITHOUT_BLANKS: u32 = 3;
/// More than anyone's reports: a small file could unpack to more than the memory holds.
const LARGEST: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    format: u32,
    pub saved_at: String,
    /// Name of every form that is mentioned, by its id.
    pub forms: Vec<(String, String)>,
    pub reports: Vec<SavedReport>,
    pub corrections: Vec<SavedCorrection>,
    /// What was called fine when answers were checked, by form.
    pub accepted: Vec<(String, String)>,
    /// What the office wrote about people.
    #[serde(default)]
    pub facts: Vec<SavedFact>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReport {
    pub name: String,
    pub form_uid: String,
    pub template_name: String,
    pub design: Design,
    pub schedule: Schedule,
    #[serde(skip)]
    pub template: Vec<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCorrection {
    pub form_uid: String,
    #[serde(flatten)]
    pub correction: Correction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFact {
    pub form_uid: String,
    #[serde(flatten)]
    pub fact: Fact,
}

impl Backup {
    pub fn new(
        saved_at: String,
        forms: Vec<(String, String)>,
        reports: Vec<SavedReport>,
        corrections: Vec<SavedCorrection>,
        accepted: Vec<(String, String)>,
        facts: Vec<SavedFact>,
    ) -> Self {
        let format = if reports.iter().all(|r| r.design.blank_names().is_empty()) { WITHOUT_BLANKS } else { FORMAT };
        Self { format, saved_at, forms, reports, corrections, accepted, facts }
    }

    pub fn pack(&self) -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let mut add = |name: &str, bytes: &[u8]| -> Result<()> {
            zip.start_file(name, SimpleFileOptions::default()).map_err(Error::other)?;
            Ok(zip.write_all(bytes)?)
        };
        add("backup.json", &serde_json::to_vec_pretty(self)?)?;
        for (i, report) in self.reports.iter().enumerate() {
            add(&format!("templates/{i}"), &report.template)?;
        }
        Ok(zip.finish().map_err(Error::other)?.into_inner())
    }

    pub fn unpack(bytes: &[u8]) -> Result<Self> {
        let wrong = || Error::msg("This is not a backup of this app. Choose a file that ends in .kobobackup.");
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| wrong())?;
        let mut left = LARGEST;
        let mut part = |name: &str| -> Result<Vec<u8>> {
            let mut data = Vec::new();
            zip.by_name(name).map_err(|_| wrong())?.take(left).read_to_end(&mut data).map_err(|_| wrong())?;
            left -= data.len() as u64;
            if left == 0 { Err(Error::msg("This file is too large.")) } else { Ok(data) }
        };
        let json = part("backup.json")?;
        // Before the rest, which a newer app may write in another way.
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        if serde_json::from_slice::<Format>(&json).map_err(|_| wrong())?.format > FORMAT {
            return Err(Error::msg(
                "This backup was made by a newer version of the app. Update the app, then open it again.",
            ));
        }
        let mut backup: Self = serde_json::from_slice(&json).map_err(|_| wrong())?;
        for (i, report) in backup.reports.iter_mut().enumerate() {
            report.template = part(&format!("templates/{i}"))?;
        }
        Ok(backup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_other_files() {
        assert!(Backup::unpack(b"hello").unwrap_err().to_string().contains(".kobobackup"));
        let mut backup = Backup::new("now".into(), vec![], vec![], vec![], vec![], vec![]);
        assert_eq!(Backup::unpack(&backup.pack().unwrap()).unwrap().saved_at, "now");
        backup.format = FORMAT + 1;
        assert!(Backup::unpack(&backup.pack().unwrap()).unwrap_err().to_string().contains("newer"));
    }

    #[test]
    fn the_first_version_opens_what_it_can_read() {
        let of = |design: Design| {
            let report = SavedReport {
                name: "x".into(),
                form_uid: "a".into(),
                template_name: "x.xlsx".into(),
                design,
                schedule: Schedule::default(),
                template: vec![],
            };
            Backup::new("now".into(), vec![], vec![report], vec![], vec![], vec![]).format
        };
        assert_eq!(of(Design::default()), WITHOUT_BLANKS);
        let field = crate::report::model::Part::Blank { name: "place".into(), was: Some("town".into()) };
        assert_eq!(of(Design { file_name: vec![field], ..Default::default() }), FORMAT);
    }
}
