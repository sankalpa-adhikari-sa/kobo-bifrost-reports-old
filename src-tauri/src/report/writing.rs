//! How a Word file usually writes dates, numbers and lists: by its own language, and by whether
//! the office is in Nepal, which has its own calendar and its own way to group numbers.

use serde::Serialize;
use ts_rs::TS;

use super::model::{DateStyle, Digits, Format, WriteAs};
use crate::docx::Template;

/// First guesses. Every blank can be set to something else.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Writing {
    pub digits: Digits,
    pub date: DateStyle,
    pub month: DateStyle,
    pub year: DateStyle,
    pub money: WriteAs,
    /// An amount in words, unless the name of its blank is in another language.
    pub words: WriteAs,
    /// Between the last two of several answers. None for a language the app does not know.
    pub and: Option<String>,
}

impl Writing {
    pub fn of(template: &Template, nepal: bool) -> Self {
        let nepali = nepal && template.is_devanagari();
        let either = |here, elsewhere| if nepali { here } else { elsewhere };
        Self {
            digits: if nepali { Digits::Nepali } else { Digits::AsIs },
            date: either(DateStyle::BsFull, DateStyle::DayFirst),
            month: either(DateStyle::BsMonth, DateStyle::Month),
            // Also a letter in English is about the financial year of its country.
            year: if nepal { DateStyle::BsYear } else { DateStyle::Year },
            money: if nepal { WriteAs::Money } else { WriteAs::MoneyThousands },
            words: if nepali { WriteAs::Words } else { WriteAs::WordsEnglish },
            and: template.and().map(str::to_owned),
        }
    }

    pub fn plain(&self) -> Format {
        Format { digits: self.digits, ..Default::default() }
    }

    /// The language an amount is written out in, going by "in words" in the blank's own name.
    pub fn words_for(&self, name: &str) -> WriteAs {
        if name.chars().any(|c| ('\u{900}'..='\u{97f}').contains(&c)) { WriteAs::Words } else { self.words }
    }
}
