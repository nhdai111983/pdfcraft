//! The window that numbers the pages of several files: what it shows before anything is written,
//! the copies it writes, and what it says of the files it could not do.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;

type H = Harness<'static, PdfCraftApp>;

struct Dir(PathBuf);

impl Dir {
    /// `tap 1.pdf` (2 pages), `tap 2.pdf` (3), `tap 10.pdf` (1), `hong.pdf` (broken) and `out`.
    fn new(test: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("nexus-number-window-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("out")).unwrap();
        for (name, pages) in [("tap 1.pdf", 2), ("tap 2.pdf", 3), ("tap 10.pdf", 1)] {
            let bytes = pdfcraft_engine::Session::new().create_from_text("t", &vec!["Hồ sơ"; pages].join("\u{c}")).unwrap();
            std::fs::write(dir.join(name), bytes.as_ref()).unwrap();
        }
        std::fs::write(dir.join("hong.pdf"), "junk").unwrap();
        Dir(dir)
    }

    fn paths(&self, names: &[&str]) -> Vec<String> {
        names.iter().map(|n| self.0.join(n).to_string_lossy().into_owned()).collect()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The window open over an app in `lang`, with `names` added by its button.
fn window(dir: &Dir, lang: &str, names: &[&str], size: egui::Vec2, dark: bool) -> H {
    let mut a = PdfCraftApp::new();
    a.wps = true;
    a.system_clipboard = false;
    a.set_option("language", lang).unwrap();
    a.set_theme_preference(if dark { crate::ThemePreference::Dark } else { crate::ThemePreference::Light });
    a.pick_override = Some(dir.paths(names));
    let mut h = Harness::builder().with_size(size).with_max_steps(64).build_eframe(move |_| a);
    h.run_steps(3);
    assert!(h.state_mut().execute("page.number_files"));
    h.run_steps(3);
    h.get_by_label(if lang == "vi" { "Thêm tệp…" } else { "Add files…" }).click();
    wait(&mut h, "the files are read", |s| !s.files.is_empty() && s.files.iter().all(|f| f.pages.is_some()));
    h
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    WINDOW.with_borrow_mut(|w| f(w.as_mut().expect("the window is open")))
}

fn wait(h: &mut H, what: &str, done: impl Fn(&State) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !with(|s| done(s)) {
        assert!(std::time::Instant::now() < end, "never: {what}");
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    h.run_steps(3);
}

/// A picture for a person to look at, when a folder is named for them.
fn picture(h: &mut H, name: &str) {
    if let Ok(dir) = std::env::var("PDFCRAFT_SHOTS") {
        h.render().unwrap().save(Path::new(&dir).join(name)).unwrap();
    }
}

#[test]
fn files_are_numbered_in_the_order_shown() {
    let dir = Dir::new("order");
    let mut h = window(&dir, "vi", &["tap 10.pdf", "hong.pdf", "tap 2.pdf", "tap 1.pdf"], egui::vec2(1280.0, 800.0), false);
    h.get_by_label("Xếp theo tên").click();
    h.run_steps(2);
    with(|s| {
        s.numbering.prefix = "HĐ-".into();
        s.numbering.start = 7;
        s.numbering.digits = 4;
    });
    h.run_steps(3);
    // By name with 2 before 10; the broken file takes no numbers.
    for row in [
        "1. hong.pdf, , bị hỏng hoặc không phải PDF",
        "2. tap 1.pdf, 2 trang, HĐ-0007 – HĐ-0008",
        "3. tap 2.pdf, 3 trang, HĐ-0009 – HĐ-0011",
        "4. tap 10.pdf, 1 trang, HĐ-0012",
    ] {
        assert!(h.query_by_label(row).is_some(), "{row}");
    }
    let button = |h: &H| h.query_all_by_label("Đánh số trang").last().unwrap().accesskit_node().is_disabled();
    assert!(button(&h), "not before there is a folder");
    h.state_mut().pick_override = Some(dir.paths(&["out"]));
    h.get_by_label("Lưu bản sao vào…").click();
    wait(&mut h, "the folder is taken", |s| s.folder.is_some());
    picture(&mut h, "danh-so.png");
    let before = h.get_by_role_and_label(egui::accesskit::Role::Window, "Đánh số trang qua nhiều tệp").rect();
    h.run_steps(30);
    let after = h.get_by_role_and_label(egui::accesskit::Role::Window, "Đánh số trang qua nhiều tệp").rect();
    assert!((after.height() - before.height()).abs() < 1.0 && after.height() < 700.0, "it doesn't grow by itself: {before:?} {after:?}");
    // Moved up, a file takes the numbers of the one it passes.
    h.get_by_label_contains("4. tap 10.pdf").click();
    h.run_steps(2);
    h.get_by_label("Chuyển lên").click();
    h.run_steps(2);
    assert!(h.query_by_label("3. tap 10.pdf, 1 trang, HĐ-0009").is_some());
    h.query_all_by_label("Đánh số trang").last().unwrap().click();
    wait(&mut h, "the run ends", |s| s.ended.is_some());
    assert!(h.query_by_label("Đã lưu 3 bản đã đánh số.").is_some());
    assert!(h.query_by_label("1 tệp không đánh số được:").is_some());
    assert!(h.query_by_label("hong.pdf: bị hỏng hoặc không phải PDF").is_some());
    picture(&mut h, "danh-so-xong.png");
    assert!(h.get_by_role_and_label(egui::accesskit::Role::Window, "Đánh số trang qua nhiều tệp").rect().height() <= before.height() + 1.0);
    // What the run says is in the window, and the window in the screen.
    let window = h.get_by_role_and_label(egui::accesskit::Role::Window, "Đánh số trang qua nhiều tệp").rect();
    assert!(h.ctx.content_rect().contains_rect(window), "{window:?}");
    assert!(window.contains_rect(h.get_by_label("hong.pdf: bị hỏng hoặc không phải PDF").rect()));
    let mut out: Vec<_> = std::fs::read_dir(dir.0.join("out")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    out.sort();
    assert_eq!(out, ["tap 1.pdf", "tap 10.pdf", "tap 2.pdf"]);
    let copy = dir.0.join("out/tap 10.pdf").to_string_lossy().into_owned();
    h.state_mut().open_path(&copy);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    WINDOW.set(None);
    while h.state().views.first().is_none_or(|v| v.texts.is_empty()) {
        assert!(std::time::Instant::now() < end, "the copy opens");
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(h.state().views[0].texts[&0].find("HĐ-0009").len(), 1);
    h.state_mut().run_wps_item("nx.fit_page");
    let end = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while std::time::Instant::now() < end {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    picture(&mut h, "ban-da-danh-so.png");
}

/// In a small dark window with a prefix that can't be used: it is said, nothing can be started,
/// and everything stays inside the window.
#[test]
fn settings_that_cannot_be_used_are_said() {
    let dir = Dir::new("problem");
    let mut h = window(&dir, "vi", &["tap 1.pdf", "hong.pdf"], egui::vec2(560.0, 640.0), true);
    with(|s| {
        s.folder = Some(dir.0.join("out"));
        s.numbering.prefix = "Quyển 書".into();
    });
    h.run_steps(3);
    picture(&mut h, "danh-so-hep-toi.png");
    assert!(h.query_by_label("Không có phông chữ nào viết được ký tự 書").is_some());
    let button = h.query_all_by_label("Đánh số trang").last().unwrap();
    assert!(button.accesskit_node().is_disabled());
    let window = h.get_by_role_and_label(egui::accesskit::Role::Window, "Đánh số trang qua nhiều tệp").rect();
    assert!(h.ctx.content_rect().contains_rect(window), "{window:?}");
    let close = h.query_all_by_label("Đóng").last().unwrap().rect();
    let middle = (button.rect().left() + close.right()) / 2.0;
    assert!((middle - window.center().x).abs() < 2.0, "the answers stand in the middle: {middle} of {window:?}");
    for inside in [button.rect(), h.get_by_label("Lưu bản sao vào…").rect(), h.get_by_label_contains("1. tap 1.pdf").rect()] {
        assert!(window.contains_rect(inside), "{inside:?} in {window:?}");
    }
}

#[test]
fn cancel_stops_before_the_next_file_and_keeps_the_copies() {
    let dir = Dir::new("cancel");
    let many: Vec<String> = (0..200).map(|i| format!("{i}.pdf")).collect();
    for name in &many {
        std::fs::copy(dir.0.join("tap 1.pdf"), dir.0.join(name)).unwrap();
    }
    let names: Vec<&str> = many.iter().map(String::as_str).collect();
    let mut h = window(&dir, "en", &names, egui::vec2(1280.0, 800.0), false);
    with(|s| s.folder = Some(dir.0.join("out")));
    h.run_steps(2);
    h.query_all_by_label("Number pages").last().unwrap().click();
    wait(&mut h, "a first copy while it goes on", |s| s.job.as_ref().is_some_and(|j| j.done > 0));
    picture(&mut h, "danh-so-dang-chay.png");
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    wait(&mut h, "it stops", |s| s.ended.is_some());
    let (ended, done) = with(|s| (s.ended, s.files.iter().filter(|f| f.out.is_some()).count()));
    assert_eq!((ended, std::fs::read_dir(dir.0.join("out")).unwrap().count()), (Some(false), done));
    assert!(done < names.len() && h.query_by_label_contains("Stopped before the end.").is_some());
}

/// What can't be done is said in a colour that reads on every surface it stands on, here and in
/// the folder search.
#[test]
fn errors_read_on_both_themes() {
    let light = |c: egui::Color32| {
        let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    for kind in [theme::ThemeKind::Light, theme::ThemeKind::Dark] {
        let t = Tokens::for_kind(kind);
        let error = light(theme::error_text(kind));
        for surface in [t.card, t.panel, t.chrome, t.field, t.selected, t.hover].map(light) {
            assert!(error.max(surface) / error.min(surface) >= 4.5, "{kind:?}: {}", error.max(surface) / error.min(surface));
        }
    }
}
