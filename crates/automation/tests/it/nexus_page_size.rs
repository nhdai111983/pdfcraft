//! NexusOffice: `page_set_box` putting pages on another paper, and cutting them to what is on them.

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

fn call(a: &mut Automation, tool: &str, args: Value) -> Result<Value, String> {
    let out = a.call(tool, &args).map_err(|e| e.to_string())?;
    let Some(Content::Json(v)) = out.into_iter().next() else { panic!("{tool}: no result") };
    Ok(v)
}

/// A file of two pages of text, open.
fn document(a: &mut Automation, test: &str) -> (Value, std::path::PathBuf) {
    let bytes = pdfcraft_engine::Session::new().create_from_text("t", "Hồ sơ năng lực\u{c}Phụ lục").unwrap();
    let path = std::env::temp_dir().join(format!("nexus-page-size-{test}-{}.pdf", std::process::id()));
    std::fs::write(&path, bytes.as_ref()).unwrap();
    let doc = call(a, "doc_open", json!({ "path": path.to_string_lossy() })).unwrap()["doc"].clone();
    (doc, path)
}

/// The displayed size of a page (counted from 0), in whole points.
fn size(a: &Automation, page: usize) -> (i32, i32) {
    let doc = &a.session().docs()[0];
    let p = &doc.info.pages[page];
    (p.width.round() as i32, p.height.round() as i32)
}

#[test]
fn pages_go_on_another_paper_and_back() {
    let mut a = Automation::new();
    let (doc, path) = document(&mut a, "paper");
    let before = (size(&a, 0), size(&a, 1));
    call(&mut a, "page_set_box", json!({ "doc": doc, "pages": [1], "paper": "A3" })).unwrap();
    assert_eq!((size(&a, 0), size(&a, 1)), ((842, 1191), before.1));
    call(&mut a, "page_set_box", json!({ "doc": doc, "paper": [1000, 1300], "fit": false })).unwrap();
    assert_eq!((size(&a, 0), size(&a, 1)), ((1000, 1300), (1000, 1300)));
    let text = call(&mut a, "text_extract", json!({ "doc": doc })).unwrap();
    assert!(text.to_string().contains("Hồ sơ năng lực"), "{text}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn white_margins_are_cut_and_more_is_left_when_asked() {
    let mut a = Automation::new();
    let (doc, path) = document(&mut a, "margins");
    let before = size(&a, 0);
    call(&mut a, "page_set_box", json!({ "doc": doc, "white_margins": true, "keep": 20 })).unwrap();
    let kept = size(&a, 0);
    assert!(kept.0 < before.0 && kept.1 < before.1, "{before:?} {kept:?}");
    call(&mut a, "page_set_box", json!({ "doc": doc, "white_margins": true })).unwrap();
    let tight = size(&a, 0);
    assert!(tight.0 < kept.0 && tight.1 < kept.1, "{kept:?} {tight:?}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn what_makes_no_sense_is_refused_and_changes_nothing() {
    let mut a = Automation::new();
    let (doc, path) = document(&mut a, "refused");
    let before = size(&a, 0);
    let wrong = [
        json!({ "doc": doc, "paper": "A99" }),
        json!({ "doc": doc, "paper": [300] }),
        json!({ "doc": doc, "paper": [0, 300] }),
        json!({ "doc": doc, "paper": "A4", "white_margins": true }),
        json!({ "doc": doc, "paper": "A4", "margins": [1, 1, 1, 1] }),
    ];
    for args in wrong {
        assert!(call(&mut a, "page_set_box", args.clone()).is_err(), "{args}");
    }
    assert_eq!(size(&a, 0), before);
    let _ = std::fs::remove_file(path);
}
