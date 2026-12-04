//! Help ▸ About: the framework's hosted About dialog over the app's info and the baked credits.

use craft::behavior::IconId;
use craft::ui::patterns::form_dialogs::{AboutImage, AboutInfo, AboutLink, AboutTab, HostedAbout};

use crate::PdfCraftApp;

/// NexusOffice: Nexus PDF's own mark; the ArtCraft attribution is text only (no logo).
const MARK: &[u8] = include_bytes!("../../../../nexus/assets/nexus-pdf.svg");

/// What the About tab shows: Nexus PDF's name, blurb, version and attribution, and its links.
fn info() -> AboutInfo {
    use pdfcraft_engine::nexus::{ABOUT_SUITE, APP_NAME, ATTRIBUTION, COPYRIGHT, UPSTREAM_COPYRIGHT};
    let blurb =
        format!("{}\n{}\n{}", tl!("A clean-room, open-source PDF application written in Rust. MIT OR Apache-2.0."), ABOUT_SUITE.0, ATTRIBUTION.0);
    let info = AboutInfo::new(APP_NAME, blurb, pdfcraft_engine::build_info::version())
        .mark(AboutImage::svg(APP_NAME, MARK))
        .built_with(format!("{COPYRIGHT} · {UPSTREAM_COPYRIGHT}"));
    info.links(pdfcraft_engine::links::LINKS.iter().map(|l| AboutLink::new(tl!(l.label).to_string(), l.url).icon(IconId::new(l.icon))))
}

impl PdfCraftApp {
    /// Opens the About window on `tab` (Help ▸ About, `help.about`).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        crate::dialogs::host::open(self, HostedAbout::new(info(), crate::credits_data::credits()).tab(tab));
    }

    /// Opens the link the user activated in the About window, the way the `help.*` link commands do.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let Some(url) = self.dialogs.get_mut::<HostedAbout>().and_then(HostedAbout::take_link) else {
            return;
        };
        self.open_url(&url);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn about_community_links_keep_their_icons_and_destinations() {
        let info = super::info();
        assert_eq!(info.links.len(), pdfcraft_engine::links::LINKS.len());
        for (shown, expected) in info.links.iter().zip(pdfcraft_engine::links::LINKS) {
            assert_eq!(shown.url, expected.url);
            assert_eq!(shown.icon, Some(craft::behavior::IconId::new(expected.icon)));
        }
    }
}
