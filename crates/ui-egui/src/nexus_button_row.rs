//! NexusOffice: the last row of a dialog, its answers.
//!
//! One rule in every NexusOffice app (Henry 2026-12-26): the buttons stand in the middle of the
//! dialog, as one group, and read in the order Office and WPS use on Windows: the main button
//! first, then the others, Cancel or Close last. That is also the order Tab steps through them and
//! the order of the "Lưu thay đổi?" prompt (`nexus_save_prompt`).
//!
//! A row that also holds something at its near end (a check box, "Reset…") is not such a group: it
//! goes above, in a row of its own. This file is the same, byte for byte, in the four forks.

use egui::{Align, Layout, Ui, vec2};

/// Space between two buttons (DESIGN_SYSTEM.md §3, the 4 px grid).
pub const GAP: f32 = 8.0;

/// Draws a dialog's answers in the middle of `ui`, running from the right when the interface is
/// mirrored (`rtl`). `add` adds the main button first, Cancel last.
pub fn show<R>(ui: &mut Ui, rtl: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    // The row's width is known once it is drawn. A row that is new, or whose labels changed, is
    // laid out again before anyone sees it.
    let id = ui.next_auto_id().with("nexus_button_row");
    let last = ui.data(|d| d.get_temp::<f32>(id));
    let room = ui.available_width();
    let lead = last.map_or(0.0, |w| ((room - w) / 2.0).max(0.0).floor());
    let layout = if rtl { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    let height = ui.spacing().interact_size.y;
    let row = ui.allocate_ui_with_layout(vec2(room, height), layout, |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let edges = ui.max_rect().x_range();
        ui.add_space(lead);
        let from = ui.cursor();
        let r = add(ui);
        let used = if rtl { from.right() - ui.min_rect().left() } else { ui.min_rect().right() - from.left() };
        // The dialog stays as wide as it was offered: only its content decides its width.
        ui.expand_to_include_x(edges.min);
        ui.expand_to_include_x(edges.max);
        (r, used.max(0.0))
    });
    let (r, used) = row.inner;
    if last.is_none_or(|w| (w - used).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_discard("a dialog's buttons move to its middle");
    }
    r
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;

    /// The buttons are one group in the middle, the main one first, also when a label changes and
    /// in a mirrored interface.
    #[test]
    fn the_buttons_stand_in_the_middle_with_the_main_one_first() {
        for rtl in [false, true] {
            let mut h = egui_kittest::Harness::new_ui_state(
                |ui, (cancel, dialog): &mut (&str, egui::Rect)| {
                    ui.set_width(400.0);
                    *dialog = ui.max_rect();
                    super::show(ui, rtl, |ui| {
                        let _ = ui.button("OK");
                        let _ = ui.button(*cancel);
                    });
                },
                ("Cancel", egui::Rect::NOTHING),
            );
            for cancel in ["Cancel", "A much longer way to say no"] {
                h.state_mut().0 = cancel;
                h.run();
                let (ok, no) = (h.get_by_label("OK").rect(), h.get_by_label(cancel).rect());
                assert_eq!(ok.center().x < no.center().x, !rtl, "{ok:?} {no:?}");
                let off = ok.union(no).center().x - h.state().1.center().x;
                assert!(off.abs() <= 1.0, "{off} from the middle, rtl {rtl}");
            }
        }
    }
}
