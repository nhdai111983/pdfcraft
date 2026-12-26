use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

/// A PDF with one line of text a page, any letters: each gets a code of a simple font whose
/// ToUnicode says what it is. A character of `text` is a glyph, a combining mark one of its own.
pub(super) fn pdf(pages: &[&str]) -> Vec<u8> {
    let mut codes: BTreeMap<char, u8> = BTreeMap::new();
    for c in pages.iter().flat_map(|p| p.chars()).filter(|c| *c != ' ') {
        let next = 33 + codes.len() as u8;
        codes.entry(c).or_insert(next);
    }
    codes.insert(' ', 32);
    let utf16 = |c: char| c.encode_utf16(&mut [0; 2]).iter().map(|u| format!("{u:04X}")).collect::<String>();
    let map: String = codes.iter().map(|(c, code)| format!("<{code:02X}> <{}>\n", utf16(*c))).collect();
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /T def /CMapType 2 def\n1 begincodespacerange <00> <FF> endcodespacerange\n{} beginbfchar\n{map}endbfchar endcmap end end",
        codes.len()
    );
    let mut b = pdfcraft_testkit::PdfBuilder::new();
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
    b = b
        .obj("<< /Type /Catalog /Pages 2 0 R >>")
        .obj(format!(
            "<< /Type /Pages /Kids [{}] /Count {} /MediaBox [0 0 600 200] /Resources << /Font << /F1 3 0 R >> >> >>",
            kids.join(" "),
            pages.len()
        ))
        .obj("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 4 0 R >>")
        .stream("", cmap);
    for (i, text) in pages.iter().enumerate() {
        let hex: String = text.chars().map(|c| format!("{:02X}", codes[&c])).collect();
        b = b
            .obj(format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>", 6 + 2 * i))
            .stream("", if text.is_empty() { String::new() } else { format!("BT /F1 10 Tf 20 100 Td <{hex}> Tj ET") });
    }
    b.build()
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("nexus-folder-search-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn put(&self, name: &str, bytes: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn query(text: &str) -> Query {
    Query { text: text.into(), ..Default::default() }
}

/// What a search found (file name → matches) and skipped (file name → reason).
fn searched(dir: &Path, subfolders: bool, query: &Query, limits: &Limits) -> (BTreeMap<String, Found>, BTreeMap<String, Why>, Summary) {
    let name = |p: &Path| p.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
    let (mut found, mut skipped) = (BTreeMap::new(), BTreeMap::new());
    let summary = run(dir, subfolders, query, limits, &|_| true, &AtomicBool::new(false), &mut |e| match e {
        Event::Found(f) => drop(found.insert(name(&f.path), f)),
        Event::Skipped(s) => drop(skipped.insert(name(&s.path), s.why)),
        _ => {}
    });
    (found, skipped, summary)
}

/// `bytes` behind an open password.
fn locked(bytes: Vec<u8>) -> Vec<u8> {
    let mut doc = pdfcraft_cos::Document::open(Arc::new(bytes)).unwrap();
    doc.set_encryption_legacy(&pdfcraft_cos::NewEncryption {
        algorithm: pdfcraft_cos::Algorithm::Aes256,
        user_password: "open",
        owner_password: "owner",
        permissions: -1,
        encrypt_metadata: true,
        seed: [7; 32],
    })
    .unwrap();
    pdfcraft_cos::write_full(&doc, &Default::default()).unwrap()
}

#[test]
fn matches_are_listed_by_file_with_their_page_and_words_around() {
    let dir = Dir::new("listed");
    dir.put("a.pdf", pdf(&["The invoice for May", "no match", "Invoice and invoice again"]));
    dir.put("sub/B.PDF", pdf(&["an invoice"]));
    dir.put("notes.txt", "invoice");
    let (found, skipped, summary) = searched(&dir.0, false, &query("invoice"), &Limits::default());
    assert_eq!(found.keys().collect::<Vec<_>>(), ["a.pdf"], "subfolders only when asked");
    let a = &found["a.pdf"];
    let places: Vec<_> = a.hits.iter().map(|h| (h.page, h.nth)).collect();
    assert_eq!((a.count, places), (3, vec![(0, 0), (2, 0), (2, 1)]));
    assert_eq!((a.hits[0].before.as_str(), a.hits[0].text.as_str(), a.hits[0].after.as_str()), ("The ", "invoice", " for May"));
    assert!(skipped.is_empty() && summary.met.is_empty());

    let (found, _, summary) = searched(&dir.0, true, &query("invoice"), &Limits::default());
    assert_eq!((found.len(), summary.files, summary.count), (2, 2, 4));
    let strict = Query { case_sensitive: true, whole_words: true, ..query("Invoice") };
    let (found, ..) = searched(&dir.0, true, &strict, &Limits::default());
    assert_eq!((found.len(), found["a.pdf"].count), (1, 1));
    let part = Query { whole_words: true, ..query("voice") };
    assert!(searched(&dir.0, true, &part, &Limits::default()).0.is_empty());
}

/// "hóa đơn" written with ready-made letters and with combining marks, asked for in both ways and
/// without marks.
#[test]
fn vietnamese_is_found_however_it_is_written() {
    let dir = Dir::new("vietnamese");
    dir.put("one.pdf", pdf(&["Tổng hóa đơn quý"]));
    dir.put("marks.pdf", pdf(&["To\u{302}\u{309}ng ho\u{301}a đo\u{31b}n quy\u{301}"]));
    dir.put("plain.pdf", pdf(&["Tong hoa don quy"]));
    let names = |q: &Query| searched(&dir.0, false, q, &Limits::default()).0.into_keys().collect::<Vec<_>>();
    for text in ["hóa đơn", "ho\u{301}a đo\u{31b}n", "HÓA ĐƠN"] {
        assert_eq!(names(&query(text)), ["marks.pdf", "one.pdf"], "{text}");
        assert_eq!(names(&Query { ignore_marks: true, ..query(text) }).len(), 3, "{text}");
    }
    assert_eq!(names(&query("hoa don")), ["plain.pdf"], "marks count unless they are ignored");
    assert_eq!(names(&Query { ignore_marks: true, whole_words: true, ..query("tong hoa don") }).len(), 3);
    // The letter's own marks belong to the match.
    let (found, ..) = searched(&dir.0, false, &query("quý"), &Limits::default());
    assert_eq!(found["marks.pdf"].hits[0].text, "quy\u{301}");
}

#[test]
fn files_that_cannot_be_searched_are_said_and_stop_nothing() {
    let dir = Dir::new("skipped");
    dir.put("good.pdf", pdf(&["needle"]));
    dir.put("empty.pdf", "");
    dir.put("junk.pdf", "%PDF-1.7 not really");
    dir.put("scan.pdf", pdf(&["", ""]));
    dir.put("big.pdf", vec![b'x'; 100_000]);
    dir.put("locked.pdf", locked(pdf(&["needle"])));
    let limits = Limits { file_bytes: 50_000, ..Default::default() };
    let (found, skipped, summary) = searched(&dir.0, true, &query("needle"), &limits);
    assert_eq!(found.into_keys().collect::<Vec<_>>(), ["good.pdf"]);
    assert_eq!(summary.files, 6);
    let codes: BTreeMap<_, _> = skipped.iter().map(|(n, w)| (n.as_str(), w.code())).collect();
    let want = [("big.pdf", "too_large"), ("empty.pdf", "damaged"), ("junk.pdf", "damaged"), ("locked.pdf", "password"), ("scan.pdf", "no_text")];
    assert_eq!(codes, BTreeMap::from(want));
}

/// A cap that was met is said; one that was just enough isn't.
#[test]
fn caps_stop_the_search_and_are_reported() {
    let dir = Dir::new("caps");
    for i in 0..6 {
        dir.put(&format!("{i}.pdf"), pdf(&["x x x x"]));
    }
    let size = std::fs::metadata(dir.0.join("0.pdf")).unwrap().len();
    let met = |limits: Limits| searched(&dir.0, true, &query("x"), &limits).2.met;
    let all = Limits { files: 6, entries: 6, total_bytes: size * 6, hits: 24, hits_per_file: 4, ..Default::default() };
    assert_eq!(met(all), []);
    assert_eq!(met(Limits { files: 5, ..all }), [Met::Files]);
    assert_eq!(met(Limits { entries: 5, ..all }), [Met::Entries]);
    assert_eq!(met(Limits { total_bytes: size * 5, ..all }), [Met::Bytes]);
    assert_eq!(met(Limits { hits: 23, ..all }), [Met::Hits]);
    let (found, ..) = searched(&dir.0, true, &query("x"), &Limits { hits: 10, ..all });
    assert_eq!(found.values().map(|f| f.hits.len()).sum::<usize>(), 10);
    let (found, ..) = searched(&dir.0, true, &query("x"), &Limits { hits_per_file: 3, ..all });
    assert!(found.values().all(|f| f.count == 4 && f.hits.len() == 3), "counted, not all listed");
    assert_eq!(met(Limits { time: Some(std::time::Duration::ZERO), ..all }), [Met::Time]);
    let long = Dir::new("caps-pages");
    long.put("long.pdf", pdf(&["x", "x", "x"]));
    let (found, skipped, _) = searched(&long.0, true, &query("x"), &Limits { pages: 2, ..all });
    assert_eq!((found["long.pdf"].count, &skipped["long.pdf"]), (2, &Why::SomePages(1)));
}

#[test]
fn a_cancelled_search_stops_and_a_refused_file_is_not_read() {
    let dir = Dir::new("cancel");
    for i in 0..40 {
        dir.put(&format!("{i:02}.pdf"), pdf(&["x"]));
    }
    let cancel = AtomicBool::new(false);
    let summary = run(&dir.0, true, &query("x"), &Limits::default(), &|_| true, &cancel, &mut |e| {
        if matches!(e, Event::Found(_)) {
            cancel.store(true, Ordering::Relaxed);
        }
    });
    assert!(summary.cancelled && summary.files < 40, "{summary:?}");
    let mut found = 0;
    let only = |p: &Path| p.ends_with("07.pdf");
    let summary = run(&dir.0, true, &query("x"), &Limits::default(), &only, &AtomicBool::new(false), &mut |e| {
        found += usize::from(matches!(e, Event::Found(_)))
    });
    assert_eq!((found, summary.files), (1, 1));
}

/// Links that lead back up would never end; a linked file is searched like any other.
#[cfg(unix)]
#[test]
fn links_to_folders_are_not_followed() {
    let dir = Dir::new("links");
    dir.put("sub/a.pdf", pdf(&["x"]));
    std::os::unix::fs::symlink(&dir.0, dir.0.join("sub/loop")).unwrap();
    std::os::unix::fs::symlink(dir.0.join("sub/a.pdf"), dir.0.join("linked.pdf")).unwrap();
    std::os::unix::fs::symlink(dir.0.join("nowhere"), dir.0.join("broken.pdf")).unwrap();
    let (found, skipped, summary) = searched(&dir.0, true, &query("x"), &Limits::default());
    assert_eq!(found.into_keys().collect::<Vec<_>>(), ["linked.pdf", "sub/a.pdf"]);
    assert!(skipped.is_empty() && summary.met.is_empty());
}
