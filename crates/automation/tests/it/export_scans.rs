//! NexusOffice: exporting to Word, Excel, PowerPoint, HTML, RTF or Markdown says which pages are
//! scanned pictures with no text, whose words the export cannot have until text is recognized.

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

fn tool(a: &mut Automation, name: &str, args: Value) -> Value {
    match a.call(name, &args).unwrap_or_else(|e| panic!("{name}: {e:?}")).remove(0) {
        Content::Json(value) => value,
        other => panic!("{name}: expected JSON, got {other:?}"),
    }
}

#[test]
fn office_export_names_the_scanned_pages_it_has_no_text_for() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-export-scans-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = Automation::new().with_root(&dir).unwrap().with_clock(|| 1_700_000_000);
    // Two typed pages, and the picture of one of them as a page of its own: a scan.
    let typed = tool(&mut a, "doc_create", json!({ "from": "text", "text": "Trang một\u{c}Trang hai" }))["doc"].as_u64().unwrap();
    tool(&mut a, "doc_save", json!({ "doc": typed, "path": "typed.pdf" }));
    tool(&mut a, "doc_export_images", json!({ "doc": typed, "folder": "pictures", "dpi": 36, "pages": [1] }));
    let picture = std::fs::read_dir(dir.join("pictures")).unwrap().next().unwrap().unwrap().file_name().to_string_lossy().into_owned();
    let mixed = tool(&mut a, "doc_combine", json!({ "paths": ["typed.pdf", format!("pictures/{picture}")], "open": true }))["document"]["doc"]
        .as_u64()
        .unwrap();

    for ext in ["docx", "xlsx", "pptx", "html", "rtf", "md"] {
        let out = tool(&mut a, "doc_export_office", json!({ "doc": mixed, "path": format!("mixed.{ext}") }));
        assert_eq!(out["scanned_pages"], json!([3]), "{ext}: {out}");
        let warnings = out["warnings"].to_string();
        assert!(warnings.contains("scanned_pages") && warnings.contains("not been recognized"), "{ext}: {out}");
        // Nothing is recognized on the way: the export still has no words for that page.
        assert_eq!(out["truncated"], false, "{ext}: {out}");
    }
    let plain = tool(&mut a, "doc_export_office", json!({ "doc": typed, "path": "typed.md" }));
    assert_eq!(plain["scanned_pages"], json!([]), "{plain}");
    assert!(plain.get("warnings").is_none(), "{plain}");
    let text = std::fs::read_to_string(dir.join("mixed.md")).unwrap();
    assert!(text.contains("Trang một") && text.contains("Trang hai"), "{text}");
}

/// `ocr: "auto"` reads the scanned pages for the export only. Needs a Tesseract with Vietnamese;
/// without one the export is the usual one with the reason in a warning.
#[test]
fn office_export_reads_scanned_pages_when_asked_and_leaves_the_document_alone() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-export-read-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = Automation::new().with_root(&dir).unwrap().with_clock(|| 1_700_000_000);
    let typed = tool(&mut a, "doc_create", json!({ "from": "text", "text": "Hợp đồng nguyên tắc\u{c}Trang hai" }))["doc"].as_u64().unwrap();
    tool(&mut a, "doc_save", json!({ "doc": typed, "path": "typed.pdf" }));
    tool(&mut a, "doc_export_images", json!({ "doc": typed, "folder": "pictures", "dpi": 200, "pages": [1] }));
    let picture = std::fs::read_dir(dir.join("pictures")).unwrap().next().unwrap().unwrap().file_name().to_string_lossy().into_owned();
    let doc = tool(&mut a, "doc_combine", json!({ "paths": [format!("pictures/{picture}"), "typed.pdf"], "open": true }))["document"]["doc"]
        .as_u64()
        .unwrap();
    let before = tool(&mut a, "doc_info", json!({ "doc": doc }));

    assert!(a.call("doc_export_office", &json!({ "doc": doc, "path": "x.md", "ocr": "always" })).is_err());
    let can = pdfcraft_engine::ocr::engine_for_language("vi+en", None, &pdfcraft_engine::ocr::tool_languages()).is_ok();
    let language = if can { "vi+en" } else { "en" };
    let out = tool(&mut a, "doc_export_office", json!({ "doc": doc, "path": "read.md", "ocr": "auto", "language": language }));
    let text = std::fs::read_to_string(dir.join("read.md")).unwrap();
    assert!(text.contains("Trang hai"), "{text}");
    if can {
        assert_eq!((&out["recognized_pages"], &out["scanned_pages"], &out["unread_pages"]), (&json!([1]), &json!([]), &json!([])), "{out}");
        assert!(text.contains("Hợp đồng"), "{text}");
        assert!(out["warnings"].to_string().contains("the numbers"), "{out}");
    } else if out["recognized_pages"] == json!([]) {
        assert_eq!(out["scanned_pages"], json!([1]), "{out}");
        assert!(out["warnings"].to_string().contains("engine") || !out["unread_pages"].as_array().unwrap().is_empty(), "{out}");
    }
    assert_eq!(tool(&mut a, "doc_info", json!({ "doc": doc })), before, "nothing about the document changed");
}
