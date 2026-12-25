//! NexusOffice: what is redacted or removed as hidden information is gone from the saved file, not
//! only from the page: Vietnamese drawn in its own face, a page's thumbnail, and Undo's way back.

use std::path::{Path, PathBuf};

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pdfcraft-nexus-leftovers-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn auto(dir: &Path) -> Automation {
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

/// A one-page file of `objs` (from object 3, the page) after the catalog and the page tree.
fn file(path: &Path, objs: &[&str]) {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    let head = ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 450 600] >>"];
    for (i, o) in head.iter().chain(objs).enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes());
    std::fs::write(path, out).unwrap();
}

/// Every object of the saved file, its streams decoded, as text.
fn unpacked(path: &Path) -> String {
    let doc = pdfcraft_cos::Document::open(std::sync::Arc::new(std::fs::read(path).unwrap())).unwrap();
    let mut out = String::new();
    for num in doc.object_numbers() {
        let o = doc.get(pdfcraft_cos::ObjRef::new(num, doc.generation(num)));
        out.push_str(&format!("{o:?}\n"));
        if let pdfcraft_cos::Object::Stream(s) = &*o {
            out.push_str(&String::from_utf8_lossy(&s.decoded().unwrap_or_else(|_| s.raw.to_vec())));
        }
    }
    out
}

/// A name in a form field, a text box and Fill & Sign text, drawn in the face that has its
/// letters, is found and redacted like any other, flattened into the page or not.
#[test]
fn vietnamese_drawn_in_its_own_face_is_redacted() {
    const NAME: &str = "Nguyễn Văn Ước";
    for flat in [false, true] {
        let dir = tmp(if flat { "vi-flat" } else { "vi" });
        file(&dir.join("blank.pdf"), &["<< /Type /Page /Parent 2 0 R >>"]);
        let mut a = auto(&dir);
        let doc = ok(&mut a, "doc_open", json!({ "path": "blank.pdf" }))["doc"].as_u64().unwrap();
        ok(&mut a, "form_add_field", json!({ "doc": doc, "page": 1, "type": "text", "name": "ten", "rect": [30, 30, 420, 60] }));
        ok(&mut a, "form_fill", json!({ "doc": doc, "values": { "ten": NAME } }));
        ok(
            &mut a,
            "comment_add",
            json!({ "doc": doc, "page": 1, "type": "textbox", "rect": [30, 100, 420, 140], "contents": format!("Họ tên: {NAME}") }),
        );
        ok(&mut a, "fill_sign_add", json!({ "doc": doc, "page": 1, "type": "text", "at": [30, 200], "text": format!("{NAME} đã ký") }));
        if flat {
            ok(&mut a, "doc_flatten", json!({ "doc": doc }));
            let marked = ok(&mut a, "redact_mark", json!({ "doc": doc, "find": NAME }));
            assert_eq!(marked["marked"].as_u64(), Some(3), "{marked}");
        } else {
            ok(&mut a, "redact_mark", json!({ "doc": doc, "page": 1, "rect": [20, 20, 430, 230] }));
        }
        ok(&mut a, "redact_apply", json!({ "doc": doc }));
        ok(&mut a, "doc_save", json!({ "doc": doc, "path": "ra.pdf" }));
        let mut again = auto(&dir);
        let doc = ok(&mut again, "doc_open", json!({ "path": "ra.pdf" }))["doc"].as_u64().unwrap();
        let text = ok(&mut again, "text_extract", json!({ "doc": doc })).to_string();
        assert!(!text.contains("Nguy") && !text.contains("Ước"), "flattened {flat}: {text}");
        assert_eq!(text.contains("Họ tên:") && text.contains("đã ký"), flat, "what was not marked stays: {text}");
        let file = unpacked(&dir.join("ra.pdf"));
        // As written (UTF-16 in strings) or as PDFDoc text.
        let utf16: Vec<String> = NAME.encode_utf16().map(|u| format!("{:02x}{:02x}", u >> 8, u & 0xff)).collect();
        assert!(!file.to_lowercase().contains(&utf16.concat()) && !file.contains(NAME), "flattened {flat}: the name is still in the file");
    }
}

/// Removing hidden information takes the page's thumbnail out of the saved file; Undo gives it back.
#[test]
fn a_page_thumbnail_goes_with_private_data_and_undo_restores_it() {
    let dir = tmp("thumb");
    file(
        &dir.join("thumb.pdf"),
        &[
            "<< /Type /Page /Parent 2 0 R /Thumb 4 0 R >>",
            "<< /Width 4 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 4 >>\nstream\nBIMA\nendstream",
        ],
    );
    let mut a = auto(&dir);
    let doc = ok(&mut a, "doc_open", json!({ "path": "thumb.pdf" }))["doc"].as_u64().unwrap();
    let private = |a: &mut Automation| {
        let info = ok(a, "doc_hidden_info", json!({ "doc": doc })).to_string();
        info
    };
    let before = private(&mut a);
    ok(&mut a, "doc_remove_hidden", json!({ "doc": doc, "categories": ["private-data"] }));
    assert_ne!(private(&mut a), before);
    ok(&mut a, "edit_undo", json!({ "doc": doc }));
    assert_eq!(private(&mut a), before, "Undo brings the thumbnail back");
    ok(&mut a, "edit_redo", json!({ "doc": doc }));
    ok(&mut a, "doc_save", json!({ "doc": doc, "path": "ra.pdf" }));
    let file = unpacked(&dir.join("ra.pdf"));
    assert!(!file.contains("BIMA") && !file.contains("Thumb"), "the thumbnail is not in the file");
}
