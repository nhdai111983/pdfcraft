//! NexusOffice: `text_replace` draws characters the paragraph's font lacks in a stand-in font, as
//! `text_edit` does, and says so.

use std::path::PathBuf;

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

/// A fresh directory for one test.
fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pdfcraft-nexus-replace-{}-{name}", std::process::id()));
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

/// One page with two paragraphs in `F3`, a subset of a face no computer has with glyphs for `a`
/// and `b` only, and one in Helvetica.
fn subset_font_pdf() -> Vec<u8> {
    let content = "BT /F3 12 Tf 72 700 Td (ab ba) Tj ET BT /F1 12 Tf 72 500 Td (ab in Helvetica) Tj ET BT /F3 12 Tf 72 300 Td (ab) Tj ET";
    let objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F3 6 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+NoSuchFace /FirstChar 97 /LastChar 99 /Widths [500 520 0] /Encoding /WinAnsiEncoding >>"
            .into(),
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

/// `text_replace` puts the new text in where the paragraph's font lacks a character, drawing
/// it in a stand-in font and saying so; `stand_in_fonts: false` leaves those matches alone, as
/// before. Replace all is one undo step.
#[test]
fn text_replace_draws_missing_characters_in_a_stand_in_font() {
    let dir = tmp("replace");
    std::fs::write(dir.join("subset.pdf"), subset_font_pdf()).unwrap();
    let mut a = auto(&dir);
    let doc = ok(&mut a, "doc_open", json!({ "path": "subset.pdf" }))["doc"].as_u64().unwrap();
    let before = page_text(&mut a, doc);

    let strict = ok(&mut a, "text_replace", json!({ "doc": doc, "find": "ab", "replace": "cb", "stand_in_fonts": false }));
    assert_eq!(
        (strict["replaced"].as_u64(), strict["skipped_by"]["missing_glyphs"].as_u64(), strict["substituted"].as_u64()),
        (Some(1), Some(2), Some(0)),
        "{strict}"
    );
    ok(&mut a, "edit_undo", json!({ "doc": doc }));
    assert_eq!(page_text(&mut a, doc), before);

    let r = ok(&mut a, "text_replace", json!({ "doc": doc, "find": "ab", "replace": "cb" }));
    assert_eq!((r["replaced"].as_u64(), r["skipped"].as_u64(), r["substituted"].as_u64()), (Some(3), Some(0), Some(2)), "{r}");
    assert!(r["stand_in_fonts"].as_array().is_some_and(|fonts| !fonts.is_empty()), "the stand-in fonts are named: {r}");
    let after = page_text(&mut a, doc);
    assert!(after.contains("cb ba") && after.contains("cb in Helvetica") && !after.contains("ab"), "{after}");
    // The new text survives a save and reopen.
    ok(&mut a, "doc_save", json!({ "doc": doc, "path": "replaced.pdf" }));
    let saved = ok(&mut a, "doc_open", json!({ "path": "replaced.pdf" }))["doc"].as_u64().unwrap();
    assert!(page_text(&mut a, saved).contains("cb ba"));
    // One undo step for all three.
    ok(&mut a, "edit_undo", json!({ "doc": doc }));
    assert_eq!(page_text(&mut a, doc), before);

    // No font draws this: nothing is replaced and the matches are counted as left alone.
    let none = ok(&mut a, "text_replace", json!({ "doc": doc, "find": "ab", "replace": "\u{1F4A9}" }));
    assert_eq!((none["replaced"].as_u64(), none["skipped"].as_u64(), none["changed"].as_bool()), (Some(0), Some(3), Some(false)), "{none}");
    assert_eq!(page_text(&mut a, doc), before);
}
