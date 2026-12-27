use super::*;
use crate::{DocId, Session};

const A4: PageSize = PageSize { width: 595.28, height: 841.89, fit: true, turn: true };

fn open(pages: &[&str]) -> (Session, DocId) {
    let mut s = Session::new();
    let bytes = Session::new().create_from_text("t", &pages.join("\u{c}")).unwrap();
    let id = s.open_new("t.pdf", bytes).unwrap();
    (s, id)
}

/// Where the text of `page` starts, as fractions of the page as people see it.
fn text_at(s: &Session, id: DocId, page: usize) -> (f64, f64) {
    use pdfcraft_render::{RenderConfig, RequestKind};
    let doc = s.get(id).unwrap();
    let mut r = PageRenderer::new(doc.bytes.clone(), RenderConfig::default());
    let text = r.render(RenderRequest { page, kind: RequestKind::Text, scale: 1.0, ..Default::default() }).text.unwrap();
    let [x, y, ..] = text.glyphs[0].rect;
    let p = &doc.info.pages[page];
    (f64::from(x / p.width), f64::from(y / p.height))
}

fn size(s: &Session, id: DocId, page: usize) -> (i32, i32) {
    let p = &s.get(id).unwrap().info.pages[page];
    (p.width.round() as i32, p.height.round() as i32)
}

fn change(s: &mut Session, id: DocId, pages: Vec<usize>, size: PageSize) {
    s.apply(id, Edit::ChangePageSize { pages, size }).unwrap();
}

#[test]
fn a_page_moves_to_the_new_paper_with_what_it_shows() {
    let (mut s, id) = open(&["one", "two"]);
    let before = size(&s, id, 0);
    let half = PageSize { width: f64::from(before.0) / 2.0, height: f64::from(before.1) / 2.0, ..A4 };
    let at = text_at(&s, id, 0);
    change(&mut s, id, vec![0], half);
    assert!((size(&s, id, 0).0 * 2 - before.0).abs() <= 1);
    assert_eq!(size(&s, id, 1), before, "the other page stays");
    let now = text_at(&s, id, 0);
    assert!((at.0 - now.0).abs() < 0.01 && (at.1 - now.1).abs() < 0.01, "{at:?} {now:?}");
    assert!(s.undo(id).is_ok() && size(&s, id, 0) == before);
}

#[test]
fn a_wide_or_turned_page_gets_the_paper_turned() {
    let (mut s, id) = open(&["one", "two"]);
    // Page 1 turned on its side, page 2 cut to a wide strip.
    s.apply(id, Edit::RotatePages { pages: vec![0], degrees: 90 }).unwrap();
    s.apply(id, Edit::SetPageBox { pages: vec![1], which: PageBox::Crop, spec: BoxSpec::Rect([0.0, 300.0, 500.0, 600.0]) }).unwrap();
    change(&mut s, id, vec![0, 1], A4);
    assert_eq!((size(&s, id, 0), size(&s, id, 1)), ((842, 595), (842, 595)));
    change(&mut s, id, vec![0], PageSize { turn: false, ..A4 });
    assert_eq!(size(&s, id, 0), (595, 842), "upright as people see it");
}

/// A comment and a place a link goes to stay on what they belong to.
#[test]
fn comments_and_destinations_move_with_the_page() {
    let mut doc = Cos::new_empty();
    pdfcraft_organize::insert_blank_page(&mut doc, 0, 200.0, 400.0).unwrap();
    let page = pdfcraft_organize::pages(&doc).unwrap()[0].obj;
    let mut link = Dict::new();
    link.set(b"Subtype".to_vec(), Object::name("Link"));
    link.set(b"Rect".to_vec(), reals([10.0, 20.0, 30.0, 40.0]));
    link.set(b"DA".to_vec(), Object::String(PdfString::literal(b"/Helv 12 Tf 0 g".to_vec())));
    link.set(b"Dest".to_vec(), Object::Array(vec![Object::Ref(page), Object::name("XYZ"), Object::Real(50.0), Object::Real(100.0), Object::Null]));
    let link = doc.add(link);
    doc.update_dict(page, |d| d.set(b"Annots".to_vec(), Object::Array(vec![Object::Ref(link)]))).unwrap();
    resize(&mut doc, &[0], PageSize { width: 600.0, height: 800.0, fit: true, turn: true }).unwrap();
    // Twice as large, and 100 points in from the left of the wider paper.
    let d = doc.get(link).as_dict().cloned().unwrap();
    assert_eq!(numbers(&doc, d.get(b"Rect")), Some(vec![120.0, 40.0, 160.0, 80.0]));
    let dest = d.get(b"Dest").and_then(Object::as_array).cloned().unwrap();
    assert_eq!((dest[2].as_f64(), dest[3].as_f64(), dest[4].as_f64()), (Some(200.0), Some(200.0), None));
    assert!(String::from_utf8_lossy(&d.get(b"DA").and_then(Object::as_string).unwrap().bytes).contains("24.00 Tf"));
}

#[test]
fn without_fitting_the_content_keeps_its_size_in_the_middle() {
    let (mut s, id) = open(&["one"]);
    let (w, h) = size(&s, id, 0);
    let at = text_at(&s, id, 0);
    let big = PageSize { width: f64::from(w) + 200.0, height: f64::from(h) + 100.0, fit: false, turn: true };
    change(&mut s, id, vec![0], big);
    let now = text_at(&s, id, 0);
    let moved = now.0 * big.width - at.0 * f64::from(w);
    assert!((moved - 100.0).abs() < 2.0, "{moved}");
}

#[test]
fn white_margins_go_and_the_text_stays() {
    let (mut s, id) = open(&["one", ""]);
    let before = size(&s, id, 0);
    let edit = cut_margins(&Look::at(s.get(id).unwrap()), &[0, 1], 10.0, &|| true).unwrap().unwrap();
    s.apply(id, edit).unwrap();
    let after = size(&s, id, 0);
    assert!(after.0 < before.0 / 2 && after.1 < before.1 / 4 && after.0 > 20, "{after:?}");
    assert_eq!(size(&s, id, 1), before, "a blank page stays");
    let (x, y) = text_at(&s, id, 0);
    assert!((0.0..0.6).contains(&x) && (0.0..0.6).contains(&y), "{x} {y}");
    let blank = cut_margins(&Look::at(s.get(id).unwrap()), &[1], 10.0, &|| true).unwrap();
    assert!(blank.is_none(), "nothing to cut");
    let stopped = cut_margins(&Look::at(s.get(id).unwrap()), &[0], 0.0, &|| false).unwrap();
    assert!(stopped.is_none(), "stopped before the first page");
}

#[test]
fn sizes_and_pages_that_make_no_sense_are_refused() {
    let (mut s, id) = open(&["one"]);
    for (pages, width) in [(vec![0], f64::NAN), (vec![0], 0.0), (vec![0], 1e9), (vec![7], 595.0)] {
        assert!(s.apply(id, Edit::ChangePageSize { pages, size: PageSize { width, ..A4 } }).is_err(), "{width}");
    }
    assert!(cut_margins(&Look::at(s.get(id).unwrap()), &[7], 0.0, &|| true).is_err());
    assert_eq!(paper("a4"), Some((595.28, 841.89)));
}

/// The look is of the file as it is now.
#[test]
fn margins_are_found_on_the_edited_page() {
    let (mut s, id) = open(&["one"]);
    change(&mut s, id, vec![0], PageSize { width: 1190.0, height: 1684.0, fit: true, turn: true });
    let edit = cut_margins(&Look::at(s.get(id).unwrap()), &[0], 0.0, &|| true).unwrap().unwrap();
    s.apply(id, edit).unwrap();
    let (x, y) = text_at(&s, id, 0);
    assert!(x < 0.3 && y < 0.5, "{x} {y}");
}
