//! NexusOffice: `text_find` with a folder: what it lists, what it says it left out, and the
//! folders a confined session may read.

use std::path::PathBuf;

use pdfcraft_automation::file_access::AutomationRoots;
use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

/// A one-page PDF reading `text`.
fn pdf(text: &str) -> Vec<u8> {
    let body = format!("BT /F1 12 Tf 20 100 Td ({text}) Tj ET");
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 /MediaBox [0 0 300 200] >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Resources << /Font << /F1 3 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut rows = String::new();
    for (i, o) in objs.iter().enumerate() {
        rows.push_str(&format!("{:010} 00000 n \n", out.len()));
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let (xref, size) = (out.len(), objs.len() + 1);
    out.push_str(&format!("xref\n0 {size}\n0000000000 65535 f \n{rows}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"));
    out.into_bytes()
}

struct Dir(PathBuf);

impl Dir {
    /// `in` with a file, one in a subfolder and a broken one, and `outside` with another.
    fn new(test: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("nexus-folder-find-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in/sub")).unwrap();
        std::fs::create_dir_all(dir.join("outside")).unwrap();
        let dir = dir.canonicalize().unwrap();
        std::fs::write(dir.join("in/a.pdf"), pdf("Pay the Invoice now, invoice")).unwrap();
        std::fs::write(dir.join("in/sub/b.pdf"), pdf("one invoice")).unwrap();
        std::fs::write(dir.join("in/junk.pdf"), "junk").unwrap();
        std::fs::write(dir.join("outside/secret.pdf"), pdf("secret invoice")).unwrap();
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

fn find(a: &mut Automation, args: Value) -> Result<Value, String> {
    let out = a.call("text_find", &args).map_err(|e| e.to_string())?;
    let Some(Content::Json(v)) = out.into_iter().next() else { panic!("no result") };
    Ok(v)
}

#[test]
fn a_folder_is_searched_and_what_was_left_out_is_said() {
    let dir = Dir::new("listed");
    let mut a = Automation::new();
    let r = find(&mut a, json!({ "folder": dir.path("in"), "query": "invoice" })).unwrap();
    let files: Vec<_> = r["files"].as_array().unwrap().iter().map(|f| (f["path"].as_str().unwrap().to_string(), f["count"].as_u64())).collect();
    assert_eq!(files, [(dir.path("in/a.pdf"), Some(2)), (dir.path("in/sub/b.pdf"), Some(1))], "{r}");
    assert_eq!(r["files"][0]["matches"][0], json!({ "page": 1, "before": "Pay the ", "text": "Invoice", "after": " now, invoice" }));
    assert_eq!((&r["skipped"][0]["reason"], &r["complete"]), (&json!("damaged"), &json!(false)));

    let r = find(&mut a, json!({ "folder": dir.path("in"), "query": "Invoice", "case_sensitive": true, "subfolders": false })).unwrap();
    assert_eq!((&r["count"], r["files"].as_array().unwrap().len()), (&json!(1), 1), "{r}");
    let r = find(&mut a, json!({ "folder": dir.path("in"), "query": "invoice", "limit": 1 })).unwrap();
    assert_eq!((&r["limits_met"], &r["complete"]), (&json!(["matches"]), &json!(false)), "{r}");
    for bad in
        [json!({ "query": "x" }), json!({ "query": "x", "folder": dir.path("in"), "doc": 1 }), json!({ "query": " ", "folder": dir.path("in") })]
    {
        assert!(find(&mut a, bad.clone()).is_err(), "{bad}");
    }
    assert!(find(&mut a, json!({ "query": "x", "folder": dir.path("in/a.pdf") })).is_err());
}

/// The options work in an open document too.
#[test]
fn an_open_document_is_searched_with_the_same_options() {
    let dir = Dir::new("doc");
    let mut a = Automation::new();
    let Some(Content::Json(doc)) = a.call("doc_open", &json!({ "path": dir.path("in/a.pdf") })).unwrap().into_iter().next() else { panic!() };
    let mut count = |more: Value| {
        let mut args = json!({ "doc": doc["doc"], "query": "invoice" });
        args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        find(&mut a, args).unwrap()["count"].clone()
    };
    assert_eq!(count(json!({})), json!(2));
    assert_eq!(count(json!({ "case_sensitive": true })), json!(1));
    assert_eq!(count(json!({ "query": "\u{ed}nvoice", "ignore_marks": true })), json!(2));
    assert_eq!(count(json!({ "query": "voice", "whole_words": true })), json!(0));
}

#[test]
fn a_confined_session_searches_only_its_folders() {
    let dir = Dir::new("roots");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.0.join("outside/secret.pdf"), dir.0.join("in/link.pdf")).unwrap();
    let inside = dir.0.join("in");
    let roots = AutomationRoots::new(Some(inside.as_path()), None).unwrap();
    for mut a in [Automation::new().with_root(&inside).unwrap(), Automation::new().with_automation_roots(roots)] {
        for outside in [dir.path("outside"), dir.path("in/../outside"), dir.path("")] {
            assert!(find(&mut a, json!({ "folder": outside, "query": "invoice" })).is_err(), "{outside}");
        }
        let r = find(&mut a, json!({ "folder": dir.path("in"), "query": "invoice" })).unwrap();
        assert_eq!(r["files"].as_array().unwrap().len(), 2, "{r}");
        assert!(!r["files"].to_string().contains("secret"), "{r}");
        #[cfg(unix)]
        assert!(r["skipped"].as_array().unwrap().iter().any(|s| s["reason"] == "not_allowed"), "{r}");
    }
}
