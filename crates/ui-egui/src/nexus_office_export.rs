//! NexusOffice: Export a PDF ▸ Word, Excel, PowerPoint, HTML or RTF when pages are scans: the
//! dialog that offers to recognize their text on the way, and the background run
//! ([`pdfcraft_engine::scan_export`]) on the shared progress card. The open document is not touched.
//! A document without scanned pages goes straight to the file picker, as before.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pdfcraft_engine::DocId;
use pdfcraft_engine::compare::{OfficeExport, OfficeFormat};
use pdfcraft_engine::ocr::{self, EngineChoice, OcrSettings};

use crate::theme::{self, Tokens};
use crate::{Dialog, PdfCraftApp, widgets};

/// Vietnamese with English words in it, as Tesseract reads it.
const VIETNAMESE_ENGLISH: &str = "vi+en";

/// The dialog's choices for one export.
pub struct OfficeExportDraft {
    doc: DocId,
    format: OfficeFormat,
    /// How many pages are scans without words.
    scans: usize,
    pub recognize: bool,
    /// The language to read them in; `None` until one is picked: it then follows Recognize text's.
    pub language: Option<String>,
}

/// Progress of a run: pages read, total, the export once finished (`None` in it when cancelled),
/// and a cancel request.
#[derive(Default)]
pub struct OfficeExportProgress {
    done: usize,
    total: usize,
    result: Option<Result<Option<OfficeExport>, String>>,
    cancel: bool,
}

pub struct OfficeExportRun {
    path: PathBuf,
    progress: Arc<Mutex<OfficeExportProgress>>,
}

fn title(format: OfficeFormat) -> &'static str {
    match format {
        OfficeFormat::Docx => tl!("Export to DOCX"),
        OfficeFormat::Xlsx => tl!("Export to XLSX"),
        OfficeFormat::Pptx => tl!("Export to PPTX"),
        OfficeFormat::Html | OfficeFormat::HtmlSimple => tl!("Export to HTML"),
        OfficeFormat::Rtf => tl!("Export to RTF"),
        OfficeFormat::Markdown => tl!("Export"),
    }
}

/// The languages scans can be read in now: Recognize text's, then Vietnamese with English when
/// Tesseract has both.
fn offered() -> Vec<(&'static str, &'static str)> {
    let mut out = ocr::languages_offered();
    if ocr::engine_for_language(VIETNAMESE_ENGLISH, None, &ocr::tool_languages_now()).is_ok() {
        out.push((VIETNAMESE_ENGLISH, "Vietnamese and English"));
    }
    out
}

/// The language to start with: the one picked for Recognize text, else Vietnamese with English
/// under a Vietnamese interface when that is `offered`, else what Recognize text would start with.
fn first_language(picked: Option<&str>, interface: &str, offered: &[(&'static str, &'static str)]) -> String {
    match picked {
        Some(language) => language.to_string(),
        None if interface.starts_with("vi") && offered.iter().any(|l| l.0 == VIETNAMESE_ENGLISH) => VIETNAMESE_ENGLISH.into(),
        None => crate::ocr_ui::default_language(interface, offered).into(),
    }
}

/// The dialog. Returns `(export, cancel)`, which of its buttons was clicked this frame.
pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp, t: &Tokens) -> (bool, bool) {
    let language = app.scan_language();
    let engine = ocr::usable_engine(&language, app.ocr_draft.engine, &ocr::tool_languages_now());
    let Some(d) = app.office_export.as_mut() else { return (false, true) };
    crate::nexus_title::show(ui, title(d.format));
    ui.add_space(8.0);
    egui::Frame::new().fill(t.hover).corner_radius(egui::CornerRadius::same(6)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let label =
            crate::i18n::trn(crate::i18n::current(), d.scans as u64, "Recognize text on {n} scanned page", "Recognize text on {n} scanned pages");
        let mut on = d.recognize && engine.is_some();
        if ui.add_enabled(engine.is_some(), widgets::checkbox(&mut on, label)).changed() {
            d.recognize = on;
        }
        ui.add_space(4.0);
        ui.add_enabled_ui(on, |ui| {
            widgets::form("office-export-settings").show(ui, |ui| {
                let label = ui.label(tl!("Document language"));
                let offered = offered();
                let name = offered.iter().find(|l| l.0 == language).map_or("English", |l| l.1);
                let combo = craft_ui::ComboBox::from_id_salt("office-export-language")
                    .icon(crate::nexus_combo::chevron)
                    .selected_text(tl!(name))
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for (code, name) in offered {
                            if ui.selectable_label(code == language, tl!(name)).clicked() {
                                d.language = Some(code.into());
                            }
                        }
                    });
                let _ = combo.response.labelled_by(label.id);
                ui.end_row();
            });
        });
        ui.add_space(4.0);
        let hint = match engine {
            Some(_) => {
                tl!("The words are exported as text you can edit. The open document is not changed; a page that can't be read is exported as before.")
            }
            None if ocr::engine_probe_running() => tl!("still checking whether the tesseract program can run; try again in a moment"),
            None => tl!("No engine on this computer reads this language."),
        };
        ui.label(egui::RichText::new(hint).small().color(t.text_muted));
    });
    crate::ocr_ui::keep_asking_while_probing(ui.ctx());
    ui.add_space(12.0);
    let (mut go, mut cancel) = (false, false);
    crate::nexus_button_row::show(ui, false, |ui| {
        go = widgets::pill_button(ui, tl!("Export"), true).clicked();
        cancel = widgets::pill_button(ui, tl!("Cancel"), false).clicked();
    });
    (go, cancel)
}

/// The report of an export that read scans: the one in the box, and one that waits for the box.
#[derive(Default)]
pub struct OfficeExportReport {
    waiting: Option<Vec<String>>,
    shown: Vec<String>,
    /// Whether any page's text was recognized.
    read: bool,
}

/// What an export that read scans says when it is done, a sentence each: how many pages were read and
/// that they need checking first, then what was not read, and where the file is.
pub(crate) fn report(path: &str, export: &OfficeExport) -> Vec<String> {
    let mut out = Vec::new();
    if !export.recognized_pages.is_empty() {
        out.push(crate::i18n::trn(
            crate::i18n::current(),
            export.recognized_pages.len() as u64,
            "Text was recognized on {n} scanned page. Check it, the numbers above all.",
            "Text was recognized on {n} scanned pages. Check them, the numbers above all.",
        ));
    }
    let list = |pages: &[usize]| crate::combine_ui::range_of(pages, 0);
    if !export.unread_pages.is_empty() {
        let pages: Vec<usize> = export.unread_pages.iter().map(|p| p.0).collect();
        out.push(crate::i18n::fmt(tl!("No text could be recognized on pages {pages}: their words are missing."), &[("pages", &list(&pages))]));
    }
    if !export.tables_as_text.is_empty() {
        out.push(crate::i18n::fmt(tl!("Tables on pages {pages} were exported as paragraphs."), &[("pages", &list(&export.tables_as_text))]));
    }
    out.push(crate::i18n::fmt(tl!("Exported to {path}"), &[("path", path)]));
    out
}

/// The box that says it, until the person closes it: a misread price is easily missed. Returns
/// whether it was closed.
pub(crate) fn report_body(ui: &mut egui::Ui, app: &PdfCraftApp, t: &Tokens) -> bool {
    let title = if app.office_export_report.read { tl!("Check the recognized text") } else { tl!("No text was recognized") };
    crate::nexus_title::show(ui, title);
    ui.add_space(8.0);
    for (i, said) in app.office_export_report.shown.iter().enumerate() {
        let text = egui::RichText::new(said);
        ui.add(egui::Label::new(if i == 0 { text.color(t.text) } else { text.color(t.text_muted) }).wrap());
        ui.add_space(4.0);
    }
    ui.add_space(8.0);
    crate::nexus_button_row::show(ui, false, |ui| widgets::pill_button(ui, tl!("OK"), true).clicked())
}

impl PdfCraftApp {
    /// The language the scans of the export being set up are read in.
    fn scan_language(&self) -> String {
        if let Some(picked) = self.office_export.as_ref().and_then(|d| d.language.clone()) {
            return picked;
        }
        let interface = crate::i18n::Lang::from_pref(&self.language).code().to_string();
        first_language((!self.ocr_draft.language_auto).then_some(self.ocr_draft.language.as_str()), &interface, &offered())
    }

    /// Ask about the scanned pages of `id` before exporting it, when it has any and an engine may
    /// read them. Whether it asked.
    pub(crate) fn ask_about_scans(&mut self, id: DocId, format: OfficeFormat) -> bool {
        // The web build's reader works in Web Workers, not inside an export.
        if cfg!(target_arch = "wasm32") {
            return false;
        }
        let scans = self.session.get(id).map_or(0, |d| d.scanned_pages().len());
        // Asking starts the probe the first time; until it answers, the dialog says so.
        let engine = scans > 0 && (ocr::engine_unavailable_reason(EngineChoice::Auto).is_none() || ocr::engine_probe_running());
        if !engine {
            return false;
        }
        self.office_export = Some(OfficeExportDraft { doc: id, format, scans, recognize: true, language: None });
        self.dialog = Some(Dialog::ExportOffice);
        true
    }

    /// The dialog's Export: read the scans on the way, or export as they are.
    pub(crate) fn finish_office_dialog(&mut self) {
        let language = self.scan_language();
        let engine = ocr::usable_engine(&language, self.ocr_draft.engine, &ocr::tool_languages_now());
        let Some(d) = self.office_export.take() else { return };
        match engine.filter(|_| d.recognize) {
            Some(engine) => {
                let settings = OcrSettings { engine, language, ..self.ocr_draft.settings() };
                #[cfg(not(target_arch = "wasm32"))]
                self.ask_office_path(d.doc, d.format, move |app, path| app.start_office_export(d.doc, d.format, settings, path));
                #[cfg(target_arch = "wasm32")]
                let _ = settings;
            }
            None => self.export_office_as_is(d.doc, d.format),
        }
    }

    /// Read the scans of `id` and write the export to `path`, in the background.
    #[cfg(not(target_arch = "wasm32"))]
    fn start_office_export(&mut self, id: DocId, format: OfficeFormat, settings: OcrSettings, path: PathBuf) {
        // One progress card for every background job.
        if self.office_export_run.is_some() || self.scan_clean_run.is_some() || self.optimize_run.is_some() {
            self.notify_tr("Wait for the job in progress to finish, then export again");
            return;
        }
        let Some(job) = self.session.office_job(id, format, settings.clone()) else { return };
        let progress = Arc::new(Mutex::new(OfficeExportProgress::default()));
        let p = progress.clone();
        let work = move || {
            let result = pdfcraft_engine::guard(|| {
                let recognizers = ocr::recognizers(&settings)?;
                job.run(&recognizers, |done, total| {
                    let Ok(mut s) = p.lock() else { return false };
                    (s.done, s.total) = (done, total);
                    !s.cancel
                })
            })
            .unwrap_or_else(Err);
            if let Ok(mut s) = p.lock() {
                s.result = Some(result);
            }
        };
        if self.run_inline {
            work();
        } else if let Err(e) = std::thread::Builder::new().name("pdfcraft-office-export".into()).spawn(work) {
            // No worker: say so instead of waiting for a result that never comes.
            self.notify_error(e);
            return;
        }
        self.office_export_run = Some(OfficeExportRun { path, progress });
        self.poll_office_export();
    }

    /// Stop a running export (no file is written).
    pub fn cancel_office_export(&mut self) {
        if let Some(r) = &self.office_export_run
            && let Ok(mut s) = r.progress.lock()
        {
            s.cancel = true;
        }
    }

    /// Show progress; write the file once the worker is done.
    pub(crate) fn poll_office_export(&mut self) {
        self.show_office_report();
        let Some(run) = self.office_export_run.as_ref() else { return };
        let (path, progress) = (run.path.clone(), run.progress.clone());
        let Ok(mut s) = progress.lock() else {
            // The worker panicked while holding the lock: it will never report back.
            (self.office_export_run, self.progress_notice) = (None, None);
            self.notify_tr("Couldn't export the document");
            return;
        };
        let Some(result) = s.result.take() else {
            let (cancelling, done, total) = (s.cancel, s.done, s.total);
            drop(s);
            let label = if cancelling {
                tl!("Cancelling…").to_string()
            } else {
                crate::i18n::fmt(
                    tl!("Recognizing text… page {d} of {t}"),
                    &[("d", &(done + 1).min(total.max(1)).to_string()), ("t", &total.max(1).to_string())],
                )
            };
            let fraction = if total == 0 { 0.0 } else { done.min(total) as f32 / total as f32 };
            self.progress_notice = Some(widgets::ProgressNotice { label, fraction, cancellable: !cancelling });
            if let Some(ctx) = &self.ctx {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            return;
        };
        let cancelled = s.cancel;
        drop(s);
        (self.office_export_run, self.progress_notice) = (None, None);
        match result {
            Ok(Some(export)) if !cancelled => self.write_office_export(&path, &export),
            Ok(_) => self.notify_tr("The export was cancelled; no file was written"),
            Err(e) => self.notify_error(e),
        }
    }

    /// Open the box with a finished export's report, once no other dialog is open.
    fn show_office_report(&mut self) {
        if self.dialog.is_none()
            && let Some(said) = self.office_export_report.waiting.take()
        {
            self.office_export_report.shown = said;
            self.dialog = Some(Dialog::ExportReport);
        }
    }

    fn write_office_export(&mut self, path: &Path, export: &OfficeExport) {
        let shown = path.display().to_string();
        match crate::editing::write_atomically(&path.to_string_lossy(), &export.bytes) {
            Ok(()) => {
                self.office_export_report.waiting = Some(report(&shown, export));
                self.office_export_report.read = !export.recognized_pages.is_empty();
                self.show_office_report();
            }
            Err(e) => self.notify_fmt("Couldn't write {name}: {e}", &[("name", &shown), ("e", &e.to_string())]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vietnamese_interface_reads_vietnamese_and_english_unless_a_language_was_picked() {
        let both = [("en", "English"), ("vi", "Vietnamese"), (VIETNAMESE_ENGLISH, "Vietnamese and English")];
        assert_eq!(first_language(None, "vi", &both), "vi+en");
        assert_eq!(first_language(None, "vi", &both[..2]), "vi", "Tesseract without English data");
        assert_eq!(first_language(None, "vi", &both[..1]), "en");
        assert_eq!(first_language(None, "en", &both), "en");
        assert_eq!(first_language(Some("fr"), "vi", &both), "fr");
    }

    /// The app with a one-page document open, an export of it to `name` running, and what it shares.
    fn exporting(name: &str) -> (PdfCraftApp, PathBuf, Arc<Mutex<OfficeExportProgress>>) {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("notes.txt", None, b"hello".to_vec()).unwrap();
        let path = std::env::temp_dir().join(format!("pdfcraft-office-export-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let progress = Arc::new(Mutex::new(OfficeExportProgress { done: 1, total: 4, ..Default::default() }));
        app.office_export_run = Some(OfficeExportRun { path: path.clone(), progress: progress.clone() });
        app.poll_office_export();
        (app, path, progress)
    }

    #[test]
    fn an_export_reading_scans_shows_its_pages_and_writes_the_file_when_done() {
        let (mut app, path, progress) = exporting("done.docx");
        let shown = app.progress_notice.clone().unwrap();
        assert!(shown.label.contains("page 2 of 4") && shown.cancellable, "{}", shown.label);
        assert!(!path.exists());
        progress.lock().unwrap().result = Some(Ok(Some(OfficeExport { bytes: b"words".to_vec(), ..Default::default() })));
        app.poll_office_export();
        assert_eq!(std::fs::read(&path).unwrap(), b"words");
        assert!(app.office_export_run.is_none() && app.progress_notice.is_none());
        assert_eq!(app.dialog, Some(Dialog::ExportReport), "the report stays until it is closed");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn the_report_waits_for_the_dialog_that_is_open_and_comes_once() {
        let (mut app, path, progress) = exporting("waits.docx");
        app.dialog = Some(Dialog::About);
        progress.lock().unwrap().result = Some(Ok(Some(OfficeExport { recognized_pages: vec![0], ..Default::default() })));
        app.poll_office_export();
        assert_eq!(app.dialog, Some(Dialog::About));
        app.dialog = None;
        app.poll_office_export();
        assert_eq!(app.dialog, Some(Dialog::ExportReport));
        assert!(app.office_export_report.shown[0].contains("the numbers"), "{:?}", app.office_export_report.shown);
        app.dialog = None;
        app.poll_office_export();
        assert_eq!(app.dialog, None);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_cancelled_export_writes_no_file_even_when_it_had_just_finished() {
        for result in [None, Some(OfficeExport { bytes: b"words".to_vec(), ..Default::default() })] {
            let (mut app, path, progress) = exporting("cancelled.docx");
            app.cancel_office_export();
            app.poll_office_export();
            assert!(!app.progress_notice.as_ref().unwrap().cancellable);
            progress.lock().unwrap().result = Some(Ok(result));
            app.poll_office_export();
            assert!(!path.exists() && app.office_export_run.is_none() && app.progress_notice.is_none());
        }
    }

    #[test]
    fn the_report_names_the_pages_that_were_not_read_and_the_tables_that_are_text() {
        let export = OfficeExport {
            recognized_pages: vec![0, 1],
            unread_pages: vec![(3, "no text was found".into())],
            tables_as_text: vec![1],
            ..Default::default()
        };
        let said = report("a.docx", &export).join("\n");
        for want in ["a.docx", "on 2 scanned pages", "pages 4:", "pages 2 "] {
            assert!(said.contains(want), "{want:?} in {said}");
        }
    }
}
