//! NexusOffice: the zoom slider of the status bar, the same in every app: a thin grey rail and a
//! small handle with a clear outline, white under the pointer. egui sizes a slider's handle by the row's control
//! height, which made it as tall as the bar, and paints the rail in the colour of an empty check
//! box, white on Nexus Docs' bar.

use egui::{Color32, Response, Slider, Stroke, Ui, vec2};

/// The rail's length.
pub(crate) const RAIL: f32 = 110.0;
/// The room the slider takes in the row; the handle's radius is two fifths of it.
const HEIGHT: f32 = 16.0;

/// Adds `slider` (without its number) in the shared look.
pub(crate) fn slider(ui: &mut Ui, slider: Slider<'_>) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = RAIL;
        ui.spacing_mut().slider_rail_height = 3.0;
        ui.spacing_mut().interact_size.y = HEIGHT;
        let dark = ui.visuals().dark_mode;
        let (rail, handle, rim, strong) =
            if dark { (0x47_55_69, 0xE2_E8_F0, 0x94_A3_B8, 0xF8_FA_FC) } else { (0xCB_D5_E1, 0xFF_FF_FF, 0x64_74_8B, 0x33_41_55) };
        let color = |rgb: u32| {
            let [_, r, g, b] = rgb.to_be_bytes();
            Color32::from_rgb(r, g, b)
        };
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.bg_fill = color(rail);
        for (state, line) in [(&mut w.inactive, rim), (&mut w.hovered, strong), (&mut w.active, strong)] {
            state.fg_stroke = Stroke::new(1.3, color(line));
            state.expansion = 0.0;
        }
        w.hovered.bg_fill = color(handle);
        w.active.bg_fill = color(handle);
        // Round in every tab: the window keeps the last editor's handle shape.
        ui.add_sized(vec2(RAIL, HEIGHT), slider.handle_shape(egui::style::HandleShape::Circle))
    })
    .inner
}
