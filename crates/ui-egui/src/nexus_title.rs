//! NexusOffice: a dialog's title. In the middle of the box, over its answers
//! ([`crate::nexus_button_row`]), as in every NexusOffice app.

use egui::{RichText, Ui};

/// Draws `text` as the title of the dialog `ui` is.
pub(crate) fn show(ui: &mut Ui, text: impl Into<String>) {
    let title = RichText::new(text).font(crate::theme::semibold(18.0));
    crate::nexus_button_row::show(ui, false, |ui| ui.label(title));
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;

    #[test]
    fn the_title_stands_in_the_middle_of_its_dialog() {
        let mut h = egui_kittest::Harness::new_ui_state(
            |ui, dialog: &mut egui::Rect| {
                crate::theme::install_fonts(ui.ctx());
                ui.set_width(400.0);
                super::show(ui, "Thuộc tính tài liệu");
                *dialog = ui.min_rect();
            },
            egui::Rect::NOTHING,
        );
        h.run_steps(3);
        let title = h.get_by_label("Thuộc tính tài liệu").rect();
        assert!((title.center().x - h.state().center().x).abs() < 2.0, "{title:?} in {:?}", h.state());
    }
}
