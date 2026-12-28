//! NexusOffice: `page_extract` into a folder keeps the files that are there. Once a page is
//! extracted and deleted the next one has its number, and that file is the deleted page's only copy.

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

fn call(a: &mut Automation, tool: &str, args: Value) -> Result<Value, String> {
    let out = a.call(tool, &args).map_err(|e| e.to_string())?;
    let Some(Content::Json(v)) = out.into_iter().next() else { panic!("{tool}: no result") };
    Ok(v)
}

/// A folder of its own and a file of three pages of text, open.
fn document(a: &mut Automation, test: &str) -> (Value, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("nexus-extract-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bytes = pdfcraft_engine::Session::new().create_from_text("t", "Trang A\u{c}Trang B\u{c}Trang C").unwrap();
    std::fs::write(dir.join("t.pdf"), bytes.as_ref()).unwrap();
    let doc = call(a, "doc_open", json!({ "path": dir.join("t.pdf").to_string_lossy() })).unwrap()["doc"].clone();
    (doc, dir)
}

#[test]
fn extracting_again_never_replaces_an_earlier_file() {
    let mut a = Automation::new();
    let (doc, dir) = document(&mut a, "again");
    let out = dir.join("out");
    let mut written = Vec::new();
    for delete in [true, true, false] {
        let args = json!({ "doc": doc, "pages": [1], "separate": true, "delete": delete, "out_dir": out.to_string_lossy() });
        written.push(call(&mut a, "page_extract", args).unwrap()["files"][0].as_str().unwrap().to_string());
    }
    for (file, text) in written.iter().zip(["Trang A", "Trang B", "Trang C"]) {
        let part = call(&mut a, "doc_open", json!({ "path": file })).unwrap()["doc"].clone();
        let shown = call(&mut a, "text_extract", json!({ "doc": part })).unwrap().to_string();
        assert!(shown.contains(text), "{file} should hold {text}: {shown}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn with_no_name_left_nothing_is_replaced_or_deleted() {
    let mut a = Automation::new();
    let (doc, dir) = document(&mut a, "full");
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    // Page 2's own name, as the tool gives it, and every numbered one.
    let args =
        |pages: Value, delete: bool| json!({ "doc": doc, "pages": pages, "separate": true, "delete": delete, "out_dir": out.to_string_lossy() });
    let first = call(&mut a, "page_extract", args(json!([2]), false)).unwrap()["files"][0].as_str().unwrap().to_string();
    std::fs::write(&first, "keep").unwrap();
    let stem = std::path::Path::new(&first).file_stem().unwrap().to_string_lossy().into_owned();
    for n in 2..10_000 {
        std::fs::write(out.join(format!("{stem} ({n}).pdf")), "").unwrap();
    }
    let before = std::fs::read_dir(&out).unwrap().count();
    call(&mut a, "page_extract", args(json!([1, 2]), true)).unwrap_err();
    assert_eq!(std::fs::read(&first).unwrap(), b"keep");
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), before, "page 1's file is taken back");
    assert_eq!(a.session().docs()[0].info.pages.len(), 3, "no page is deleted");
    std::fs::remove_dir_all(dir).unwrap();
}
