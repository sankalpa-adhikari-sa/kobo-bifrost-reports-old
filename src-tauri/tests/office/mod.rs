//! The made-up office form (fixtures/make.py) with other texts in its cells.

use kobo_bifrost_reports_lib::xlsx::Package;

const TEMPLATE: &[u8] = include_bytes!("../fixtures/office.xlsx");

/// Puts one text in the place of another in all sheets.
pub fn office(texts: &[(&str, &str)]) -> Vec<u8> {
    let mut package = Package::open(TEMPLATE).unwrap();
    let sheets: Vec<String> =
        package.names().filter(|n| n.starts_with("xl/worksheets/sheet")).map(str::to_owned).collect();
    for (old, new) in texts {
        let (old, new) = (format!("<t>{old}</t>"), format!("<t>{}</t>", new.replace('<', "&lt;").replace('>', "&gt;")));
        let mut found = false;
        for name in &sheets {
            let xml = String::from_utf8(package.get(name).unwrap().to_vec()).unwrap();
            found |= xml.contains(&old);
            package.set(name, xml.replace(&old, &new).into_bytes());
        }
        assert!(found, "{old} is not in the form");
    }
    package.save().unwrap()
}

/// With fields that people write into: some alone, some between words, one name in three cells.
#[allow(dead_code)]
pub fn with_fields() -> Vec<u8> {
    office(&[
        ("स्थान:", "स्थान: [स्थान]"),
        ("मिति:", "मिति [मिति] को सूची, [स्थान]"),
        ("ठेगाना", "ठेगाना [वडा]"),
        ("(क) कार्यक्रम", "(क) [कार्यक्रम]"),
        ("पुरानो एक", "[आवेदकको नाम]"),
        ("तयार गर्ने", "तयार गर्ने: [कर्मचारी]"),
        ("Visit", "[दर रु.]"),
        ("Decisions", "Decisions of [स्थान]"),
    ])
}
