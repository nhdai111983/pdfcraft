//! NexusOffice: the OCR tools take the languages the engines that can run read: the built-in
//! engine's, and those an installed Tesseract has data for (Vietnamese among them).

use std::path::PathBuf;

use pdfcraft_automation::{Automation, Content, ToolError};
use serde_json::{Value, json};

/// A fresh directory for one test.
fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pdfcraft-nexus-ocr-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn auto(dir: &std::path::Path) -> Automation {
    Automation::new().with_root(dir).unwrap().with_clock(|| 1_700_000_000)
}

fn ok(a: &mut Automation, tool: &str, args: Value) -> Value {
    match a.call(tool, &args) {
        Ok(mut c) => match c.remove(0) {
            Content::Json(v) => v,
            other => panic!("{tool}: expected JSON, got {other:?}"),
        },
        Err(e) => panic!("{tool} {args}: {e}"),
    }
}

fn page_text(a: &mut Automation, doc: u64) -> String {
    let pages = ok(a, "text_extract", json!({ "doc": doc }));
    pages["pages"].as_array().unwrap().iter().map(|p| p["text"].as_str().unwrap().to_string()).collect::<Vec<_>>().join("\n")
}

/// What `ocr_status` says of Tesseract and Vietnamese: (the engine can run, it reads `vi`).
fn tesseract_vietnamese(status: &Value) -> (bool, bool) {
    let runs = status["engines"].as_array().unwrap().iter().any(|e| e["id"] == "tesseract" && e["available"] == true);
    let vi = status["languages"].as_array().unwrap().iter().find(|l| l["code"] == "vi");
    (runs, vi.is_some_and(|l| l["engines"].as_array().is_some_and(|e| e.iter().any(|e| e == "tesseract"))))
}

/// the languages of the OCR tools are those the engines that can run read, each naming its
/// engines; a language none reads is refused with the list, and one the named engine doesn't read
/// with the engine that does. Nothing is read or written for a refused call.
#[test]
fn ocr_languages_are_what_the_engines_read() {
    let dir = tmp("ocr-languages");
    let mut a = auto(&dir);
    let status = ok(&mut a, "ocr_status", json!({}));
    let languages = status["languages"].as_array().unwrap();
    assert_eq!((languages[0]["code"].as_str(), languages[0]["engines"][0].as_str()), (Some("en"), Some("ocrs")), "{status}");
    let (runs, reads_vi) = tesseract_vietnamese(&status);
    // Only a Tesseract that runs adds languages.
    assert!(runs || languages.len() == 1, "{status}");
    let doc = ok(&mut a, "doc_create", json!({ "from": "text", "text": "A page" }))["doc"].as_u64().unwrap();

    match a.call("ocr_recognize", &json!({ "doc": doc, "language": "xx" })) {
        Err(ToolError::InvalidArgs(why)) => assert!(why.contains("supported: en"), "{why}"),
        other => panic!("an unknown language is refused: {other:?}"),
    }
    for tool in ["ocr_recognize", "ocr_words"] {
        match a.call(tool, &json!({ "doc": doc, "language": "vi", "engine": "ocrs" })) {
            Err(ToolError::InvalidArgs(why)) if reads_vi => assert!(why.contains("ocrs") && why.contains("tesseract"), "{tool}: {why}"),
            Err(ToolError::InvalidArgs(why)) => assert!(why.contains("unsupported language") && why.contains("tesseract"), "{tool}: {why}"),
            other => panic!("{tool}: the built-in engine does not read Vietnamese: {other:?}"),
        }
    }
    std::fs::create_dir_all(dir.join("in")).unwrap();
    ok(&mut a, "doc_save", json!({ "doc": doc, "path": "in/page.pdf" }));
    let batch = a.call("doc_batch", &json!({ "paths": ["in"], "steps": ["ocr"], "out_dir": "out", "language": "vi", "dry_run": true }));
    assert_eq!(batch.is_ok(), reads_vi, "doc_batch takes Vietnamese exactly when an engine reads it: {batch:?}");
    assert!(a.call("ocr_recognize_files", &json!({ "paths": ["in/page.pdf"], "folder": "out2", "language": "xx" })).is_err());
    assert!(!dir.join("out2").exists(), "a refused language writes nothing");
}

/// the schema no longer fixes `language` to the built-in engine's.
#[test]
fn the_ocr_language_schema_is_not_a_fixed_list() {
    for name in ["ocr_recognize", "ocr_words", "ocr_recognize_files", "doc_batch"] {
        let tool = pdfcraft_automation::tools().into_iter().find(|t| t.name == name).expect(name);
        let language = &tool.input_schema["properties"]["language"];
        assert_eq!(language["type"], "string", "{name}");
        assert!(language.get("enum").is_none(), "{name}: {language}");
    }
}

/// The share of `words` (longer than one character) that `text` holds.
fn share_found(words: &str, text: &str) -> f64 {
    let wanted: Vec<&str> = words.split_whitespace().filter(|w| w.chars().count() > 1).collect();
    let got: std::collections::HashSet<&str> = text.split_whitespace().collect();
    wanted.iter().filter(|w| got.contains(*w)).count() as f64 / wanted.len().max(1) as f64
}

/// With a Tesseract that has Vietnamese data installed (skipped otherwise, as the other
/// recognition tests are without an engine): a scanned Vietnamese page is read through the tool
/// with `language: "vi"`, which runs on Tesseract without naming it, and nearly all its words
/// come back with their marks.
#[test]
fn a_vietnamese_scan_is_read_with_tesseract() {
    let dir = tmp("ocr-vi");
    let mut a = auto(&dir);
    let status = ok(&mut a, "ocr_status", json!({}));
    if tesseract_vietnamese(&status) != (true, true) {
        eprintln!("skipped: no tesseract with Vietnamese data");
        return;
    }
    let source = "Kính gửi Ban Giám đốc Công ty Cổ phần Bình Minh\nCăn cứ hợp đồng mua bán đã ký giữa hai bên\nChúng tôi trân trọng đề nghị Quý công ty thanh toán\nsố tiền còn lại theo bảng kê dưới đây trước ngày\nGạo nước mắm đường trắng được giao đủ số lượng\nXin chân thành cảm ơn sự hợp tác của Quý công ty";
    let text = ok(&mut a, "doc_create", json!({ "from": "text", "text": source }))["doc"].as_u64().unwrap();
    if share_found(source, &page_text(&mut a, text)) < 0.99 {
        eprintln!("skipped: this build has no font that draws Vietnamese for the page to scan");
        return;
    }
    ok(&mut a, "doc_export_images", json!({ "doc": text, "folder": "scan", "dpi": 200, "pages": [1] }));
    let png = std::fs::read_dir(dir.join("scan")).unwrap().next().unwrap().unwrap().path();
    let scan = ok(&mut a, "doc_create", json!({ "from": "images", "paths": [png.to_string_lossy()] }))["doc"].as_u64().unwrap();
    assert!(page_text(&mut a, scan).trim().is_empty(), "the scan has no text yet");
    let r = ok(&mut a, "ocr_recognize", json!({ "doc": scan, "language": "vi" }));
    let read = r["pages"][0]["text"].as_str().unwrap_or_default().to_string();
    let share = share_found(source, &read);
    assert!(share > 0.85, "{:.0}% of the words were read: {read}", share * 100.0);
    // The words are on the page now: searchable after a save and reopen.
    ok(&mut a, "doc_save", json!({ "doc": scan, "path": "searchable.pdf" }));
    let saved = ok(&mut a, "doc_open", json!({ "path": "searchable.pdf" }))["doc"].as_u64().unwrap();
    assert!(share_found(source, &page_text(&mut a, saved)) > 0.85);
}
