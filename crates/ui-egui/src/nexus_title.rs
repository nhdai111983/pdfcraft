//! NexusOffice: a dialog's title. In the middle of the box, over its answers
//! ([`crate::nexus_button_row`]), as in every NexusOffice app.
//!
//! At the top of a modal ([`crate::widgets::show_modal`]) it stands on the same tinted band, with
//! the same close button at its end, as the title bars of the other apps' dialogs.

use egui::{Color32, CornerRadius, Id, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

use crate::theme::Tokens;

/// The band's height, and the room under it.
const BAND_H: f32 = 33.0;
const UNDER: f32 = 6.0;

/// The modal being drawn: where its contents start, how far its card reaches around them, and how
/// wide they came out last time (a long row makes a dialog wider than it asked to be).
#[derive(Clone, Copy)]
struct Top {
    modal: Id,
    contents: egui::Pos2,
    pad: egui::Vec2,
    corner: u8,
    wide: Option<f32>,
    drawn: bool,
}

fn top_id() -> Id {
    Id::unique("nexus_title_top")
}

fn wide_id(modal: Id) -> Id {
    modal.with("nexus_title_wide")
}

/// Tells [`show`] that `ui` is the contents of `modal`, whose card reaches `pad` around them.
pub(crate) fn begin(ui: &Ui, modal: Id, pad: egui::Vec2, corner: u8) {
    ui.data_mut(|d| {
        let wide = d.get_temp(wide_id(modal));
        d.insert_temp(top_id(), Top { modal, contents: ui.max_rect().min, pad, corner, wide, drawn: false });
    });
}

/// The modal's contents are drawn: a title narrower or wider than they are is drawn again, before
/// anyone sees it.
pub(crate) fn end(ui: &Ui) {
    let Some(top) = ui.data(|d| d.get_temp::<Top>(top_id())) else { return };
    ui.data_mut(|d| d.remove::<Top>(top_id()));
    let wide = ui.min_rect().width();
    if top.drawn && top.wide.is_none_or(|w| (w - wide).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(wide_id(top.modal), wide));
        ui.ctx().request_discard("a dialog's title reaches its edges");
    }
}

/// Draws `text` as the title of the dialog `ui` is. In a modal the close button at its end closes
/// it as Esc does.
pub(crate) fn show(ui: &mut Ui, text: impl Into<String>) {
    let at = ui.next_widget_position();
    let top = ui
        .data(|d| d.get_temp::<Top>(top_id()))
        .filter(|t| (at.y - t.contents.y).abs() < BAND_H && (ui.max_rect().left() - t.contents.x).abs() < 1.0);
    let title = RichText::new(text).font(crate::theme::semibold(if top.is_some() { 16.0 } else { 18.0 }));
    let Some(top) = top else {
        crate::nexus_button_row::show(ui, false, |ui| ui.label(title));
        return;
    };
    let t = Tokens::get(ui.ctx());
    ui.data_mut(|d| d.insert_temp(top_id(), Top { drawn: true, ..top }));
    let left = ui.max_rect().left();
    let contents = egui::Rangef::new(left, left + top.wide.unwrap_or(ui.max_rect().width()));
    let sides = contents.expand(top.pad.x);
    let from = top.contents.y - top.pad.y;
    let band = Rect::from_x_y_ranges(sides, from..=from + BAND_H);
    // Inside the card's own one-point outline.
    let corner = CornerRadius { nw: top.corner, ne: top.corner, sw: 0, se: 0 };
    ui.painter().rect_filled(band, corner, band_fill(&t));
    ui.painter().hline(band.x_range(), band.bottom(), Stroke::new(1.0, t.divider));
    // A child of its own: what stands above the contents must not make the card taller.
    let row = Rect::from_x_y_ranges(contents, band.y_range());
    let mut over = ui.new_child(egui::UiBuilder::new().max_rect(row));
    over.spacing_mut().interact_size.y = BAND_H;
    crate::nexus_button_row::show(&mut over, false, |ui| ui.label(title));
    close_button(ui, &t, band);
    let below = band.bottom() + UNDER - ui.cursor().top();
    if below > 0.0 {
        ui.add_space(below);
    }
}

fn band_fill(t: &Tokens) -> Color32 {
    if t.dark() { t.hover } else { Color32::from_rgb(0xEE, 0xF2, 0xF7) }
}

fn close_button(ui: &mut Ui, t: &Tokens, band: Rect) {
    let rect = Rect::from_center_size(pos2(band.right() - 22.0, band.center().y), vec2(26.0, 26.0));
    let r = ui.interact(rect, ui.scope_id().with("nexus_title_close"), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Close Window")));
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 6.0, if t.dark() { t.pressed } else { t.border });
    }
    let (c, k, pen) = (rect.center(), 5.0, Stroke::new(1.3, t.text));
    ui.painter().line_segment([c + vec2(-k, -k), c + vec2(k, k)], pen);
    ui.painter().line_segment([c + vec2(k, -k), c + vec2(-k, k)], pen);
    if r.clicked() {
        ui.close();
    }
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

    /// The band's button closes a modal the way Esc does, whichever dialog it is.
    #[test]
    fn the_close_button_closes_the_modal() {
        let mut h = egui_kittest::Harness::new_ui_state(
            |ui, closed: &mut bool| {
                crate::theme::install_fonts(ui.ctx());
                let shown = crate::widgets::show_modal(ui.ctx(), "thử", |ui| {
                    ui.set_width(400.0);
                    super::show(ui, "Thuộc tính tài liệu");
                    ui.label("Nội dung");
                });
                *closed |= shown.should_close();
            },
            false,
        );
        h.run_steps(3);
        let (title, body) = (h.get_by_label("Thuộc tính tài liệu").rect(), h.get_by_label("Nội dung").rect());
        assert!(!*h.state() && body.top() > title.bottom(), "{title:?} over {body:?}");
        h.get_by_label("Close Window").click();
        h.run_steps(2);
        assert!(*h.state());
    }
}
