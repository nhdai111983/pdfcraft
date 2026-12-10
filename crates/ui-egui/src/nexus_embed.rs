//! NexusOffice: the app in a tab of a host window (the NexusOffice window), sharing that window's
//! egui context, and its one framework runtime, with the other apps' tabs.
//!
//! The host installs the runtime once on its context (`craft::ui::shell::embed::install`), runs the
//! window's close path itself, and each frame hands the tab in front the three hooks the desktop
//! window runs: [`PdfCraftApp::before_input`] (the runtime's fired commands, and this app's root
//! values, commands and `Host` for the coming passes), [`PdfCraftApp::frame_logic`] and
//! [`PdfCraftApp::frame_ui`]. A tab coming forward calls [`PdfCraftApp::reactivate`] first.

use crate::PdfCraftApp;

impl PdfCraftApp {
    /// Embeds the app in a host window's tab. Every app in the process numbers its documents in a
    /// range of its own (each has its own session), so interface state keyed by a document's id
    /// (scroll positions, comment composers, form fields) never passes from one tab to another.
    pub fn embed(&mut self) {
        static APPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        self.in_host_tab = true;
        let n = APPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed).saturating_add(1);
        if let Err(e) = self.session.reserve_ids_from(n.saturating_mul(1 << 32)) {
            log::warn!("{e}");
        }
    }

    /// Whether the app is in a host window's tab ([`Self::embed`]).
    pub fn is_embedded(&self) -> bool {
        self.in_host_tab
    }

    /// Before each frame the tab is in front (the host's `raw_input_hook`): runs the commands the
    /// runtime fired for this app and gives the coming passes this app's root values, command
    /// states and `Host`.
    pub fn before_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.prepare_raw_input(ctx, raw);
    }

    /// The frame's work before drawing, under the same last-resort guard as the desktop window's.
    /// Embedded, closing the window is the host's: it asks each tab about its unsaved work.
    pub fn frame_logic(&mut self, ctx: &egui::Context) {
        self.begin_logic();
        self.guarded_frame(ctx, |app| app.logic_unguarded(ctx));
        if !self.in_host_tab {
            self.run_close_path(ctx);
        }
    }

    /// Draws the app in `ui` (the host's tab body), under the same guard as [`Self::frame_logic`].
    pub fn frame_ui(&mut self, ui: &mut egui::Ui) {
        self.begin_ui();
        if self.in_host_tab && !own_fonts_installed(ui.ctx()) {
            // Another tab's app installed a font set without this app's families: install ours
            // again and draw from the next pass, never with families egui no longer has.
            self.reactivate(ui.ctx());
            ui.ctx().request_repaint();
            self.end_ui();
            return;
        }
        let ctx = ui.ctx().clone();
        self.guarded_frame(&ctx, |app| app.ui_unguarded(ui));
        self.end_ui();
    }

    /// The tab came forward in the host window: installs this app's interface fonts again when
    /// another tab's app replaced them (rebuilding the font atlas costs a frame).
    pub fn reactivate(&mut self, ctx: &egui::Context) {
        if !own_fonts_installed(ctx) {
            let lang = crate::i18n::Lang::from_pref(&self.language);
            crate::i18n::set_current(lang);
            crate::fonts::ui_fonts(lang).install(ctx);
        }
        ctx.request_repaint();
    }
}

/// Whether the window's fonts have this app's interface faces (another app's set may not).
fn own_fonts_installed(ctx: &egui::Context) -> bool {
    ctx.fonts(|f| crate::fonts::APP_FACES.iter().all(|name| f.definitions().font_data.contains_key(*name)))
}
