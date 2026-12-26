//! NexusOffice: bulleted and numbered lists in a page's text. A page has no lists, only rows that
//! start with a mark; a paragraph rewritten as a list ([`crate::BlockStyle::hanging`]) wraps its
//! items under their own text, not under the mark.
//!
//! A text here is a paragraph as its editor has it: a row for each `\n`, some of which are only
//! where a row wrapped (`wraps`, their places in the text).

use std::ops::{Range, RangeInclusive};

/// The marks an item can start with, followed by a space.
const BULLETS: [char; 9] = ['•', '◦', '▪', '‣', '⁃', '-', '–', '—', '*'];
/// The mark a new bulleted list gets.
const BULLET: char = '•';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Bullet,
    Number,
}

/// An item's mark: its length with the spaces after it, in bytes, and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    len: usize,
    what: What,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Bullet(char),
    /// A number and the character after it.
    Number(u32, char),
    /// "a)": known, so that it hangs, but not counted on.
    Letter,
}

fn mark(row: &str) -> Option<Mark> {
    let first = row.chars().next()?;
    let digits = row.bytes().take_while(u8::is_ascii_digit).count();
    let (what, end) = if BULLETS.contains(&first) {
        (What::Bullet(first), first.len_utf8())
    } else if (1..=3).contains(&digits) {
        let after = row.get(digits..)?.chars().next().filter(|c| matches!(c, '.' | ')'))?;
        (What::Number(row.get(..digits)?.parse().ok()?, after), digits + 1)
    } else if first.is_alphabetic() && row.get(first.len_utf8()..)?.starts_with(')') {
        (What::Letter, first.len_utf8() + 1)
    } else {
        return None;
    };
    let rest = row.get(end..)?;
    let spaces = rest.len() - rest.trim_start_matches([' ', '\u{a0}']).len();
    (spaces > 0 || rest.is_empty()).then_some(Mark { len: end + spaces, what })
}

/// The mark `row` starts with, the spaces after it included: how far its wrapped rows hang.
pub(crate) fn lead(row: &str) -> &str {
    mark(row).and_then(|m| row.get(..m.len)).unwrap_or_default()
}

/// Whether `row` starts as a list's item does.
pub fn is_item(row: &str) -> bool {
    mark(row).is_some()
}

/// The items of `text`: its rows, those that wrapped with the one they continue.
pub fn items(text: &str, wraps: &[usize]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (at, _) in text.match_indices('\n').filter(|(at, _)| !wraps.contains(at)) {
        out.push(start..at);
        start = at + 1;
    }
    out.push(start..text.len());
    out
}

/// The items `selection` touches (a caret touches one), or all with none.
pub fn touched(text: &str, wraps: &[usize], selection: Option<&Range<usize>>) -> RangeInclusive<usize> {
    let items = items(text, wraps);
    let last = items.len().saturating_sub(1);
    let Some(s) = selection else { return 0..=last };
    let at = |byte: usize| items.iter().position(|r| byte <= r.end).unwrap_or(last);
    // A selection that ends at the start of an item doesn't take it in.
    let end = if s.end > s.start && items.iter().any(|r| r.start == s.end) { s.end - 1 } else { s.end };
    at(s.start)..=at(end)
}

/// The kind of list all of `which` items (the empty ones aside) are in.
pub fn kind_of(text: &str, wraps: &[usize], which: RangeInclusive<usize>) -> Option<ListKind> {
    let all = items(text, wraps);
    let mut kinds = all.get(which)?.iter().filter_map(|r| text.get(r.clone())).filter(|t| !t.trim().is_empty()).map(|t| match mark(t)?.what {
        What::Bullet(_) => Some(ListKind::Bullet),
        What::Number(..) => Some(ListKind::Number),
        What::Letter => None,
    });
    let first = kinds.next()??;
    kinds.all(|k| k == Some(first)).then_some(first)
}

/// `text` with `which` items made items of a `kind` of list, or none, whatever they were. Empty
/// rows stay empty. A list beside them goes on: it gives its mark, and is numbered anew.
pub fn set(text: &str, wraps: &[usize], which: RangeInclusive<usize>, kind: Option<ListKind>) -> String {
    let mut rows: Vec<String> = items(text, wraps).into_iter().map(|r| text.get(r).unwrap_or_default().to_string()).collect();
    let before = which.start().checked_sub(1).and_then(|i| rows.get(i)).and_then(|r| mark(r)).map(|m| m.what);
    let (mut number, after) = match before {
        Some(What::Number(n, after)) => (n.saturating_add(1), after),
        _ => (1, '.'),
    };
    let bullet = match before {
        Some(What::Bullet(c)) => c,
        _ => BULLET,
    };
    for row in rows.get_mut(which).into_iter().flatten() {
        if row.trim().is_empty() {
            continue;
        }
        let words = row.get(lead(row).len()..).unwrap_or_default().to_string();
        *row = match kind {
            Some(ListKind::Bullet) => format!("{bullet} {words}"),
            Some(ListKind::Number) => format!("{number}{after} {words}"),
            None => words,
        };
        number = number.saturating_add(1);
    }
    count(&mut rows);
    rows.join("\n")
}

/// Numbers that follow one another count up from the first.
fn count(rows: &mut [String]) {
    let mut last: Option<u32> = None;
    for row in rows {
        last = match mark(row) {
            Some(Mark { len, what: What::Number(n, after) }) => {
                let right = last.map_or(n, |l| l.saturating_add(1));
                if right != n {
                    *row = format!("{right}{after} {}", row.get(len..).unwrap_or_default());
                }
                Some(right)
            }
            _ => None,
        };
    }
}

/// What Enter does in a list: `text` has just got a `\n` at `at`. In an item it starts the next
/// one; in an item with no words it ends the list there instead. Returns the text and where the
/// caret goes, or `None` outside a list.
pub fn entered(text: &str, wraps: &[usize], at: usize) -> Option<(String, usize)> {
    let rows = items(text, wraps);
    let i = rows.iter().position(|r| r.end == at)?;
    let item = text.get(rows.get(i)?.clone())?;
    let m = mark(item)?;
    let own = item.get(..m.len)?;
    let mut all: Vec<String> = rows.iter().map(|r| text.get(r.clone()).unwrap_or_default().to_string()).collect();
    let next = i + 1;
    let caret = if item.get(m.len..)?.trim().is_empty() {
        // The mark goes, and so does the row Enter made.
        all.get_mut(i)?.clear();
        if all.get(next).is_some_and(|r| r.trim().is_empty()) {
            all.remove(next);
        }
        (i, 0)
    } else {
        let lead = match m.what {
            What::Number(n, after) => format!("{}{after} ", n.saturating_add(1)),
            What::Bullet(_) => format!("{} ", own.trim_end()),
            What::Letter => return None,
        };
        let row = all.get_mut(next)?;
        *row = format!("{lead}{}", row.trim_start());
        (next, lead.len())
    };
    count(&mut all);
    let start: usize = all.iter().take(caret.0).map(|r| r.len() + 1).sum();
    Some((all.join("\n"), start + caret.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_a_bullet_or_a_number_before_a_space() {
        for (row, lead_is) in [("• một", "• "), ("-  hai", "-  "), ("12. ba", "12. "), ("3) bốn", "3) "), ("a) năm", "a) "), ("•", "•")]
        {
            assert_eq!(lead(row), lead_is, "{row}");
        }
        for row in ["1.5 kg", "2027. Năm", "-5 độ", "Ông A. nói", "", "Một"] {
            assert!(!is_item(row), "{row}");
        }
    }

    #[test]
    fn a_list_is_put_on_and_taken_off_the_items_chosen() {
        let text = "Một\nHai\n\nBa";
        let bullets = set(text, &[], 0..=3, Some(ListKind::Bullet));
        assert_eq!(bullets, "• Một\n• Hai\n\n• Ba");
        assert_eq!(kind_of(&bullets, &[], 0..=3), Some(ListKind::Bullet));
        let numbers = set(&bullets, &[], 0..=1, Some(ListKind::Number));
        assert_eq!(numbers, "1. Một\n2. Hai\n\n• Ba");
        assert_eq!(kind_of(&numbers, &[], 0..=3), None, "of two kinds");
        assert_eq!(set(&numbers, &[], 0..=3, None), text);
        // The list above goes on, with its own mark; the one below counts on.
        assert_eq!(set("- a\nb", &[], 1..=1, Some(ListKind::Bullet)), "- a\n- b");
        assert_eq!(set("4) a\nb\n5) c", &[], 1..=1, Some(ListKind::Number)), "4) a\n5) b\n6) c");
    }

    #[test]
    fn a_row_that_wrapped_is_of_its_item() {
        let text = "Một mục dài\nxuống dòng\nMục hai";
        let wraps = [text.find('\n').unwrap()];
        assert_eq!(items(text, &wraps).len(), 2);
        assert_eq!(set(text, &wraps, 0..=1, Some(ListKind::Number)), "1. Một mục dài\nxuống dòng\n2. Mục hai");
        let caret = text.find("xuống").unwrap();
        assert_eq!(touched(text, &wraps, Some(&(caret..caret))), 0..=0);
        assert_eq!(touched(text, &wraps, None), 0..=1);
        let second = text.find("Mục hai").unwrap();
        assert_eq!(touched(text, &wraps, Some(&(0..second))), 0..=0, "up to the next item, not into it");
    }

    #[test]
    fn enter_starts_the_next_item_and_leaves_the_list_from_an_empty_one() {
        let typed = |before: &str, after: &str| entered(&format!("{before}\n{after}"), &[], before.len());
        let (text, caret) = typed("1. Một", "\n2. Hai").unwrap();
        assert_eq!((text.as_str(), &text[..caret]), ("1. Một\n2. \n3. Hai", "1. Một\n2. "));
        let (text, caret) = typed("• Một ha", "i ba").unwrap();
        assert_eq!((text.as_str(), &text[..caret]), ("• Một ha\n• i ba", "• Một ha\n• "), "an item is split");
        let (text, caret) = typed("- Một\n- ", "").unwrap();
        assert_eq!((text.as_str(), caret), ("- Một\n", text.len()), "out of the list");
        assert_eq!(typed("Không phải mục", ""), None);
    }
}
