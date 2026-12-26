//! NexusOffice: the open chevron of the ribbon's lists, in place of the solid triangle, on the
//! lists of the dialogs and panes, so that every "opens a list" sign in the app is one shape.

use egui::style::WidgetVisuals;
use egui::{Rect, Shape, Stroke, Ui, vec2};

/// Paints the sign in the space the list keeps for it. Pass it to `ComboBox::icon`.
pub(crate) fn chevron(ui: &Ui, rect: Rect, visuals: &WidgetVisuals, _open: bool) {
    let c = rect.center();
    let points = vec![c + vec2(-3.5, -1.75), c + vec2(0.0, 1.75), c + vec2(3.5, -1.75)];
    ui.painter().add(Shape::line(points, Stroke::new(1.3, visuals.fg_stroke.color)));
}
