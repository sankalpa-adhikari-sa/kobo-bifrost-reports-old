//! Amounts of money: worked out from one another, and written in figures or in words.

use super::suggest::has_word;
use crate::bs_date::to_ascii_digits;

#[rustfmt::skip]
const WORDS: [&str; 100] = [
    "शून्य", "एक", "दुई", "तीन", "चार", "पाँच", "छ", "सात", "आठ", "नौ",
    "दश", "एघार", "बाह्र", "तेह्र", "चौध", "पन्ध्र", "सोह्र", "सत्र", "अठार", "उन्नाइस",
    "बीस", "एक्काइस", "बाइस", "तेइस", "चौबीस", "पच्चीस", "छब्बीस", "सत्ताइस", "अट्ठाइस", "उनन्तीस",
    "तीस", "एकतीस", "बत्तीस", "तेत्तीस", "चौँतीस", "पैँतीस", "छत्तीस", "सैँतीस", "अठतीस", "उनन्चालीस",
    "चालीस", "एकचालीस", "बयालीस", "त्रिचालीस", "चवालीस", "पैँतालीस", "छयालीस", "सतचालीस", "अठचालीस", "उनन्चास",
    "पचास", "एकाउन्न", "बाउन्न", "त्रिपन्न", "चउन्न", "पचपन्न", "छपन्न", "सन्ताउन्न", "अन्ठाउन्न", "उनन्साठी",
    "साठी", "एकसट्ठी", "बयसट्ठी", "त्रिसट्ठी", "चौँसट्ठी", "पैँसट्ठी", "छयसट्ठी", "सतसट्ठी", "अठसट्ठी", "उनन्सत्तरी",
    "सत्तरी", "एकहत्तर", "बहत्तर", "त्रिहत्तर", "चौहत्तर", "पचहत्तर", "छयहत्तर", "सतहत्तर", "अठहत्तर", "उनासी",
    "असी", "एकासी", "बयासी", "त्रियासी", "चौरासी", "पचासी", "छयासी", "सतासी", "अठासी", "उनान्नब्बे",
    "नब्बे", "एकान्नब्बे", "बयान्नब्बे", "त्रियान्नब्बे", "चौरान्नब्बे", "पन्चान्नब्बे", "छयान्नब्बे", "सन्तान्नब्बे", "अन्ठान्नब्बे", "उनान्सय",
];

/// Rupees and paisa, or dollars and cents; none for what is no amount.
fn split(n: f64) -> Option<(u64, u64)> {
    let paisa = (n.abs() * 100.0).round();
    (n.is_finite() && paisa < 1e17).then_some((paisa as u64 / 100, paisa as u64 % 100))
}

/// 1,49,589.00
pub fn money(n: f64) -> String {
    grouped(n, 2)
}

/// 149,589.00
pub fn money_in_thousands(n: f64) -> String {
    grouped(n, 3)
}

/// Three digits before the point, and groups of `size` before them.
fn grouped(n: f64, size: usize) -> String {
    let Some((rupees, paisa)) = split(n) else { return n.to_string() };
    let digits = rupees.to_string();
    let (rest, last) = digits.split_at(digits.len().saturating_sub(3));
    let mut groups: Vec<&str> = Vec::new();
    let mut end = rest.len();
    while end > 0 {
        let start = end.saturating_sub(size);
        groups.insert(0, &rest[start..end]);
        end = start;
    }
    groups.push(last);
    format!("{}{}.{paisa:02}", if n < 0.0 { "-" } else { "" }, groups.join(","))
}

/// एक लाख उनन्चास हजार पाँच सय उनान्नब्बे रुपैया पचास पैसा
pub fn in_words(n: f64) -> String {
    let Some((rupees, paisa)) = split(n) else { return n.to_string() };
    let mut out = format!("{} रुपैया", words(rupees));
    if paisa > 0 {
        out += &format!(" {} पैसा", words(paisa));
    }
    if n < 0.0 { format!("ऋण {out}") } else { out }
}

fn words(n: u64) -> String {
    if n < 100 {
        return WORDS[n as usize].into();
    }
    let mut out = Vec::new();
    let mut left = n;
    for (size, name) in [
        (100_000_000_000, "खर्ब"),
        (1_000_000_000, "अर्ब"),
        (10_000_000, "करोड"),
        (100_000, "लाख"),
        (1000, "हजार"),
        (100, "सय"),
    ] {
        if left >= size {
            out.push(format!("{} {name}", words(left / size)));
            left %= size;
        }
    }
    if left > 0 {
        out.push(words(left));
    }
    out.join(" ")
}

#[rustfmt::skip]
const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// one hundred forty-nine thousand five hundred eighty-nine and 50/100. What it is an amount of
/// stands next to it in the file.
pub fn in_english(n: f64) -> String {
    let Some((whole, cents)) = split(n) else { return n.to_string() };
    let mut out = english(whole);
    if cents > 0 {
        out += &format!(" and {cents:02}/100");
    }
    if n < 0.0 { format!("minus {out}") } else { out }
}

fn english(n: u64) -> String {
    let small = |n: u64| match (n / 10, n % 10) {
        (0 | 1, _) => ONES[n as usize].to_owned(),
        (tens, 0) => TENS[tens as usize].to_owned(),
        (tens, ones) => format!("{}-{}", TENS[tens as usize], ONES[ones as usize]),
    };
    let mut out = Vec::new();
    let mut left = n;
    for (size, name) in [
        (1_000_000_000_000, "trillion"),
        (1_000_000_000, "billion"),
        (1_000_000, "million"),
        (1000, "thousand"),
        (100, "hundred"),
    ] {
        if left >= size {
            out.push(format!("{} {name}", english(left / size)));
            left %= size;
        }
    }
    if left > 0 || out.is_empty() {
        out.push(small(left));
    }
    out.join(" ")
}

/// Going by the name of a blank or a question.
pub fn is_amount(name: &str) -> bool {
    ["रकम", "रु", "लागत", "amount", "cost", "price"].iter().any(|w| has_word(name, w))
}

/// A number as people write it: `रु १,४९,५८९/-`, `50%`.
pub fn read_number(text: &str) -> Option<f64> {
    let text = to_ascii_digits(text);
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let negative = text[..start].ends_with('-') && !text[..start].ends_with("/-");
    let number: String = text[start..].chars().take_while(|c| c.is_ascii_digit() || ".,".contains(*c)).collect();
    let n: f64 = number.replace(',', "").trim_end_matches('.').parse().ok()?;
    Some(if negative { -n } else { n })
}

/// Works out `[total] * 50% - [advance]`; none when a blank has no number or it is no sum.
pub fn calculate(formula: &str, blank: &mut dyn FnMut(&str) -> Option<f64>) -> Option<f64> {
    let text: Vec<char> = to_ascii_digits(formula).replace(['×', 'x', 'X'], "*").replace('÷', "/").chars().collect();
    let mut sum = Sum { text, at: 0, blank };
    let n = sum.terms()?;
    sum.space();
    (sum.at == sum.text.len() && n.is_finite()).then_some(n)
}

/// The blanks a sum needs.
pub fn names_in(formula: &str) -> Vec<String> {
    let mut names = Vec::new();
    calculate(formula, &mut |name| {
        names.push(name.to_owned());
        Some(1.0)
    });
    names
}

struct Sum<'a> {
    text: Vec<char>,
    at: usize,
    blank: &'a mut dyn FnMut(&str) -> Option<f64>,
}

impl Sum<'_> {
    fn space(&mut self) {
        while self.text.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }

    fn next(&mut self, wanted: &str) -> Option<char> {
        self.space();
        let c = *self.text.get(self.at)?;
        wanted.contains(c).then(|| {
            self.at += 1;
            c
        })
    }

    fn terms(&mut self) -> Option<f64> {
        let mut n = self.factors()?;
        while let Some(sign) = self.next("+-") {
            let m = self.factors()?;
            n = if sign == '+' { n + m } else { n - m };
        }
        Some(n)
    }

    fn factors(&mut self) -> Option<f64> {
        let mut n = self.one()?;
        while let Some(sign) = self.next("*/") {
            let m = self.one()?;
            n = if sign == '*' { n * m } else { n / m };
        }
        Some(n)
    }

    fn one(&mut self) -> Option<f64> {
        if self.next("-").is_some() {
            return Some(-self.one()?);
        }
        let mut n = if self.next("(").is_some() {
            let n = self.terms()?;
            self.next(")")?;
            n
        } else if self.next("[").is_some() {
            let end = self.at + self.text[self.at..].iter().position(|c| *c == ']')?;
            let name: String = self.text[self.at..end].iter().collect();
            self.at = end + 1;
            (self.blank)(name.trim())?
        } else {
            self.space();
            let number = self.text[self.at..].iter().take_while(|c| c.is_ascii_digit() || **c == '.' || **c == ',');
            let number: String = number.collect();
            self.at += number.chars().count();
            number.replace(',', "").parse().ok()?
        };
        while self.next("%").is_some() {
            n /= 100.0;
        }
        Some(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_amounts() {
        assert_eq!(money(149589.0), "1,49,589.00");
        assert_eq!(money(-12345678.905), "-1,23,45,678.91");
        assert_eq!((money(0.5), money(999.0), money(1000.0)), ("0.50".into(), "999.00".into(), "1,000.00".into()));
        assert_eq!(money_in_thousands(149589.0), "149,589.00");
        assert_eq!(money_in_thousands(-12345678.905), "-12,345,678.91");
        assert_eq!(in_english(149589.0), "one hundred forty-nine thousand five hundred eighty-nine");
        assert_eq!(in_english(-2_000_040.5), "minus two million forty and 50/100");
        assert_eq!((in_english(0.0), in_english(18.0)), ("zero".into(), "eighteen".into()));
        assert_eq!(in_words(149589.0), "एक लाख उनन्चास हजार पाँच सय उनान्नब्बे रुपैया");
        assert_eq!(in_words(74794.5), "चौहत्तर हजार सात सय चौरान्नब्बे रुपैया पचास पैसा");
        assert_eq!(in_words(20_000_100.0), "दुई करोड एक सय रुपैया");
        assert_eq!(in_words(0.0), "शून्य रुपैया");
    }

    #[test]
    fn works_out_what_an_agreement_needs() {
        let mut blank = |name: &str| (name == "कुल लागत").then_some(149589.0);
        assert_eq!(calculate("[कुल लागत] * ५०%", &mut blank), Some(74794.5));
        assert_eq!(calculate("([कुल लागत] - 1,49,000) / 2 + -1", &mut blank), Some(293.5));
        assert_eq!(calculate("[आधा] * 2", &mut blank), None);
        for wrong in ["", "2 +", "2 3", "(2", "1/0", "[x"] {
            assert_eq!(calculate(wrong, &mut blank), None, "{wrong}");
        }
    }

    #[test]
    fn reads_numbers_people_write() {
        assert_eq!(read_number("रु १,४९,५८९।-"), Some(149589.0));
        assert_eq!((read_number("-5.50"), read_number("लागत"), read_number("12.")), (Some(-5.5), None, Some(12.0)));
    }
}
