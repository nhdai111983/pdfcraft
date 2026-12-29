//! NexusOffice: the File (Tệp) page of the WPS layout ([`crate::nexus_wps`]), a light page that
//! replaces the document while it is open, as in Nexus Docs and Nexus Sheet. On the left the
//! pages (New, Open, Information, Export) and the actions (Save, Save As, Print, Close), drawn as in
//! every Nexus app (`nexus_file_page`); on the
//! right the chosen page. Every action is a registry command, so the page adds no behaviour of its
//! own. Escape, or the back arrow, returns to the document.

use egui::{Align2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::nexus_file_page as file_page;
use crate::nexus_wps::tx;
use crate::theme::{self, Tokens};
use crate::{PdfCraftApp, icons};

/// The pages of the File page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The document: where it is, its pages and size, its security.
    Info,
    /// New PDFs: blank, from a file, from images, from the clipboard, Combine.
    New,
    /// Open: Browse… and the recent files.
    Open,
    /// Export to Word, PowerPoint, images, text, HTML, RTF.
    Export,
}

fn look(t: &Tokens) -> file_page::Look {
    file_page::Look {
        text: t.text,
        off: t.text_faint,
        selected: t.accent_soft,
        selected_text: t.accent_text,
        bar: t.accent,
        hover: t.hover,
        line: t.divider,
        link: t.accent_text,
        regular: theme::regular,
        bold: theme::semibold,
        rtl: false,
    }
}

/// A row of the side column.
#[derive(Clone, Copy)]
enum Item {
    /// A page: its icon and label.
    Page(Page, &'static str, &'static str),
    /// A command: its id, icon, label and full name (a dialog's ends in "…"), which screen readers hear.
    Run(&'static str, &'static str, &'static str, &'static str),
    Line,
    /// The rows after this one stand at the column's foot.
    Foot,
}

/// The side column, in the order of every Nexus app.
const ITEMS: [Item; 12] = [
    Item::Page(Page::New, "file-plus-2", "New"),
    Item::Page(Page::Open, "folder-open", "Open"),
    Item::Line,
    Item::Page(Page::Info, "info", "Information"),
    Item::Run("file.save", "save", "Save", "Save"),
    Item::Run("file.save_as", "save", "Save As", "Save as…"),
    Item::Run("print.dialog", "printer", "Print", "Print…"),
    Item::Page(Page::Export, "file-output", "Export"),
    Item::Run("file.close", "x", "Close", "Close file"),
    Item::Foot,
    Item::Run("app.preferences", "settings", "Preferences", "Preferences…"),
    Item::Run("help.about", "info", "About", "About Nexus PDF"),
];

/// Draws the File page in the window's remaining space.
pub fn show(app: &mut PdfCraftApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) && !app.modal_open() {
        app.backstage = None;
        return;
    }
    let Some(page) = app.backstage else { return };
    let mut run: Option<&'static str> = None;
    let mut go = None;
    egui::Panel::left("wps_backstage_nav")
        .resizable(false)
        .exact_size(file_page::NAV_W)
        .frame(
            egui::Frame::NONE
                .fill(if t.dark() { t.titlebar } else { t.chrome.lerp_to_gamma(t.titlebar, 0.5) })
                .inner_margin(egui::Margin { left: 0, right: 0, top: 12, bottom: 12 })
                .stroke(Stroke::new(1.0, t.divider)),
        )
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if file_page::back_row(ui, &look(&t), tx("Back")).clicked() {
                go = Some(None);
            }
            ui.add_space(8.0);
            egui::ScrollArea::vertical().id_salt("wps_backstage_rows").auto_shrink([false, false]).show(ui, |ui| {
                let (room, from) = (ui.available_height(), ui.cursor().top());
                let has_doc = app.active.is_some();
                for item in ITEMS {
                    match item {
                        Item::Line => file_page::nav_line(ui, &look(&t)),
                        Item::Foot => {
                            let used = ui.cursor().top() - from + 2.0 * file_page::ROW_H;
                            ui.add_space((room - used).max(8.0));
                        }
                        Item::Page(p, icon, label) => {
                            let shown = has_doc || matches!(p, Page::New | Page::Open);
                            if shown && nav_item(ui, &t, icon, (label, label), page == p, true) {
                                go = Some(Some(p));
                            }
                        }
                        Item::Run(id, icon, label, name) => {
                            let enabled = pdfcraft_engine::commands::command(id).is_some_and(|s| app.command_enabled(s));
                            if nav_item(ui, &t, icon, (label, name), false, enabled) {
                                run = Some(id);
                            }
                        }
                    }
                }
            });
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(t.card).inner_margin(egui::Margin {
            left: file_page::PAGE_X as i8,
            right: file_page::PAGE_X as i8,
            top: file_page::PAGE_TOP as i8,
            bottom: 20,
        }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match page {
                Page::Info => info_page(app, ui, &t, &mut run),
                Page::New => new_page(ui, &t, &mut run),
                Page::Open => open_page(app, ui, &t, &mut run),
                Page::Export => export_page(ui, &t, &mut run),
            });
        });
    if let Some(next) = go {
        app.backstage = next;
    }
    if let Some(id) = run {
        app.backstage = None;
        app.execute(id);
    }
}

/// A row of the side column: `label` is what it shows, `name` what a screen reader says. True when
/// it was used.
fn nav_item(ui: &mut Ui, t: &Tokens, icon: &str, (label, name): (&str, &str), selected: bool, enabled: bool) -> bool {
    let row = file_page::Row { label: tx(label), selected, enabled };
    let resp = file_page::nav_row(ui, &look(t), &row, |ui, r, ink| icons::paint(ui, r, icon, r.width(), ink));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, tx(name)));
    resp.clicked()
}

fn heading(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.label(egui::RichText::new(text).font(theme::semibold(24.0)).color(t.text));
    ui.add_space(16.0);
}

/// A large button with an icon and two lines (what it does, a short explanation).
fn card(ui: &mut Ui, t: &Tokens, icon: &str, title: &str, detail: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(260.0, 64.0), Sense::click());
    ui.painter().rect(r, 8.0, if resp.hovered() { t.hover } else { t.chrome }, Stroke::new(1.0, t.divider), egui::StrokeKind::Inside);
    icons::paint(ui, Rect::from_center_size(pos2(r.min.x + 26.0, r.center().y), vec2(22.0, 22.0)), icon, 22.0, t.accent_text);
    ui.painter().text(pos2(r.min.x + 50.0, r.min.y + 22.0), Align2::LEFT_CENTER, title, theme::semibold(13.0), t.text);
    // QC-PDF-11: a detail too long for the card ends in "…" (the whole of it on hover), never
    // cut off mid-letter.
    let mut job = egui::text::LayoutJob::simple_singleline(detail.to_owned(), theme::regular(11.5), t.text_muted);
    job.wrap = egui::text::TextWrapping { max_width: r.width() - 58.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = ui.painter().layout_job(job);
    let elided = galley.elided;
    let at = pos2(r.min.x + 50.0, r.min.y + 43.0 - galley.size().y / 2.0);
    ui.painter().with_clip_rect(r.shrink(4.0)).galley(at, galley, t.text_muted);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let resp = if elided { resp.on_hover_text(detail) } else { resp };
    resp.clicked()
}

fn cards(ui: &mut Ui, t: &Tokens, run: &mut Option<&'static str>, list: &[(&'static str, &str, &str, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for (id, icon, title, detail) in list {
            if card(ui, t, icon, tx(title), tx(detail)) {
                *run = Some(id);
            }
        }
    });
}

fn info_page(app: &mut PdfCraftApp, ui: &mut Ui, t: &Tokens, run: &mut Option<&'static str>) {
    heading(ui, t, tx("Information"));
    let Some((_, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    ui.label(egui::RichText::new(&doc.name).font(theme::semibold(16.0)).color(t.text));
    ui.add_space(10.0);
    let location = doc.path.clone().unwrap_or_else(|| tx("Not saved yet").to_owned());
    let size = doc.bytes.len();
    let size =
        if size >= 1024 * 1024 { format!("{:.1} MB", size as f64 / (1024.0 * 1024.0)) } else { format!("{:.0} KB", (size as f64 / 1024.0).ceil()) };
    let security = match &doc.read_only_reason {
        Some(why) => crate::nexus_errors::say_error_sentence(why),
        None if doc.password.is_some() => tx("Password-protected").to_owned(),
        None => tx("No restrictions").to_owned(),
    };
    egui::Grid::new("wps_backstage_info").num_columns(2).spacing(vec2(24.0, 8.0)).show(ui, |ui| {
        for (k, v) in [("Location", location), ("Pages", doc.info.pages.len().to_string()), ("File size", size), ("Security", security)] {
            ui.label(egui::RichText::new(tx(k)).color(t.text_muted));
            ui.label(egui::RichText::new(v).color(t.text));
            ui.end_row();
        }
    });
    ui.add_space(22.0);
    cards(
        ui,
        t,
        run,
        &[
            ("file.properties", "info", "Document properties…", "Title, author, fonts, initial view"),
            ("protect.password", "lock", "Protect using password…", "Ask for a password to open or change it"),
            ("optimize.reduce", "gauge", "Reduce file size…", "Make the file smaller to send"),
            ("file.revert", "rotate-ccw", "Revert", "Go back to the last saved version"),
        ],
    );
}

fn new_page(ui: &mut Ui, t: &Tokens, run: &mut Option<&'static str>) {
    heading(ui, t, tx("New"));
    cards(
        ui,
        t,
        run,
        &[
            ("create.blank", "file-plus-2", "Blank PDF", "One empty page, in a new tab"),
            ("create.file", "file-input", "From a file…", "A picture or a text file as a PDF"),
            ("create.images", "image-plus", "From images…", "Several pictures, a page each"),
            ("create.clipboard", "clipboard-paste", "From the clipboard", "What you copied, as a PDF"),
            ("page.combine", "files", "Combine files…", "Several files into one PDF"),
        ],
    );
}

fn open_page(app: &mut PdfCraftApp, ui: &mut Ui, t: &Tokens, run: &mut Option<&'static str>) {
    heading(ui, t, tx("Open"));
    cards(ui, t, run, &[("file.open", "folder-open", "Browse…", "Choose a PDF on this computer")]);
    ui.add_space(20.0);
    ui.label(egui::RichText::new(tx("Recent files")).font(theme::semibold(14.0)).color(t.text));
    ui.add_space(6.0);
    if app.recent.is_empty() {
        ui.label(egui::RichText::new(tx("No recent files")).color(t.text_muted));
        return;
    }
    let mut open = None;
    for r in app.recent.iter().take(12) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(720.0), 40.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 6.0, t.hover);
        }
        icons::paint(ui, Rect::from_center_size(pos2(rect.min.x + 18.0, rect.center().y), vec2(18.0, 18.0)), "file-text", 18.0, theme::APP_COLOR);
        let name = r.name.clone();
        ui.painter().text(pos2(rect.min.x + 38.0, rect.min.y + 13.0), Align2::LEFT_CENTER, &name, theme::medium(13.0), t.text);
        ui.painter().with_clip_rect(rect).text(
            pos2(rect.min.x + 38.0, rect.min.y + 29.0),
            Align2::LEFT_CENTER,
            &r.path,
            theme::regular(11.0),
            t.text_muted,
        );
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &r.name));
        if resp.clicked() {
            open = Some(r.path.clone());
        }
    }
    if let Some(path) = open {
        app.backstage = None;
        app.open_recent(&path);
    }
}

fn export_page(ui: &mut Ui, t: &Tokens, run: &mut Option<&'static str>) {
    heading(ui, t, tx("Export"));
    cards(
        ui,
        t,
        run,
        &[
            ("export.docx", "file-text", "Word document…", "Edit the text in Nexus Docs or Word"),
            ("export.xlsx", "grid-3x3", "Spreadsheet (.xlsx)…", "A worksheet for each page, tables as cells"),
            ("export.pptx", "presentation", "PowerPoint presentation…", "A slide for each page"),
            ("export.image", "image", "Images…", "A PNG or JPEG for each page"),
            ("export.text", "type", "Plain text…", "Only the words"),
            ("export.html", "code-xml", "Web page…", "HTML to open in a browser"),
            ("export.rtf", "file-text", "Rich Text Format…", "RTF for older word processors"),
        ],
    );
}
