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
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 1100.0)).with_max_steps(64).build_eframe(move |_| a);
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
        s.query = Query { text: text.into(), ..Default::default() };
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
    set_choice(true);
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
    let bottom = |label: &str| tab.get_by_label(label).rect().bottom();
    assert!(bottom("Phân biệt chữ hoa/thường") <= bottom("Không phân biệt dấu") && bottom("Không phân biệt dấu") < bottom("Tìm trong thư mục…"));
    tab.state_mut().set_theme_preference(crate::ThemePreference::Dark);
    tab.run_steps(4);
    picture(&mut tab, "khung-tim-nang-cao-toi.png");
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

/// `a.pdf` open in `lang`, and how many matches the find bar has for a phrase.
fn opened(lang: &str, dir: &Dir) -> H {
    let mut a = app(lang);
    a.open_path(&dir.0.join("a.pdf").to_string_lossy());
    let mut h = window(a);
    wait(&mut h, "the file opens", |h| !h.state().views.is_empty());
    h.state_mut().views[0].open_find();
    // The pages are read once there is something to look for.
    h.state_mut().views[0].find.as_mut().unwrap().query = "x".into();
    wait(&mut h, "all pages are read", |h| h.state().views[0].texts.len() == 3);
    h
}

fn finds(h: &mut H, text: &str) -> usize {
    h.state_mut().views[0].find.as_mut().unwrap().query = text.into();
    h.run_steps(3);
    h.state().views[0].find.as_ref().unwrap().matches.len()
}

/// Typed without accents, a phrase finds itself with them in a Vietnamese interface; typed with
/// them, only itself. In English nothing changes until the box is ticked.
#[test]
fn a_phrase_without_accents_finds_the_accented_one_in_vietnamese() {
    let dir = Dir::new("bar");
    let mut h = opened("vi", &dir);
    assert_eq!((finds(&mut h, "hoa don"), finds(&mut h, "hóa đơn"), finds(&mut h, "hòa đơn")), (2, 2, 0));
    let mut h = opened("en", &dir);
    assert_eq!((finds(&mut h, "hoa don"), finds(&mut h, "hóa đơn")), (0, 2));
}

/// The box ticked or cleared counts for every search from then on, and is kept.
#[test]
fn the_box_decides_once_it_was_used() {
    let dir = Dir::new("choice");
    let mut h = opened("vi", &dir);
    h.state_mut().wps = true;
    assert!(h.state_mut().execute("edit.advanced_search"));
    assert_eq!(finds(&mut h, "hoa don"), 2);
    h.get_by_label("Không phân biệt dấu").click();
    h.run_steps(4);
    assert_eq!(finds(&mut h, "hoa don"), 0, "cleared, so it is as written");
    let kept = h.state().persist();
    CHOICE.set(None);
    let mut again = app("vi");
    again.restore(&kept);
    assert_eq!(CHOICE.get(), Some(false));
    h.get_by_label("Không phân biệt dấu").click();
    h.run_steps(4);
    assert_eq!(finds(&mut h, "hòa đơn"), 2, "ticked, so accents never count");
}

/// With the Replace row open, what is highlighted is what is written as asked.
#[test]
fn replace_never_ignores_accents() {
    let dir = Dir::new("replace");
    let mut h = opened("vi", &dir);
    assert_eq!(finds(&mut h, "hoa don"), 2);
    assert!(h.state_mut().execute("edit.replace"));
    h.run_steps(4);
    assert!(h.state().views[0].find.as_ref().unwrap().strict);
    assert_eq!((finds(&mut h, "hoa don"), finds(&mut h, "hóa đơn")), (0, 2));
    set_choice(true);
    assert_eq!(finds(&mut h, "hoa don"), 0, "not even when the box was ticked");
}

/// Dark, in a small window, with a path longer than the window: everything stays inside, with a
/// dialog's room at the sides.
#[test]
fn a_long_path_and_a_small_window_keep_the_layout() {
    let dir = Dir::new("narrow");
    let deep = dir.0.join("Hồ sơ thanh toán công trình cầu đường bộ năm 2026").join("Quý 4 - hóa đơn và chứng từ kèm theo");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::rename(dir.0.join("a.pdf"), deep.join("a.pdf")).unwrap();
    let mut a = app("vi");
    a.wps = true;
    a.set_theme_preference(crate::ThemePreference::Dark);
    let mut h = Harness::builder().with_size(egui::vec2(520.0, 600.0)).with_max_steps(64).build_eframe(move |_| a);
    h.run_steps(3);
    search(&mut h, &Dir(deep), "hoa don", "Tìm");
    picture(&mut h, "hep-nen-toi.png");
    let window = h.get_by_role_and_label(egui::accesskit::Role::Window, "Tìm trong thư mục").rect();
    assert!(h.ctx.content_rect().contains_rect(window), "{window:?}");
    let row = h.get_by_label("Chọn thư mục…").rect();
    let path = h.get_by_label_contains("kèm theo").rect();
    let option = |label: &str| h.get_by_label(label).rect();
    assert!((option("Chỉ khớp toàn bộ từ").height() - option("Không phân biệt dấu").height()).abs() < 1.0, "no label is broken");
    for inside in [row, path, option("Chỉ khớp toàn bộ từ"), h.query_all_by_label("Tìm").last().unwrap().rect(), result(&h, 0).rect()] {
        assert!(inside.left() - window.left() >= 16.0 && window.right() - inside.right() >= 16.0, "{inside:?} in {window:?}");
    }
    assert!((path.center().y - row.center().y).abs() < 4.0, "on the button's line");
}

#[test]
fn a_path_is_cut_in_its_middle() {
    let width = |s: &str| s.chars().count() as f32;
    assert_eq!(fit_middle("/ngắn", 10.0, width), "/ngắn");
    let cut = fit_middle("/nhà/tài liệu/hóa đơn/năm 2026/tháng 12", 20.0, width);
    assert!(cut.starts_with("/nhà") && cut.ends_with("tháng 12") && cut.contains('…') && width(&cut) <= 20.0, "{cut}");
}
