//! NexusOffice: Find & redact knows Vietnamese dates written in words, phone numbers without
//! separators, identity numbers and tax codes.

use std::path::PathBuf;

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

/// A fresh directory for one test.
fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pdfcraft-nexus-patterns-{}-{name}", std::process::id()));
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

/// the Vietnamese patterns through `redact_mark`, and what they must leave alone.
#[test]
fn vietnamese_patterns_mark_dates_phones_identity_numbers_and_tax_codes() {
    let dir = tmp("patterns");
    let text = "Ngay ky: ngay 22 thang 12 nam 2026\nDien thoai 0912345678 hoac 02838221234\nCCCD 079082001234, CMND 123456789\nMST 0300588569-001\nSo tien 15.750.000 dong theo hop dong 12/2026/HDMB thang 12/2026";
    std::fs::write(dir.join("memo.txt"), text).unwrap();
    let mut a = auto(&dir);
    let doc = ok(&mut a, "doc_create", json!({ "from": "text", "path": "memo.txt" }))["doc"].as_u64().unwrap();
    for (pattern, marks) in [("date", 1), ("phone", 2), ("vn-id", 2), ("vn-tax", 1)] {
        let r = ok(&mut a, "redact_mark", json!({ "doc": doc, "pattern": pattern }));
        assert_eq!(r["marked"].as_u64(), Some(marks), "{pattern}: {r}");
    }
    // The amount, the month and the contract number are nothing to the other patterns either.
    for pattern in ["email", "iban", "ssn", "credit-card"] {
        assert!(a.call("redact_mark", &json!({ "doc": doc, "pattern": pattern })).is_err(), "{pattern} matches nothing here");
    }
    ok(&mut a, "redact_apply", json!({ "doc": doc }));
    let after = page_text(&mut a, doc);
    for gone in ["22 thang 12", "0912345678", "02838221234", "079082001234", "123456789", "0300588569"] {
        assert!(!after.contains(gone), "{gone} is removed: {after}");
    }
    for kept in ["15.750.000", "12/2026/HDMB", "thang 12/2026", "Ngay ky", "CCCD", "MST"] {
        assert!(after.contains(kept), "{kept} stays: {after}");
    }
}
