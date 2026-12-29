//! Makes a template out of a finished Word file: names in brackets take the place of the texts
//! that are others the next time.

use std::ops::Range;

use regex::Regex;

use super::template::{GAP, clean, each_paragraph, own_text, replace, stories};
use crate::error::Result;
use crate::xlsx::Package;
use crate::xlsx::dom::{Element, Node};

/// A text of a paragraph that becomes a blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Its place in the list of `paragraphs`.
    pub paragraph: usize,
    pub text: String,
    pub name: String,
}

/// The paragraphs that say something, as they are read. A tab or a line break is a tab.
pub fn paragraphs(bytes: &[u8]) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for (_, mut document) in stories(&Package::open(bytes)?)? {
        in_order(&mut document.root.children, false, &mut |p, twin| {
            if !twin {
                out.extend(Some(words(p)).filter(|t| !t.trim().is_empty()));
            }
        });
    }
    Ok(out.into_iter().map(|t| t.replace(GAP, "\t")).collect())
}

/// The changes that can be made, in the order of the document: their text is in their paragraph,
/// and their name is one.
pub fn possible(paragraphs: &[String], changes: Vec<Change>) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    for (n, text) in paragraphs.iter().enumerate() {
        let mine: Vec<Change> = changes.iter().filter(|c| c.paragraph == n).filter_map(tidy).collect();
        let mut found: Vec<(usize, &Change)> =
            places(text, &mine).into_iter().map(|(range, i)| (range.start, &mine[i])).collect();
        found.sort_by_key(|(start, _)| *start);
        for (_, change) in found {
            // One text can stand there twice.
            if !out.contains(change) {
                out.push(change.clone());
            }
        }
    }
    out
}

/// What takes the place of some of a paragraph's text.
type Named = Vec<(Range<usize>, String)>;

/// The file with blanks in place of the texts.
pub fn with_blanks(bytes: &[u8], changes: &[Change]) -> Result<Vec<u8>> {
    let mut package = Package::open(bytes)?;
    let changes: Vec<Change> = changes.iter().filter_map(tidy).collect();
    let mut n = 0;
    for (path, mut document) in stories(&package)? {
        // Text boxes are in the file a second time, for older programs.
        let mut twins: Vec<(String, Named)> = Vec::new();
        in_order(&mut document.root.children, false, &mut |p, twin| {
            let text = words(p);
            if text.trim().is_empty() {
                return;
            }
            if twin {
                if let Some((_, same)) = twins.iter().find(|(t, _)| *t == text) {
                    replace(p, same);
                }
                return;
            }
            let mine: Vec<Change> = changes.iter().filter(|c| c.paragraph == n).cloned().collect();
            n += 1;
            let named = |(range, i): (Range<usize>, usize)| (range, format!("[{}]", mine[i].name));
            let found: Named = places(&text, &mine).into_iter().map(named).collect();
            if !found.is_empty() {
                replace(p, &found);
                twins.push((text, found));
            }
        });
        package.set(&path, document.to_bytes());
    }
    package.save()
}

fn words(p: &Element) -> String {
    own_text(std::slice::from_ref(&Node::Element(p.clone())), false)
}

/// Every paragraph; `f` also hears whether it is only another version of one before.
fn in_order(nodes: &mut [Node], twin: bool, f: &mut impl FnMut(&mut Element, bool)) {
    for node in nodes {
        let Node::Element(e) = node else { continue };
        if e.name == "mc:Fallback" {
            each_paragraph(&mut e.children, &mut |p| f(p, true));
            continue;
        }
        if e.name == "w:p" {
            f(e, twin);
        }
        in_order(&mut e.children, twin, f);
    }
}

/// A name that works in brackets, and none for what is no text or no name.
fn tidy(change: &Change) -> Option<Change> {
    let name = clean(&change.name.replace(['[', ']'], " "));
    let is_name = name.chars().count() > 1 && name.chars().count() <= 120 && name.chars().any(char::is_alphabetic);
    let text = change.text.trim();
    (is_name && !text.is_empty()).then(|| Change { name, text: text.to_owned(), ..change.clone() })
}

/// Where the texts are, with the number of the change. A longer one goes before one that is a
/// part of it, and of two changes with one text each takes its own place.
fn places(text: &str, changes: &[Change]) -> Vec<(Range<usize>, usize)> {
    let mut order: Vec<usize> = (0..changes.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(changes[*i].text.len()));
    let mut out: Vec<(Range<usize>, usize)> = Vec::new();
    for (k, &i) in order.iter().enumerate() {
        let same = |j: &&usize| changes[**j].text == changes[i].text;
        let more = order[k + 1..].iter().any(|j| same(&j));
        for range in whole(text, &changes[i].text) {
            if out.iter().any(|(r, _)| r.start < range.end && range.start < r.end) {
                continue;
            }
            out.push((range, i));
            if more {
                break;
            }
        }
    }
    out.sort_by_key(|(r, _)| r.start);
    out
}

/// The places of a text where it is not a part of a longer number or word: `2` is not in `2083`.
/// Nepali words end in another word's beginning (`रामले`), but never within a letter.
fn whole(text: &str, part: &str) -> Vec<Range<usize>> {
    let pattern: Vec<String> = part.split_whitespace().map(regex::escape).collect();
    // The kind of space is hard to see.
    let Ok(pattern) = Regex::new(&pattern.join(r"\s+")) else { return vec![] };
    let free = |r: &Range<usize>| {
        let (first, last) = (text[r.clone()].chars().next(), text[r.clone()].chars().next_back());
        let (before, after) = (text[..r.start].chars().next_back(), text[r.end..].chars().next());
        let both = |a: Option<char>, b: Option<char>, f: fn(char) -> bool| a.is_some_and(f) && b.is_some_and(f);
        !both(before, first, char::is_numeric)
            && !both(last, after, char::is_numeric)
            && !both(before, first, |c| c.is_alphabetic() || is_sign(c))
            && !both(last, after, |c| c.is_ascii_alphabetic())
            && !after.is_some_and(is_sign)
    };
    pattern.find_iter(text).map(|m| m.range()).filter(free).collect()
}

/// What belongs to the Nepali letter before it.
fn is_sign(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{903}' | '\u{93a}'..='\u{93c}' | '\u{93e}'..='\u{94f}' | '\u{951}'..='\u{957}' | '\u{962}' | '\u{963}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(paragraph: usize, text: &str, name: &str) -> Change {
        Change { paragraph, text: text.into(), name: name.into() }
    }

    fn blanked(text: &str, changes: &[Change]) -> String {
        let mut out = text.to_owned();
        for (range, i) in places(text, changes).into_iter().rev() {
            out.replace_range(range, &format!("[{}]", changes[i].name));
        }
        out
    }

    #[test]
    fn puts_names_in_place_of_whole_texts() {
        let two = [change(0, "2", "Pages"), change(0, "2083", "Year")];
        assert_eq!(blanked("In 2083 on 2 pages, 25 copies", &two), "In [Year] on [Pages] pages, 25 copies");
        let ram = [change(0, "राम", "नाम"), change(0, "राम थापा", "पूरा नाम")];
        assert_eq!(blanked("राम थापाको र रामले, रामेश", &ram), "[पूरा नाम]को र [नाम]ले, रामेश");
        assert_eq!(blanked("Ram and Ramesh", &[change(0, "Ram", "Name")]), "[Name] and Ramesh");
        // Another kind of space in the document.
        assert_eq!(blanked("Ram\u{a0} Thapa", &[change(0, "Ram Thapa", "Name")]), "[Name]");
    }

    #[test]
    fn one_text_can_be_two_things() {
        let both = [change(0, "5", "Goats"), change(0, "5", "Sheds")];
        assert_eq!(blanked("5 goats and 5 sheds", &both), "[Goats] goats and [Sheds] sheds");
        assert_eq!(blanked("5 goats, all 5", &both[..1]), "[Goats] goats, all [Goats]");
    }

    #[test]
    fn leaves_out_what_cannot_be_done() {
        let texts = ["श्री राम थापा".to_owned(), "Date:\t2083/09/12".to_owned()];
        let wished = vec![
            change(1, "2083/09/12", "[Date | of letter]"),
            change(0, "सीता", "नाम"),
            change(0, "राम थापा", "नाम"),
            change(0, "राम थापा", "1"),
            change(7, "राम", "नाम"),
        ];
        let kept = possible(&texts, wished);
        assert_eq!(kept, [change(0, "राम थापा", "नाम"), change(1, "2083/09/12", "Date / of letter")]);
    }
}
