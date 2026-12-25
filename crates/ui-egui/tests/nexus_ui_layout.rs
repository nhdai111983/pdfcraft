//! NexusOffice (QC 2026-12-22): labels, fields and buttons line up. Measured in the real shell,
//! in Vietnamese when the catalogs are embedded and in English otherwise: a label and its control
//! share a centre line, and the controls of a form start at one left edge.
//! `PDFCRAFT_SHOTS=<dir>` saves screenshots to look at.

use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::i18n::{catalogs_embedded, t};

type H = Harness<'static, PdfCraftApp>;

/// Two centre lines or edges this close look the same.
const NEAR: f32 = 1.0;

/// Two pages and one bookmark.
const FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R /Outlines 5 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 300 400] >> endobj
3 0 obj << /Type /Page /Parent 2 0 R >> endobj
4 0 obj << /Type /Page /Parent 2 0 R >> endobj
5 0 obj << /Type /Outlines /First 6 0 R /Last 6 0 R /Count 1 >> endobj
6 0 obj << /Title (One) /Parent 5 0 R /Dest [3 0 R /Fit] >> endobj
trailer << /Root 1 0 R >>
%%EOF";

fn harness(theme: &'static str) -> H {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", if catalogs_embedded() { "vi" } else { "en" }).unwrap();
        app.set_option("theme", theme).unwrap();
        app.open_bytes("doc.pdf", None, FIXTURE.to_vec()).unwrap();
        app
    });
    h.run_steps(6);
    h
}

fn dialog(command: &str) -> H {
    let mut h = harness("light");
    assert!(h.state_mut().execute(command), "{command}");
    h.run_steps(5);
    h
}

fn shot(h: &mut H, name: &str) {
    if let Ok(dir) = std::env::var("PDFCRAFT_SHOTS") {
        h.render().unwrap().save(format!("{dir}/{name}.png")).unwrap();
    }
}

/// The label that reads `key` in the interface's language.
fn label(h: &H, key: &str) -> Rect {
    let text = t(key).to_string();
    h.get_by(move |n| n.role() == Role::Label && n.value().as_deref() == Some(text.as_str())).rect()
}

fn control(h: &H, role: Role, key: &str) -> Rect {
    h.get_by_role_and_label(role, t(key)).rect()
}

/// Where `text` is painted.
fn painted(h: &H, text: &str) -> Rect {
    fn find(shape: &egui::Shape, text: &str) -> Option<Rect> {
        match shape {
            egui::Shape::Text(s) if s.galley.text() == text => Some(s.galley.rect.translate(s.pos.to_vec2())),
            egui::Shape::Vec(all) => all.iter().find_map(|s| find(s, text)),
            _ => None,
        }
    }
    h.output().shapes.iter().find_map(|s| find(&s.shape, text)).unwrap_or_else(|| panic!("{text:?} is not painted"))
}

#[track_caller]
fn same_line(what: &str, a: Rect, b: Rect) {
    assert!((a.center().y - b.center().y).abs() <= NEAR, "{what}: centres differ, {a:?} and {b:?}");
}

#[track_caller]
fn same_left(what: &str, all: &[Rect]) {
    for r in all {
        assert!((r.left() - all[0].left()).abs() <= NEAR, "{what}: left edges differ, {all:?}");
    }
}

#[test]
fn the_find_bar_is_on_one_centre_line() {
    let mut h = harness("dark");
    h.state_mut().views[0].open_find();
    h.run_steps(4);
    shot(&mut h, "p1-find");
    let field = control(&h, Role::TextInput, "Find text");
    same_line("the hint in its field", painted(&h, t("Find text")), field);
    same_line("the field and the buttons", field, control(&h, Role::Button, "Find options"));
    h.event(egui::Event::Text("Ấệg".into()));
    h.run_steps(3);
    same_line("typed text in its field", painted(&h, "Ấệg"), control(&h, Role::TextInput, "Find text"));
}

#[test]
fn the_bookmark_search_is_on_one_centre_line() {
    let mut h = harness("light");
    h.state_mut().set_option("left", "bookmarks").unwrap();
    h.run_steps(4);
    shot(&mut h, "p1-bookmarks");
    let field = control(&h, Role::TextInput, "Search");
    assert!(field.height() >= 24.0, "{field:?}");
    same_line("the label and its field", label(&h, "Search"), field);
    same_line("the field and Clear", field, control(&h, Role::Button, "Clear"));
}

#[test]
fn watermark_controls_start_at_one_edge_beside_their_labels() {
    let mut h = dialog("edit.watermark");
    h.state_mut().marks_draft.wm.text = "MẬT".into();
    h.run_steps(3);
    shot(&mut h, "p2-watermark");
    let field = h.get_by(|n| n.role() == Role::MultilineTextInput).rect();
    same_line("the text in its field", painted(&h, "MẬT"), field);
    same_line("Text", label(&h, "Text"), field);
    let source = control(&h, Role::RadioButton, "Text");
    let rotation = h.get_by_role_and_label(Role::RadioButton, "-45°").rect();
    let location = control(&h, Role::RadioButton, "Appear behind page");
    let opacity = h.get_by(|n| n.role() == Role::Slider).rect();
    for (key, r) in [("Source", source), ("Rotation", rotation), ("Opacity", opacity), ("Location", location)] {
        same_line(key, label(&h, key), r);
    }
    same_left("controls", &[field, source, rotation, opacity, location]);
    same_left("labels", &["Source", "Text", "Size", "Rotation", "Opacity", "Location"].map(|k| label(&h, k)));
}

#[test]
fn header_and_footer_fields_fill_the_dialog_in_three_equal_columns() {
    let mut h = dialog("edit.header_footer");
    shot(&mut h, "p3-header-footer");
    let fields: Vec<Rect> = h.get_all_by(|n| n.role() == Role::MultilineTextInput).map(|n| n.rect()).collect();
    assert_eq!(fields.len(), 6);
    for k in 0..3 {
        same_left("a column", &[fields[k], fields[k + 3]]);
        assert!((fields[k].width() - fields[0].width()).abs() <= NEAR, "{fields:?}");
    }
    let ok = h.get_by_role_and_label(Role::Button, "OK").rect();
    let cancel = h.get_by_role_and_label(Role::Button, "Hủy").rect();
    let middle = (fields[0].left() + fields[2].right()) / 2.0;
    assert!((ok.union(cancel).center().x - middle).abs() <= NEAR, "{ok:?} {cancel:?} in the middle of {fields:?}");
    assert!((fields[0].left() - label(&h, "Font:").left()).abs() <= NEAR);
    // No smaller than the dialog's other labels.
    assert!(label(&h, "Left Header Text").height() >= label(&h, "Font:").height());
}

#[test]
fn page_boxes_pages_label_is_beside_the_first_choice() {
    let mut h = dialog("page.boxes");
    shot(&mut h, "p4-page-boxes");
    same_line("Pages", label(&h, "Pages"), control(&h, Role::RadioButton, "All"));
    let top = control(&h, Role::SpinButton, "Top");
    same_line("Top", label(&h, "Top"), top);
    same_left("controls", &[top, control(&h, Role::RadioButton, "All"), control(&h, Role::Button, "Set to zero")]);
}

#[test]
fn bates_numbering_says_so_and_header_and_footer_does_not() {
    let mut h = dialog("edit.bates");
    shot(&mut h, "p5-bates");
    label(&h, "Bates numbering");
    h.get_by_role_and_label(Role::Button, t("Cancel")).click();
    h.run_steps(3);
    assert!(h.state_mut().execute("edit.header_footer"));
    h.run_steps(3);
    let title = t("Bates numbering");
    assert!(h.query_by(|n| n.role() == Role::Label && n.value().as_deref() == Some(title)).is_none());
}

#[test]
fn recognize_text_speaks_plainly() {
    let mut h = dialog("ocr.recognize");
    shot(&mut h, "p6-ocr");
    assert!(h.query_by(|n| n.value().is_some_and(|v| v.contains("PDFCRAFT_MODELS"))).is_none(), "no environment variables");
    if catalogs_embedded() {
        assert_eq!(t("Skip"), "Bỏ qua");
        assert!(h.query_by(|n| n.value().as_deref() == Some("Skip")).is_none());
    }
}

#[test]
fn document_properties_tabs_share_one_line() {
    let mut h = harness("light");
    h.state_mut().set_option("dialog", "properties").unwrap();
    h.run_steps(5);
    shot(&mut h, "p7-properties");
    let first = control(&h, Role::Button, "Description");
    for key in ["Initial View", "Security", "Fonts", "Custom", "Advanced", "Space Audit"] {
        same_line(key, first, control(&h, Role::Button, key));
    }
}

#[test]
fn text_is_in_the_middle_of_a_dialog_field() {
    let mut h = harness("light");
    h.state_mut().set_option("dialog", "properties").unwrap();
    h.run_steps(5);
    let field = control(&h, Role::TextInput, "Title");
    h.get_by_role_and_label(Role::TextInput, t("Title")).click();
    h.run_steps(2);
    h.event(egui::Event::Text("Ấệg".into()));
    h.run_steps(3);
    same_line("Title", painted(&h, "Ấệg"), field);
}
