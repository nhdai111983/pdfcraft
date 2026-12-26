//! NexusOffice: the text of a watermark is text: found and read back with its Vietnamese marks
//! however it is turned, gone with Remove watermark, and in Word a watermark, not a paragraph.

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

const MARK: &str = "BẢN NHÁP – Lưu hành nội bộ";

fn ok(a: &mut Automation, tool: &str, args: Value) -> Value {
    let out = a.call(tool, &args).unwrap_or_else(|e| panic!("{tool}: {e}"));
    let Some(Content::Json(v)) = out.into_iter().next() else { panic!("{tool}: no result") };
    v
}

struct Dir(std::path::PathBuf);

impl Dir {
    fn new(test: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("nexus-watermark-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A file of two pages of text, as Create from text makes it.
fn document(a: &mut Automation, dir: &Dir) -> Value {
    let text = "Điều 1. Phạm vi áp dụng của quy chế này.\nĐiều 2. Trách nhiệm của các phòng ban.\u{c}Trang hai có chữ riêng.";
    let bytes = pdfcraft_engine::Session::new().create_from_text("t", text).unwrap();
    std::fs::write(dir.0.join("a.pdf"), bytes.as_ref()).unwrap();
    ok(a, "doc_open", json!({ "path": dir.path("a.pdf") }))["doc"].clone()
}

#[test]
fn a_watermark_is_found_and_read_back_however_it_is_turned() {
    for (i, turn) in [-45, 0, 30, 45, 90].into_iter().enumerate() {
        for behind in [false, true] {
            let dir = Dir::new(&format!("turned-{i}-{behind}"));
            let mut a = Automation::new();
            let doc = document(&mut a, &dir);
            ok(&mut a, "doc_watermark", json!({ "doc": doc, "text": MARK, "rotation": turn, "behind": behind }));
            ok(&mut a, "doc_save", json!({ "doc": doc, "path": dir.path("b.pdf") }));
            let mut b = Automation::new();
            let doc = ok(&mut b, "doc_open", json!({ "path": dir.path("b.pdf") }))["doc"].clone();
            let why = format!("turned {turn}, behind {behind}");
            for query in [MARK, "nội bộ", "BẢN NHÁP"] {
                let found = ok(&mut b, "text_find", json!({ "doc": doc, "query": query, "case_sensitive": true }));
                assert_eq!(found["count"], 2, "{why}, {query}: {found}");
            }
            let text = ok(&mut b, "text_extract", json!({ "doc": doc }));
            assert!(text.to_string().contains(MARK), "{why}: {text}");
            assert!(text.to_string().contains("Điều 1. Phạm vi áp dụng của quy chế này."), "{why}: {text}");
            ok(&mut b, "doc_remove_marks", json!({ "doc": doc, "kind": "watermark" }));
            assert_eq!(ok(&mut b, "text_find", json!({ "doc": doc, "query": "nội bộ" }))["count"], 0, "{why}");
            assert_eq!(ok(&mut b, "text_find", json!({ "doc": doc, "query": "Điều 2" }))["count"], 1, "{why}");
        }
    }
}

/// The part `name` of an Office file, as the exports write them (deflated, sizes in the headers).
fn part(zip: &[u8], name: &str) -> String {
    let at = |i: usize, n: usize| zip[i..i + n].iter().rev().fold(0usize, |v, b| v << 8 | *b as usize);
    let mut i = 0;
    while zip[i..].starts_with(b"PK\x03\x04") {
        let (size, name_len) = (at(i + 18, 4), at(i + 26, 2));
        let data = i + 30 + name_len;
        if &zip[i + 30..data] == name.as_bytes() {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut flate2::read::DeflateDecoder::new(&zip[data..data + size]), &mut s).unwrap();
            return s;
        }
        i = data + size;
    }
    panic!("{name} missing")
}

/// The document's own text comes out as it does without the watermark.
#[test]
fn a_watermark_is_no_paragraph_of_an_export() {
    use pdfcraft_engine::compare::OfficeFormat;
    use pdfcraft_engine::{Edit, Session, Watermark};
    let mut s = Session::new();
    let bytes = s.create_from_text("t", "Điều 1. Phạm vi áp dụng.\nĐiều 2. Trách nhiệm.\u{c}Trang hai.").unwrap();
    let id = s.open("a.pdf", None, bytes, None).unwrap();
    let export = |s: &Session, format| s.get(id).unwrap().export_office(format);
    let (docx, md, xlsx) = (export(&s, OfficeFormat::Docx), export(&s, OfficeFormat::Markdown), export(&s, OfficeFormat::Xlsx));
    let settings = Watermark { text: MARK.into(), ..Default::default() };
    s.apply(id, Edit::AddWatermark { pages: vec![0], settings, replace: false, file: None }).unwrap();
    let marked = export(&s, OfficeFormat::Docx);
    // Only the sections differ: each names its header.
    let body = |docx: &[u8]| {
        let xml = part(docx, "word/document.xml");
        xml.split("<w:headerReference").enumerate().map(|(i, p)| if i == 0 { p } else { p.split_once("/>").unwrap().1 }).collect::<String>()
    };
    assert_eq!(body(&marked), body(&docx));
    let header = part(&marked, "word/header0.xml");
    assert!(header.contains(MARK) && !header.contains("<w:t"), "{header}");
    assert!(!part(&marked, "word/header1.xml").contains("textpath"), "page 2 has none");
    assert_eq!(export(&s, OfficeFormat::Markdown), md);
    assert_eq!(part(&export(&s, OfficeFormat::Xlsx), "xl/worksheets/sheet1.xml"), part(&xlsx, "xl/worksheets/sheet1.xml"));
    // A slide keeps it where it is drawn.
    assert!(part(&export(&s, OfficeFormat::Pptx), "ppt/slides/slide1.xml").contains("nội bộ"));
}
