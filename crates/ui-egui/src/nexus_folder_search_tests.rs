//! The folder-search window: results by file, a click opens the file at the match, also when a
//! host gives every document an app of its own.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;
use std::rc::Rc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;

type H = Harness<'static, PdfCraftApp>;

struct Dir(PathBuf);

impl Dir {
    /// `a.pdf` (three pages, "hóa đơn" twice on the last), `sub/b.pdf` and a broken file.
    fn new(test: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("nexus-folder-window-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let write = |name: &str, text: &str| {
            let bytes = pdfcraft_engine::Session::new().create_from_text("t", text).unwrap();
            std::fs::write(dir.join(name), bytes.as_ref()).unwrap();
        };
        write("a.pdf", "Trang bìa\u{c}Không có gì\u{c}Một hóa đơn và hai hóa đơn");
        write("sub/b.pdf", "Hóa đơn tháng 5");
        std::fs::write(dir.join("hong.pdf"), "junk").unwrap();
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(lang: &str) -> PdfCraftApp {
    let mut a = PdfCraftApp::new();
    a.system_clipboard = false;
    a.set_option("language", lang).unwrap();
    a
}

fn window(a: PdfCraftApp) -> H {
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 900.0)).with_max_steps(64).build_eframe(move |_| a);
    h.run_steps(3);
    h
}

fn wait(h: &mut H, what: &str, done: impl Fn(&mut H) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done(h) {
        assert!(std::time::Instant::now() < end, "never: {what}");
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    h.run_steps(2);
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    WINDOW.with_borrow_mut(|w| f(w.as_mut().expect("the window is open")))
}

/// Open the window, search `dir` for `text` ignoring accents, and wait for the end.
fn search(h: &mut H, dir: &Dir, text: &str, button: &str) {
    assert!(h.state_mut().execute("edit.find_in_folder"));
    with(|s| {
        s.query = Query { text: text.into(), ignore_marks: true, ..Default::default() };
        s.folder = Some(dir.0.clone());
    });
    h.run_steps(2);
    // The strip has a button of that name too; the window is drawn after it.
    h.query_all_by_label(button).last().unwrap().click();
    h.run_steps(2);
    wait(h, "the search ends", |_| with(|s| s.summary.is_some()));
}

/// The `n`th result on the last page of `a.pdf`: both read the same, as the words around are shown.
fn result(h: &H, n: usize) -> egui_kittest::Node<'_> {
    h.query_all_by_label_contains("Một hóa đơn và hai hóa đơn").nth(n).unwrap()
}

/// A picture for a person to look at, when a folder is named for them.
fn picture(h: &mut H, name: &str) {
    if let Ok(dir) = std::env::var("PDFCRAFT_SHOTS") {
        h.render().unwrap().save(Path::new(&dir).join(name)).unwrap();
    }
}

/// The page and place on it of the match the find bar is on.
fn current(a: &PdfCraftApp) -> Option<(usize, usize)> {
    let v = a.views.get(a.active?)?;
    let f = v.find.as_ref()?;
    let (page, range) = f.matches.get(f.current?)?;
    let nth = f.matches.iter().filter(|(p, r)| p == page && r.start < range.start).count();
    Some((*page, nth))
}

#[test]
fn a_result_opens_its_file_at_the_match() {
    let dir = Dir::new("open");
    let mut h = window(app("en"));
    search(&mut h, &dir, "hoa don", "Search");
    let (files, skipped) = with(|s| (s.found.iter().map(|(f, _)| (shown(&f.path, &dir.0), f.count)).collect::<Vec<_>>(), s.skipped.len()));
    assert_eq!((files.len(), skipped), (2, 1), "{files:?}");
    assert!(h.query_by_label("3 matches in 2 files").is_some());
    assert!(h.query_by_label_contains("hong.pdf: is damaged").is_some());
    result(&h, 1).click();
    wait(&mut h, "the match is shown", |h| h.state().nexus_reveal.is_none() && current(h.state()).is_some());
    assert_eq!(current(h.state()), Some((2, 1)));
    let a = h.state();
    assert_eq!(a.views[a.active.unwrap()].current, 2);
    assert!(WINDOW.with_borrow(Option::is_some), "the list stays for the next result");
    // The other match of the same page, in the file already open.
    let window = h.get_by_label("Include subfolders").rect();
    assert!(window.top() > h.ctx.content_rect().center().y, "the match, shown in the middle, is not covered");
    let open = h.state().views.len();
    result(&h, 0).click();
    wait(&mut h, "the first match is shown", |h| current(h.state()) == Some((2, 0)));
    assert_eq!(h.state().views.len(), open, "no second tab of one file");
}

/// The Suite: the tab hands the file to the host, which opens it in an app of its own on the same
/// thread. That one shows the match, and the list stays in front.
#[test]
fn a_host_that_opens_the_file_in_a_new_tab_shows_the_match_there() {
    let dir = Dir::new("host");
    let opened = Rc::new(RefCell::new(Vec::<String>::new()));
    let mut a = app("vi");
    a.wps = true;
    a.embedded = true;
    let log = opened.clone();
    a.host.open_document = Some(Box::new(move |p| log.borrow_mut().push(p.to_string())));
    a.open_bytes("own.pdf", None, pdfcraft_engine::Session::new().create_from_text("t", "own").unwrap().as_ref().clone()).unwrap();
    let mut h = window(a);
    search(&mut h, &dir, "hoa don", "Tìm");
    picture(&mut h, "ket-qua.png");
    // The rows are as high as the list reckons, so its end can be scrolled to.
    let step = result(&h, 1).rect().top() - result(&h, 0).rect().top();
    assert!((step - ROW - 2.0).abs() < 1.0, "{step}");
    assert!(h.query_by_label("1 tệp không tìm được").is_some());
    assert!(h.query_by_label_contains("bị hỏng hoặc không phải PDF").is_some());
    result(&h, 1).click();
    h.run_steps(3);
    let path = dir.0.join("a.pdf").to_string_lossy().into_owned();
    assert_eq!(*opened.borrow(), std::slice::from_ref(&path));
    assert_eq!(h.state().views.len(), 1);

    let mut b = app("vi");
    b.wps = true;
    b.embedded = true;
    b.open_path(&path);
    let mut tab = window(b);
    wait(&mut tab, "the match is shown", |h| current(h.state()).is_some() && h.state().nexus_reveal.is_none());
    assert_eq!(current(tab.state()), Some((2, 1)));
    assert!(tab.query_by_label("Tìm trong thư mục").is_some(), "the list is over the new tab");
    picture(&mut tab, "mo-dung-cho.png");
    WINDOW.set(None);
    assert!(tab.state_mut().execute("edit.advanced_search"));
    tab.run_steps(4);
    assert!(tab.query_by_label("Không phân biệt dấu").is_some() && tab.query_by_label("Tìm trong thư mục…").is_some());
    picture(&mut tab, "khung-tim-nang-cao.png");
}

#[test]
fn stop_ends_the_search_and_says_so() {
    let dir = Dir::new("stop");
    for i in 0..300 {
        std::fs::copy(dir.0.join("a.pdf"), dir.0.join(format!("{i}.pdf"))).unwrap();
    }
    let mut h = window(app("en"));
    assert!(h.state_mut().execute("edit.find_in_folder"));
    with(|s| {
        s.query.text = "bìa".into();
        s.folder = Some(dir.0.clone());
    });
    h.run_steps(2);
    h.get_by_label("Search").click();
    wait(&mut h, "a first result while it goes on", |_| with(|s| !s.found.is_empty()));
    h.get_by_label("Stop").click();
    h.run_steps(2);
    wait(&mut h, "it stops", |_| with(|s| s.summary.is_some()));
    assert!(with(|s| s.summary.as_ref().unwrap().cancelled && s.done < 303));
    assert!(h.query_by_label_contains("Stopped before the end.").is_some());
}

/// The find bar's own option: accents ignored on the open document, and never when replacing.
#[test]
fn the_find_bar_can_ignore_accents() {
    let dir = Dir::new("bar");
    let mut a = app("en");
    a.open_path(&dir.0.join("a.pdf").to_string_lossy());
    let mut h = window(a);
    wait(&mut h, "the file opens", |h| !h.state().views.is_empty());
    let matches = |h: &H| h.state().views[0].find.as_ref().unwrap().matches.len();
    let mut find = Find { query: "hoa don".into(), ..Default::default() };
    h.state_mut().views[0].find = Some(std::mem::take(&mut find));
    wait(&mut h, "all pages are read", |h| h.state().views[0].texts.len() == 3);
    assert_eq!(matches(&h), 0);
    let f = h.state_mut().views[0].find.as_mut().unwrap();
    f.ignore_marks = true;
    f.case_query.clear();
    h.run_steps(3);
    assert_eq!(matches(&h), 2);
    h.state_mut().views[0].open_replace();
    h.run_steps(3);
    assert_eq!(matches(&h), 0, "Replace changes only what is written as asked");
}
