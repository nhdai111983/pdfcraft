//! NexusOffice: Edit a PDF ▸ Align and distribute, for the objects selected together. The icons are
//! our own drawing: a guide line and two bars.

use egui::{Rect, Stroke, vec2};
use pdfcraft_engine::Arrange;

use crate::PdfCraftApp;
use crate::theme::{self, Tokens};

const BUTTON: f32 = 30.0;

/// The page's buttons for the selection of the active document, with two objects or more.
pub(crate) fn section(app: &mut PdfCraftApp, ui: &mut egui::Ui, t: &Tokens) {
    let Some((i, _)) = app.active_ids() else { return };
    let count = app.views[i].objects.count();
    if count < 2 {
        return;
    }
    crate::widgets::section_title(ui, tl!("Align and distribute"));
    let mut chosen = None;
    let align = [
        (Arrange::Left, tl!("Align left edges")),
        (Arrange::Centre, tl!("Align centres")),
        (Arrange::Right, tl!("Align right edges")),
        (Arrange::Top, tl!("Align top edges")),
        (Arrange::Middle, tl!("Align middles")),
        (Arrange::Bottom, tl!("Align bottom edges")),
    ];
    let distribute = [(Arrange::Across, tl!("Distribute across")), (Arrange::Down, tl!("Distribute down"))];
    // Two rows: one of all eight is wider than the panel.
    for row in [align.as_slice(), distribute.as_slice()] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(how, label) in row {
                let enabled = count >= how.least();
                let resp = ui.add_enabled_ui(enabled, |ui| button(ui, t, how, label)).inner;
                if resp.on_disabled_hover_text(format!("{label} — {}", tl!("Select at least three objects"))).clicked() {
                    chosen = Some(how);
                }
            }
        });
    }
    if let Some(how) = chosen {
        app.views[i].objects.arrange(how);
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
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use pdfcraft_engine::{Edit, EditableObject};

    fn objects(h: &Harness<'_, PdfCraftApp>) -> Vec<EditableObject> {
        let app = h.state();
        app.session.get(app.views[0].id).unwrap().editable_objects(0).unwrap()
    }

    fn click(h: &mut Harness<'_, PdfCraftApp>, label: &str) {
        h.get_by_label(label).click();
        h.run_steps(6);
    }

    /// Three paragraphs, each further right: Align left edges moves them in one step, and they
    /// stay selected for the next button.
    #[test]
    fn the_selection_is_aligned_in_one_step_and_kept() {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|_| {
            let mut app = PdfCraftApp::new();
            app.set_option("language", "en").unwrap();
            let bytes = app.session.create_from_text("Letter", "One.\n\nThe second paragraph.\n\nThe third.").unwrap();
            app.open_bytes("letter.pdf", None, bytes.as_ref().clone()).unwrap();
            let id = app.views[0].id;
            for (i, o) in app.session.get(id).unwrap().editable_objects(0).unwrap().into_iter().enumerate().skip(1) {
                app.session.apply(id, Edit::MoveObjects { page: 0, objects: vec![o.target], offset: [20.0 * i as f64, 0.0] }).unwrap();
            }
            assert!(app.execute("edit.edit_text"));
            app
        });
        h.run_steps(8);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(4);
        let edge = h.get_by_label("Close panel").rect().right();
        for last in ["Align bottom edges", "Distribute down"] {
            assert!(h.get_by_label(last).rect().right() <= edge, "{last} is inside the panel");
        }
        let before = objects(&h);
        click(&mut h, "Align left edges");
        let after = objects(&h);
        assert!(after.iter().all(|o| (o.rect[0] - before[0].rect[0]).abs() < 0.1), "{after:?}");
        h.get_by_label("3 objects selected");
        click(&mut h, "Align right edges");
        let right = objects(&h);
        assert!(right.iter().all(|o| (o.rect[2] - right[0].rect[2]).abs() < 0.1), "{right:?}");
        let app = h.state_mut();
        let id = app.views[0].id;
        app.session.undo(id).unwrap();
        app.session.undo(id).unwrap();
        assert_eq!(objects(&h), before, "a step for each");
    }
}
