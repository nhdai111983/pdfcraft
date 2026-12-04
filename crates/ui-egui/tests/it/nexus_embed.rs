//! NexusOffice: the app in a tab of a host window (`PdfCraftApp::embed`), sharing the window's
//! egui context, and its one framework runtime, with the other tabs' apps. The host installs the
//! runtime once and hands the tab in front `before_input`, `frame_logic` and `frame_ui`, as the
//! NexusOffice window does.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use pdfcraft_ui_egui::PdfCraftApp;

/// A host window: one egui context, one runtime, the front tab's app drawn in it.
struct Window {
    tabs: Vec<PdfCraftApp>,
    front: usize,
}

impl Window {
    fn front(&mut self) -> &mut PdfCraftApp {
        &mut self.tabs[self.front]
    }

    /// Brings tab `i` forward, as the host does when its tab is clicked.
    fn show(&mut self, ctx: &egui::Context, i: usize) {
        self.front = i;
        self.tabs[i].reactivate(ctx);
    }
}

impl eframe::App for Window {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.front().before_input(ctx, raw);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.front().frame_logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.front().frame_ui(ui);
    }
}

/// An embedded app with `name` open from `bytes`.
fn tab(ctx: &egui::Context, name: &str, bytes: Vec<u8>) -> PdfCraftApp {
    let mut app = crate::control::new_app();
    app.set_option(ctx, "language", "en").unwrap();
    app.embed();
    app.open_bytes(ctx, name, None, bytes).unwrap();
    app
}

/// A host window over the apps `tabs` makes, the first in front.
fn window(size: egui::Vec2, tabs: impl FnOnce(&egui::Context) -> Vec<PdfCraftApp> + 'static) -> Harness<'static, Window> {
    let mut h = Harness::builder().with_size(size).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        Window { tabs: tabs(&cc.egui_ctx), front: 0 }
    });
    h.run_steps(8);
    h
}

fn embedded(bytes: Vec<u8>) -> Harness<'static, Window> {
    window(egui::vec2(1400.0, 900.0), move |ctx| vec![tab(ctx, "stable.pdf", bytes)])
}

/// A 300 pt square page with one line of text in an embedded TrueType font (Inter), so the inline
/// text editor draws it with the document's own font (`pdf-source-*` families).
fn embedded_font_pdf() -> Vec<u8> {
    use pdfcraft_cos::{Dict, Document, Object, Stream, write_incremental};
    use skrifa::MetadataProvider as _;
    let body = "BT /F1 18 Tf 20 220 Td (Stable source text) Tj ET";
    let objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Resources << /Font << /F1 3 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()),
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
    let mut cos = Document::open(std::sync::Arc::new(out)).unwrap();
    let bytes = include_bytes!("../../../../assets/fonts/Inter-Regular.ttf");
    let face = skrifa::FontRef::new(bytes).unwrap();
    let metrics = face.metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
    let glyphs = face.glyph_metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
    let units = 1000.0 / f64::from(metrics.units_per_em);
    let program = cos.add(Object::Stream(Stream::flate(Dict::new(), bytes)));
    let mut descriptor = Dict::new();
    descriptor.set(b"FontFile2".to_vec(), Object::Ref(program));
    descriptor.set(b"Ascent".to_vec(), Object::Real(f64::from(metrics.ascent) * units));
    descriptor.set(b"Descent".to_vec(), Object::Real(f64::from(metrics.descent) * units));
    let mut font = Dict::new();
    font.set(b"Type".to_vec(), Object::name("Font"));
    font.set(b"Subtype".to_vec(), Object::name("TrueType"));
    font.set(b"BaseFont".to_vec(), Object::name("Inter-Regular"));
    font.set(b"Encoding".to_vec(), Object::name("WinAnsiEncoding"));
    font.set(b"FirstChar".to_vec(), Object::Int(32));
    font.set(b"LastChar".to_vec(), Object::Int(126));
    font.set(
        b"Widths".to_vec(),
        Object::Array(
            (32..=126u8)
                .map(|c| {
                    let id = face.charmap().map(char::from(c)).unwrap();
                    Object::Real(f64::from(glyphs.advance_width(id).unwrap()) * units)
                })
                .collect(),
        ),
    );
    font.set(b"FontDescriptor".to_vec(), Object::Dict(descriptor));
    cos.update_dict(pdfcraft_cos::ObjRef::new(3, 0), |d| *d = font).unwrap();
    write_incremental(&cos, &Default::default()).unwrap().to_vec()
}

/// Whether the inline editor draws `text` this frame, in a document font.
fn editor_shows(h: &Harness<'_, Window>, text: &str) -> bool {
    h.output().shapes.iter().any(|s| match &s.shape {
        egui::Shape::Text(t) => t.galley.text() == text,
        _ => false,
    })
}

/// Opens the inline text editor on the fixture's line of text.
fn open_editor(h: &mut Harness<'static, Window>) -> String {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().front().execute(&ctx, "edit.edit_text"));
    h.run_steps(2);
    let page = h.state_mut().front().views[0].page_screen_rect(0).expect("on screen");
    let scale = page.width() / 300.0;
    let point = egui::pos2(page.left() + 40.0 * scale, page.top() + (300.0 - 225.0) * scale);
    h.hover_at(point);
    h.run_steps(1);
    h.drag_at(point);
    h.run_steps(1);
    h.drop_at(point);
    h.run_steps(8);
    h.state_mut().front().views[0].session.line_editor.as_ref().expect("the editor opens").text.clone()
}

/// The inline text editor is open when another app in the host window replaces the window's fonts.
/// The tab draws nothing with families egui no longer has (which panics): it installs its fonts
/// again, and the editor stays open with its draft, still drawn and still taking typing.
#[test]
fn the_text_editor_survives_another_editors_fonts() {
    let mut h = embedded(embedded_font_pdf());
    // Unchanged text is painted by the page; an edit shows the editor's own layout.
    let text = open_editor(&mut h);
    h.state_mut().front().views[0].session.line_editor.as_mut().unwrap().text.push_str(" edited");
    h.run_steps(2);
    let edited = format!("{text} edited");
    assert!(editor_shows(&h, &edited));
    // Another app (Nexus Docs) installs a font set of its own: none of this app's faces.
    h.ctx.set_fonts(egui::FontDefinitions::default());
    h.run_steps(10);
    let open = h.state_mut().front().views[0].session.line_editor.as_ref().map(|ed| ed.text.clone());
    assert_eq!(open.as_deref(), Some(edited.as_str()), "the editor is still open with the draft");
    assert!(editor_shows(&h, &edited), "and drawn");
    let app = h.state_mut().front();
    let doc = app.session.get(app.views[0].id).unwrap();
    assert!(!doc.text_blocks(0).iter().any(|b| b.editor_text.contains("edited")), "nothing applied yet");
    h.state_mut().front().views[0].session.line_editor.as_mut().unwrap().text.push('!');
    h.run_steps(2);
    assert!(editor_shows(&h, &format!("{edited}!")));
}

/// Save in "Save changes?" while a paragraph is open in the text editor saves the paragraph too
/// (the draft was left out of the file, and went with the closed tab).
#[test]
fn saving_while_closing_keeps_the_open_text_edit() {
    let files = std::sync::Arc::new(craft::host::ScriptedFiles::default());
    let picks = files.clone();
    let mut h = window(egui::vec2(1400.0, 900.0), move |ctx| {
        let mut app = crate::control::app_with_files(picks);
        app.set_option(ctx, "language", "en").unwrap();
        app.embed();
        app.open_bytes(ctx, "stable.pdf", None, embedded_font_pdf()).unwrap();
        vec![app]
    });
    open_editor(&mut h);
    h.state_mut().front().views[0].session.line_editor.as_mut().expect("the editor opens").text.push_str(" edited");
    h.run_steps(2);
    assert_eq!(h.state_mut().front().first_dirty(), Some(0), "the open draft is unsaved work");
    let out = std::env::temp_dir().join(format!("nexus-pdf-close-save-{}.pdf", std::process::id()));
    files.queue(craft::host::Picked::Paths(vec![out.clone()]));
    let ctx = h.ctx.clone();
    h.state_mut().front().request_close_tab(&ctx, 0);
    h.run_steps(3);
    h.query_all_by_label("Save").last().expect("closing asks: the prompt's Save button").click();
    for _ in 0..200 {
        h.run_steps(1);
        if h.state().tabs[0].views.is_empty() {
            break;
        }
    }
    assert!(h.state().tabs[0].views.is_empty(), "the tab closed after saving");
    let saved = files.file(&out).expect("saved");
    let mut s = pdfcraft_engine::Session::new();
    let id = s.open("stable.pdf", None, std::sync::Arc::new(saved), None).unwrap();
    let blocks = s.get(id).unwrap().text_blocks(0);
    assert!(
        blocks.iter().any(|b| b.editor_text.contains("edited")),
        "the draft is in the file: {:?}",
        blocks.iter().map(|b| &b.editor_text).collect::<Vec<_>>()
    );
}

/// Two embedded apps in one window, one runtime: each keeps its own documents and scroll position,
/// and each draws when its tab is in front.
#[test]
fn two_embedded_apps_keep_their_own_documents_and_scroll_positions() {
    let pages = |n: usize| {
        let mut objs: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into()];
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
        objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} /MediaBox [0 0 595 842] >>", kids.join(" ")));
        objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
        for i in 0..n {
            objs.push(format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>", 5 + 2 * i));
            let body = format!("BT /F1 24 Tf 72 700 Td (Trang {}) Tj ET", i + 1);
            objs.push(format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()));
        }
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offs = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let x = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offs {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    };
    let mut h = window(egui::vec2(1024.0, 700.0), move |ctx| vec![tab(ctx, "a.pdf", pages(6)), tab(ctx, "b.pdf", pages(6))]);
    let (a, b) = (h.state().tabs[0].views[0].id, h.state().tabs[1].views[0].id);
    assert_ne!(a, b, "documents of two tabs have different ids");
    h.state_mut().tabs[0].views[0].go_to_page(4);
    h.run_steps(8);
    assert_eq!(h.state().tabs[0].views[0].current(), 4, "the first tab scrolled to page 5");
    assert!(h.query_all_by_label_contains("a.pdf").next().is_some(), "the first tab draws its document");
    let ctx = h.ctx.clone();
    h.state_mut().show(&ctx, 1);
    h.run_steps(8);
    assert_eq!(h.state().tabs[1].views[0].current(), 0, "the second tab stays on its first page");
    assert!(h.query_all_by_label_contains("b.pdf").next().is_some(), "the second tab draws its document");
    assert!(h.query_all_by_label_contains("a.pdf").next().is_none(), "and only it");
    // Its commands reach it, not the tab behind.
    let ctx = h.ctx.clone();
    assert!(h.state_mut().front().execute(&ctx, "view.next_page"));
    h.run_steps(8);
    assert_eq!(h.state().tabs[1].views[0].current(), 1);
    assert_eq!(h.state().tabs[0].views[0].current(), 4, "the tab behind keeps its page");
    // Back to the first tab: it draws again where it was.
    h.state_mut().show(&ctx, 0);
    h.run_steps(8);
    assert!(h.query_all_by_label_contains("a.pdf").next().is_some());
    assert_eq!(h.state().tabs[0].views[0].current(), 4);
}

/// A comment being written is unsaved work: closing asks about it instead of losing it.
#[test]
fn a_comment_being_written_counts_as_unsaved() {
    let mut h = embedded(embedded_font_pdf());
    let app = h.state_mut().front();
    assert!(app.first_dirty().is_none());
    for set in [
        |a: &mut PdfCraftApp| a.views[0].session.comments.panel.reply = "Đồng ý với đề xuất".into(),
        |a: &mut PdfCraftApp| a.views[0].session.comments.panel.new_comment = "Cần sửa trang 2".into(),
        |a: &mut PdfCraftApp| a.views[0].session.comments.panel.editing = Some((Default::default(), 0, "Sửa lại".into())),
    ] {
        set(app);
        assert_eq!(app.first_dirty(), Some(0));
        let c = &mut app.views[0].session.comments.panel;
        c.reply.clear();
        c.new_comment.clear();
        c.editing = None;
        assert!(app.first_dirty().is_none());
    }
    h.run_steps(1);
}
