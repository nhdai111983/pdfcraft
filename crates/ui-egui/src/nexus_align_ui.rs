//! NexusOffice: Edit a PDF ▸ Align and distribute, for the objects selected together. The icons are
//! our own drawing: a guide line and two bars.

use egui::{Rect, Stroke, vec2};
use pdfcraft_engine::Arrange;

use crate::PdfCraftApp;
use crate::theme::{self, Tokens};

const BUTTON: f32 = 30.0;

/// The page's buttons for the selection of the active document, with two objects or more.
pub(crate) fn section(app: &mut PdfCraftApp, ui: &mut egui::Ui, t: &Tokens) {
    let Some((i, id)) = app.active_ids() else { return };
    let count = app.views[i].objects.count();
    if count < 2 {
        return;
    }
    crate::widgets::section_title(ui, tl!("Align and distribute"));
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (how, label) in [
            (Arrange::Left, tl!("Align left edges")),
            (Arrange::Centre, tl!("Align centres")),
            (Arrange::Right, tl!("Align right edges")),
            (Arrange::Top, tl!("Align top edges")),
            (Arrange::Middle, tl!("Align middles")),
            (Arrange::Bottom, tl!("Align bottom edges")),
            (Arrange::Across, tl!("Distribute across")),
            (Arrange::Down, tl!("Distribute down")),
        ] {
            let enabled = count >= how.least();
            let resp = ui.add_enabled_ui(enabled, |ui| button(ui, t, how, label)).inner;
            if resp.on_disabled_hover_text(format!("{label} — {}", tl!("Select at least three objects"))).clicked() {
                chosen = Some(how);
            }
        }
    });
    let Some(how) = chosen else { return };
    let Some(doc) = app.session.get(id) else { return };
    let view = &mut app.views[i];
    if view.pending_edit.is_none() {
        view.pending_edit = view.objects.arrange(doc, how);
    }
}

fn button(ui: &mut egui::Ui, t: &Tokens, how: Arrange, label: &str) -> egui::Response {
    let resp = ui.add(egui::Button::new("").min_size(vec2(BUTTON, BUTTON)));
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let ink = if enabled { t.icon } else { t.icon.gamma_multiply(0.4) };
    for (bar, line) in glyph(how) {
        let at = Rect::from_center_size(resp.rect.center(), vec2(16.0, 16.0));
        let bar = Rect::from_min_max(at.min + bar.min.to_vec2(), at.min + bar.max.to_vec2());
        if line {
            ui.painter().rect_filled(bar, 0.0, ink);
        } else {
            ui.painter().rect_stroke(bar, 1.0, Stroke::new(1.3, ink), egui::StrokeKind::Inside);
        }
    }
    theme::hand(resp).on_hover_text(label)
}

/// What is drawn for `how` in a square of 16 points: boxes, and lines (`true`) they stand at.
fn glyph(how: Arrange) -> Vec<(Rect, bool)> {
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
    // Drawn as for the horizontal axis; the others are the same with x and y exchanged.
    let shapes = match how {
        Arrange::Left | Arrange::Top => vec![(r(0.0, 0.0, 1.4, 16.0), true), (r(3.0, 2.0, 15.0, 7.0), false), (r(3.0, 9.0, 10.0, 14.0), false)],
        Arrange::Right | Arrange::Bottom => {
            vec![(r(14.6, 0.0, 16.0, 16.0), true), (r(1.0, 2.0, 13.0, 7.0), false), (r(6.0, 9.0, 13.0, 14.0), false)]
        }
        Arrange::Centre | Arrange::Middle => vec![
            (r(7.3, 0.0, 8.7, 2.0), true),
            (r(1.0, 2.0, 15.0, 7.0), false),
            (r(7.3, 7.0, 8.7, 9.0), true),
            (r(4.0, 9.0, 12.0, 14.0), false),
            (r(7.3, 14.0, 8.7, 16.0), true),
        ],
        Arrange::Across | Arrange::Down => {
            vec![(r(0.0, 0.0, 1.4, 16.0), true), (r(5.0, 3.0, 11.0, 13.0), false), (r(14.6, 0.0, 16.0, 16.0), true)]
        }
    };
    let turned = matches!(how, Arrange::Top | Arrange::Middle | Arrange::Bottom | Arrange::Down);
    let turn = |r: Rect| if turned { Rect::from_min_max(egui::pos2(r.min.y, r.min.x), egui::pos2(r.max.y, r.max.x)) } else { r };
    shapes.into_iter().map(|(r, line)| (turn(r), line)).collect()
}

/// What is said when aligning put objects over one another.
pub(crate) fn covers_message(page: usize) -> String {
    crate::i18n::fmt(tl!("Objects on page {page} now cover one another. Undo, or move them apart."), &[("page", &page.saturating_add(1).to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdfcraft_engine::Edit;

    /// Three paragraphs, each further right: Align left edges moves them in one step, and they
    /// stay selected for the next button.
    #[test]
    fn the_selection_is_aligned_in_one_step_and_kept() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let bytes = app.session.create_from_text("Letter", "One.\n\nThe second paragraph.\n\nThe third.").unwrap();
        app.open_bytes("letter.pdf", None, bytes.as_ref().clone()).unwrap();
        let id = app.views[0].id;
        let objects = |app: &PdfCraftApp| app.session.get(id).unwrap().editable_objects(0).unwrap();
        for (i, o) in objects(&app).into_iter().enumerate().skip(1) {
            app.session.apply(id, Edit::MoveObjects { page: 0, objects: vec![o.target], offset: [20.0 * i as f64, 0.0] }).unwrap();
        }
        let ctx = egui::Context::default();
        let arrange = |app: &mut PdfCraftApp, how: Arrange| {
            let doc = app.session.get(id).unwrap();
            app.views[0].objects.prepare(doc, true, &ctx, Default::default());
            if app.views[0].objects.count() == 0 {
                crate::object_ui::select_all(&mut app.views[0], doc);
            }
            app.views[0].objects.arrange(doc, how)
        };
        let before = objects(&app);
        let edit = arrange(&mut app, Arrange::Left).unwrap();
        assert!(app.apply_edit(edit));
        let after = objects(&app);
        assert!(after.iter().all(|o| (o.rect[0] - before[0].rect[0]).abs() < 0.1), "{after:?}");
        assert!(arrange(&mut app, Arrange::Left).is_none(), "in place already");
        assert_eq!(app.views[0].objects.count(), before.len(), "still selected");
        assert!(app.views[0].objects.notice.is_some());
        app.session.undo(id).unwrap();
        assert_eq!(objects(&app), before, "one Undo");
    }
}
