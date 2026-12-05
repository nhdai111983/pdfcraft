//! NexusOffice (QC-PDF-03): Vietnamese typed over existing text in a PDF whose own font cannot
//! show it (a WinAnsi Helvetica line) is drawn, survives save and reopen, and reads back.

use std::path::{Path, PathBuf};

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

const OLD: &str = "Hop dong mua ban so 12/2026";
const VI: &str = "Hợp đồng mua bán số 12/2026 — Công ty Ánh Dương";

/// One 450×600 pt page with two Helvetica lines, the first at the top.
fn fixture() -> Vec<u8> {
    let content = format!("BT /F1 16 Tf 40 540 Td ({OLD}) Tj ET\nBT /F1 12 Tf 40 500 Td (Second line stays) Tj ET");
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 450 600] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("nexus-pdf-vi-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hd.pdf"), fixture()).unwrap();
        Self(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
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

fn shot(a: &mut Automation, doc: u64, name: &str) {
    if let Ok(dir) = std::env::var("PDFCRAFT_SHOTS")
        && let Ok(mut out) = a.call("page_render", &json!({ "doc": doc, "page": 1, "dpi": 144 }))
        && let Some(Content::Png { data, .. }) = out.pop()
    {
        std::fs::write(format!("{dir}/{name}.png"), data).unwrap();
    }
}

#[test]
fn vietnamese_typed_over_a_helvetica_line_is_kept() {
    let dir = Dir::new();
    let mut a = Automation::new().with_root(dir.path()).unwrap();
    let doc = ok(&mut a, "doc_open", json!({ "path": "hd.pdf" }))["doc"].as_u64().unwrap();
    shot(&mut a, doc, "truoc");
    let lines = ok(&mut a, "text_lines", json!({ "doc": doc, "page": 1 }));
    let n =
        lines["lines"].as_array().unwrap().iter().find(|l| l["text"].as_str().unwrap_or("").contains("Hop dong")).unwrap()["line"].as_u64().unwrap();
    let edited = ok(&mut a, "text_edit", json!({ "doc": doc, "page": 1, "line": n, "text": VI }));
    // Helvetica (WinAnsi) has no ợ, ồ, ố, Ư…: the line falls back to the bundled Inter face.
    assert!(edited["line"]["font"].as_str().is_some_and(|f| f.contains("Inter")), "{edited}");
    ok(&mut a, "doc_save", json!({ "doc": doc, "path": "hd-vi.pdf" }));

    let mut b = Automation::new().with_root(dir.path()).unwrap();
    let re = ok(&mut b, "doc_open", json!({ "path": "hd-vi.pdf" }))["doc"].as_u64().unwrap();
    let text = ok(&mut b, "text_extract", json!({ "doc": re }))["pages"][0]["text"].as_str().unwrap().to_string();
    shot(&mut b, re, "sau");
    assert!(text.contains(VI), "{text:?}");
    assert!(text.contains("Second line stays"), "{text:?}");
    assert!(!text.contains(OLD), "{text:?}");
}
