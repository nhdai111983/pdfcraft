//! The ArtCraft mark and wordmarks, drawn from the SVGs in `docs/brand/` exactly as shipped (AGENTS.md §1.2: the
//! logos are used unmodified). The pictures come from the framework's SVG source, which bounds the decode and draws
//! nothing for bytes it cannot read.

use craft::ui::contract::Show as _;
use craft::ui::display::{Picture, PictureSize};

/// NexusOffice: the Nexus PDF mark (`nexus/assets/nexus-pdf.svg`, SonnyTech's own drawing), where upstream drew
/// the ArtCraft mark: the ArtCraft logos are upstream's trademarks and Nexus PDF doesn't show them.
const MARK: &[u8] = include_bytes!("../../../nexus/assets/nexus-pdf.svg");

/// The square Nexus PDF mark at `size`.
pub(crate) fn mark(ui: &mut egui::Ui, size: PictureSize) {
    let _ = Picture::svg(pdfcraft_engine::nexus::APP_NAME.to_string(), MARK).extent(size).show(ui);
}
