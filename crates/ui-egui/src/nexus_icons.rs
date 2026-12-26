//! Icons in two colours, the look every NexusOffice app shares (DESIGN_SYSTEM.md §4): line work in
//! the text's ink, one part in the app's colour. The drawings are upstream's Lucide set.

use std::sync::OnceLock;

use egui::{Color32, Rect, Vec2};

use crate::icon_data::ICONS;
use crate::icons;

/// The last stroke of each icon alone, for [`paint`].
fn last_strokes() -> &'static std::collections::HashMap<&'static str, std::sync::Arc<[u8]>> {
    static MAP: OnceLock<std::collections::HashMap<&'static str, std::sync::Arc<[u8]>>> = OnceLock::new();
    MAP.get_or_init(|| {
        ICONS.iter().filter_map(|(name, svg)| Some((*name, last_stroke(&String::from_utf8_lossy(svg))?.into_bytes().into()))).collect()
    })
}

/// `svg` with its last drawn element only, in white, or `None` when it has just one (the icon has
/// no part to set apart).
fn last_stroke(svg: &str) -> Option<String> {
    let open = svg.find("<svg")?;
    let start = open + svg.get(open..)?.find('>')? + 1;
    let end = svg.rfind("</svg>")?;
    let parts: Vec<&str> = svg.get(start..end)?.split_inclusive("/>").filter(|p| p.contains('<')).collect();
    let (last, rest) = parts.split_last()?;
    if rest.is_empty() {
        return None;
    }
    let one = format!("{}{last}</svg>", svg.get(..start)?);
    Some(one.replace("currentColor", "#ffffff").replace("stroke-width=\"2\"", "stroke-width=\"1.75\""))
}

/// [`icons::paint`] in two colours, the look of every NexusOffice app's icons: line work in `ink`, the
/// icon's last stroke in `accent`.
pub(crate) fn paint(ui: &egui::Ui, rect: Rect, name: &str, size: f32, ink: Color32, accent: Color32) {
    icons::paint(ui, rect, name, size, ink);
    if let Some(svg) = last_strokes().get(name) {
        let source =
            egui::ImageSource::Bytes { uri: format!("bytes://icons-accent/{name}.svg").into(), bytes: egui::load::Bytes::Shared(svg.clone()) };
        egui::Image::new(source)
            .fit_to_exact_size(Vec2::splat(size))
            .tint(accent)
            .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(size)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part drawn in the accent is a drawing of its own (one element inside the icon's `<svg>`),
    /// so it can be laid over the whole icon; most of the set has one.
    #[test]
    fn the_accent_part_is_one_element_of_the_icon() {
        let parts = last_strokes();
        assert!(parts.len() * 2 > ICONS.len(), "{} of {} icons have a second part", parts.len(), ICONS.len());
        for (name, svg) in parts {
            let svg = String::from_utf8_lossy(svg);
            assert_eq!(svg.matches("/>").count(), 1, "{name}: {svg}");
            assert!(svg.trim_end().ends_with("</svg>") && !svg.contains("currentColor"), "{name}: {svg}");
        }
    }
}
