use super::*;
use crate::{Align, BlockStyle};

/// A page of 10-point Helvetica: each text with its place, and whatever else is drawn.
fn page(texts: &[(&str, f64, f64)], drawn: &str) -> Document {
    let mut content = String::from(drawn);
    for (text, x, y) in texts {
        content.push_str(&format!("\nBT /F1 10 Tf 12 TL {x} {y} Td"));
        for row in text.split('\n') {
            content.push_str(&format!(" ({row}) Tj T*"));
        }
        content.push_str(" ET");
    }
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut xref = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for (i, o) in objects.iter().enumerate() {
        xref.push_str(&format!("{:010} 00000 n \n", out.len()));
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let start = out.len();
    out.push_str(&format!("{xref}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", objects.len() + 1));
    Document::open(std::sync::Arc::new(out.into_bytes())).unwrap()
}

const BODY: &str = "The first paragraph has two rows here\nand this is the second of them";
const NEXT: &str = "What follows it on the page";

/// The first baseline of the paragraph that starts with `text`.
fn at(doc: &Document, text: &str) -> f64 {
    let lines = text_lines(doc, 0).unwrap();
    lines.iter().find(|l| l.text.starts_with(text)).unwrap_or_else(|| panic!("{text}: {lines:?}")).baseline()[1]
}

fn index(doc: &Document, text: &str) -> usize {
    text_blocks(doc, 0).unwrap().iter().position(|b| b.text.starts_with(text)).unwrap()
}

fn spaced(doc: &Document, text: &str) -> Spacing {
    spacing(&text_blocks(doc, 0).unwrap(), &text_lines(doc, 0).unwrap(), index(doc, text))
}

fn set(doc: &mut Document, text: &str, style: BlockStyle) -> Result<(), EditError> {
    let i = index(doc, text);
    let said = text_blocks(doc, 0).unwrap()[i].editor_text.clone();
    rewrite_block(doc, 0, i, Some(&said), &style).map(|_| ())
}

#[test]
fn the_space_around_a_paragraph_is_measured_set_and_read_back() {
    // 12-point steps; 6 points more over the second paragraph, and a footer far below.
    let mut doc = page(&[("Title", 50.0, 450.0), (BODY, 50.0, 420.0), (NEXT, 50.0, 390.0), ("Page 1", 50.0, 30.0)], "");
    let was = spaced(&doc, "The first");
    assert_eq!((was.lines, was.before, was.after), (Some(1.2), Some(18.0), Some(6.0)), "{was:?}");
    set(&mut doc, "The first", BlockStyle { space_before: Some(8.0), space_after: Some(20.0), ..Default::default() }).unwrap();
    let now = spaced(&doc, "The first");
    assert_eq!((now.lines, now.before, now.after), (Some(1.2), Some(8.0), Some(20.0)), "{now:?}");
    assert!((at(&doc, "The first") - 430.0).abs() < 0.01 && (at(&doc, "What follows") - 386.0).abs() < 0.01);
    assert_eq!((at(&doc, "Title"), at(&doc, "Page 1")), (450.0, 30.0), "what is above and the footer stay");
}

#[test]
fn a_wider_line_spacing_moves_what_follows_as_much() {
    let mut doc = page(&[(BODY, 50.0, 420.0), (NEXT, 50.0, 390.0), ("And one more", 50.0, 372.0)], "");
    set(&mut doc, "The first", BlockStyle { line_spacing: Some(2.0), push: true, ..Default::default() }).unwrap();
    assert!((at(&doc, "and this") - 400.0).abs() < 0.01);
    assert!((at(&doc, "What follows") - 382.0).abs() < 0.1 && (at(&doc, "And one more") - 364.0).abs() < 0.1, "the gaps stay");
    // Without `push` only the paragraph changes, as before.
    let mut doc = page(&[(BODY, 50.0, 420.0), (NEXT, 50.0, 380.0)], "");
    set(&mut doc, "The first", BlockStyle { line_spacing: Some(1.5), ..Default::default() }).unwrap();
    assert_eq!(at(&doc, "What follows"), 380.0);
}

#[test]
fn typing_moves_what_follows_only_when_it_is_in_the_way() {
    let longer = format!("{BODY}\nand a third row\nand a fourth");
    let typed = |second: f64, drawn: &str| {
        let mut doc = page(&[(BODY, 50.0, 420.0), (NEXT, 50.0, second)], drawn);
        let before = doc.clone();
        let i = index(&doc, "The first");
        rewrite_block(&mut doc, 0, i, Some(&longer), &BlockStyle { push: true, ..Default::default() }).unwrap();
        (at(&doc, "What follows"), covers(&before, &doc, 0))
    };
    assert_eq!(typed(300.0, ""), (300.0, false), "there is room");
    let (moved, covered) = typed(390.0, "");
    assert!((moved - 366.0).abs() < 0.1 && !covered, "{moved}");
    // A line drawn under what follows: a table's. It can't move, so nothing does, and that is said.
    assert_eq!(typed(390.0, "50 386 m 300 386 l S 50 402 m 300 402 l S"), (390.0, true));
}

#[test]
fn a_space_that_has_no_room_is_refused_and_changes_nothing() {
    let refused = |texts: &[(&str, f64, f64)], drawn: &str, style: BlockStyle| {
        let mut doc = page(texts, drawn);
        let error = set(&mut doc, "The first", style).unwrap_err().to_string();
        assert_eq!(at(&doc, "The first"), texts[0].2, "nothing moved: {error}");
        error
    };
    let after = |v| BlockStyle { space_after: Some(v), ..Default::default() };
    assert!(refused(&[(BODY, 50.0, 60.0), (NEXT, 50.0, 30.0)], "", after(60.0)).contains("no room"), "the page's end");
    assert!(refused(&[(BODY, 50.0, 420.0), (NEXT, 50.0, 390.0)], "50 386 m 300 386 l S", after(60.0)).contains("no room"), "a table");
    assert!(refused(&[(BODY, 50.0, 420.0)], "", after(-1.0)).contains("points"));
    assert!(refused(&[(BODY, 50.0, 420.0)], "", after(f64::NAN)).contains("points"));
}

#[test]
fn a_column_moves_without_the_one_beside_it() {
    let beside = "Another column\nruns down\nbeside the\nfirst one\nfor a while\nto here";
    let mut doc = page(&[(BODY, 30.0, 420.0), (NEXT, 30.0, 390.0), (beside, 260.0, 420.0)], "");
    set(&mut doc, "The first", BlockStyle { space_after: Some(16.0), ..Default::default() }).unwrap();
    assert!((at(&doc, "What follows") - 380.0).abs() < 0.1);
    assert_eq!((at(&doc, "Another"), at(&doc, "to here")), (420.0, 360.0));
}

#[test]
fn rows_that_wrapped_are_joined_and_rows_ended_by_hand_are_not() {
    let block = TextBlock {
        editor_text: "one two\nthree four\nend.\nNew one\nwraps".into(),
        reflow_text: "one two three four end.\nNew one wraps".into(),
        ..text_blocks(&page(&[("x", 50.0, 420.0)], ""), 0).unwrap().remove(0)
    };
    assert_eq!(joined(&block, &block.editor_text), block.reflow_text);
    assert_eq!(joined(&block, "one two\nthree 3 four\nend.\nNew one\nwraps"), "one two three 3 four end.\nNew one wraps", "a word typed");
    assert_eq!(joined(&block, "one two\nthree\nfour\nend.\nNew one\nwraps"), "one two three\nfour end.\nNew one wraps", "Enter typed");
}

#[test]
fn a_justified_paragraph_is_known_when_it_is_read_again() {
    let text = "Words of several lengths fill the rows of this paragraph and more of them follow until the last one ends early";
    let mut doc = page(&[(text, 50.0, 420.0)], "");
    set(&mut doc, "Words", BlockStyle { width: Some(170.0), ..Default::default() }).unwrap();
    assert!(!spaced(&doc, "Words").justified);
    set(&mut doc, "Words", BlockStyle { align: Some(Align::Justify), ..Default::default() }).unwrap();
    assert!(spaced(&doc, "Words").justified, "{:?}", text_blocks(&doc, 0).unwrap());
}

#[test]
fn a_paragraph_stays_one_at_any_line_spacing_and_apart_from_its_heading() {
    let mut doc = page(&[(BODY, 50.0, 420.0), (NEXT, 50.0, 390.0)], "BT /F1 16 Tf 24 TL 50 446 Td (Heading) Tj T* ET");
    assert_eq!(text_blocks(&doc, 0).unwrap().len(), 3, "{:?}", text_blocks(&doc, 0).unwrap());
    for lines in [3.0, 0.8, 2.0] {
        set(&mut doc, "The first", BlockStyle { line_spacing: Some(lines), push: true, ..Default::default() }).unwrap();
        let blocks = text_blocks(&doc, 0).unwrap();
        assert_eq!(blocks.len(), 3, "{lines}: {blocks:?}");
        assert_eq!(spaced(&doc, "The first").lines, Some(lines));
    }
}

#[test]
fn a_list_item_that_wraps_hangs_in_one_style_and_in_several() {
    let item = "- An item long enough to go on to a second row of the page and to a third one";
    for bold in [false, true] {
        let mut doc = page(&[(item, 50.0, 420.0), ("- Another item", 50.0, 408.0)], "");
        let i = index(&doc, "- An item");
        let ranges = if bold {
            vec![crate::RangeStyle {
                range: 2..9,
                family: None,
                resource: None,
                size: None,
                color: Some([1.0, 0.0, 0.0]),
                underline: None,
                char_spacing: None,
                scale: None,
            }]
        } else {
            Vec::new()
        };
        let style = BlockStyle { width: Some(150.0), hanging: true, ranges, align: Some(Align::Justify), ..Default::default() };
        rewrite_block(&mut doc, 0, i, Some(&format!("{item}\n- Its next one")), &style).unwrap();
        let (blocks, lines) = (text_blocks(&doc, 0).unwrap(), text_lines(&doc, 0).unwrap());
        let list = &blocks[index(&doc, "- An item")];
        assert_eq!(list.editor_text.matches("\n- ").count(), 1, "both items in one paragraph: {list:?}");
        let side = |at: usize| {
            list.rows
                .iter()
                .map(|r| r.iter().map(|i| lines[*i].rect).reduce(|a, b| [a[0].min(b[0]), 0.0, a[2].max(b[2]), 0.0]).unwrap()[at])
                .collect::<Vec<_>>()
        };
        let (left, right) = (side(0), side(2));
        assert!(left.len() >= 4, "{list:?}");
        assert!(left[1] > left[0] + 5.0 && (left[2] - left[1]).abs() < 0.1 && (left[left.len() - 1] - left[0]).abs() < 0.1, "bold {bold}: {left:?}");
        assert!(right[0] < 200.5 && (right[1] - right[0]).abs() < 3.5, "bold {bold}: the rows that wrap end at one edge {right:?}");
    }
}

/// Another program's lines of nearly one length: each keeps its place in a list, while prose of as
/// many rows wraps anew.
#[test]
fn lines_that_each_start_a_sentence_are_not_taken_for_one_that_wrapped() {
    let own = [("Name who is on duty and send the list", 50.0, 420.0), ("Check the lights", 50.0, 408.0), ("Back up the data", 50.0, 396.0)];
    let prose = [("Name who is on duty and send the list", 50.0, 420.0), ("to the head office", 50.0, 408.0), ("before the holiday", 50.0, 396.0)];
    let soft = |rows: &[(&str, f64, f64)]| {
        let doc = page(rows, "");
        let blocks = text_blocks(&doc, 0).unwrap();
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        wraps(&blocks[0], &blocks[0].editor_text).len()
    };
    assert_eq!(soft(&own), 0);
    assert!(soft(&prose) > 0);
}
