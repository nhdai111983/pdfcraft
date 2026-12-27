//! NexusOffice: Pages ▸ Change page size… and Pages ▸ Cut white margins….
//!
//! Margins are looked for on a thread, since every page has to be drawn; the window waits with a
//! Cancel button and the pages change in one step.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use pdfcraft_engine::Edit;
use pdfcraft_engine::nexus_page_size::{Look, PAPERS, PageSize, cut_margins, paper};

use crate::dialogs::pageboxes::Range;
use crate::{Dialog, PdfCraftApp, widgets};

const FIELD: f32 = 200.0;
/// White left round the text when nothing else is asked for: 5 mm.
const KEEP: f64 = 5.0 / 25.4 * 72.0;

/// Pages being looked at; dropping it stops the thread before the next page.
struct Job {
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Option<Edit>, String>>,
    /// The document as it was: a change meanwhile makes what was found useless.
    bytes: Arc<Vec<u8>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(crate) struct Draft {
    /// An entry of [`PAPERS`]; `None` is a size of one's own.
    paper: Option<&'static str>,
    own: [f64; 2],
    fit: bool,
    keep: f64,
    range: Range,
    job: Option<Job>,
}

impl Default for Draft {
    fn default() -> Self {
        Draft { paper: Some("A4"), own: [595.28, 841.89], fit: true, keep: KEEP, range: Range::All, job: None }
    }
}

impl Draft {
    fn size(&self) -> PageSize {
        let named = self.paper.and_then(paper);
        let (width, height) = named.unwrap_or((self.own[0], self.own[1]));
        // A size of one's own is taken as typed.
        PageSize { width, height, fit: self.fit, turn: named.is_some() }
    }

    fn pages(&self, current: usize, count: usize) -> Vec<usize> {
        match self.range {
            Range::All => (0..count).collect(),
            Range::Current => vec![current.min(count.saturating_sub(1))],
            Range::Pages(a, b) => (a.max(1) - 1..b.min(count)).collect(),
        }
    }
}

impl PdfCraftApp {
    pub(crate) fn open_page_size(&mut self, margins: bool) {
        self.page_size.job = None;
        self.page_size.range = Range::All;
        self.dialog = Some(Dialog::PageSize(margins));
    }
}

/// One of `Range`'s choices per row, as in Set Page Boxes.
fn pages_rows(ui: &mut egui::Ui, range: &mut Range, current: usize, count: usize) {
    ui.label(tl!("Pages"));
    widgets::radio_value(ui, range, Range::All, tl!("All"));
    ui.end_row();
    ui.label("");
    let here = crate::i18n::fmt(tl!("Current page ({n})"), &[("n", &(current + 1).to_string())]);
    widgets::radio_value(ui, range, Range::Current, here);
    ui.end_row();
    ui.label("");
    let (mut a, mut b) = match *range {
        Range::Pages(a, b) => (a, b),
        _ => (1, count),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.x = 64.0;
        let first = ui.add(widgets::radio(matches!(range, Range::Pages(..)), tl!("From")));
        if first.clicked() {
            *range = Range::Pages(a, b);
        }
        let from = ui.add(egui::DragValue::new(&mut a).range(1..=count)).labelled_by(first.id);
        let until = ui.label(tl!("to"));
        let to = ui.add(egui::DragValue::new(&mut b).range(1..=count)).labelled_by(until.id);
        if from.changed() || to.changed() {
            *range = Range::Pages(a.min(b), b.max(a));
        }
    });
    ui.end_row();
}

/// Draw the dialog and carry out OK; returns whether it is done.
pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp, margins: bool) -> bool {
    let Some((i, id)) = app.active_ids() else { return true };
    let current = app.views[i].current;
    let Some(doc) = app.session.get(id) else { return true };
    let count = doc.info.pages.len().max(1);
    let bytes = doc.bytes.clone();
    // What the thread found, once it has.
    if let Some(job) = &app.page_size.job {
        match job.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {}
            found => {
                let same = Arc::ptr_eq(&job.bytes, &bytes);
                app.page_size.job = None;
                match found {
                    Ok(Ok(Some(edit))) if same => {
                        app.apply_edit(edit);
                    }
                    Ok(Ok(None)) if same => app.notify_tr("There are no white margins to cut"),
                    Ok(Err(e)) => app.notify(crate::nexus_errors::say_once(&e)),
                    _ => app.notify_tr("The document changed meanwhile; try again"),
                }
                return true;
            }
        }
    }
    let unit = crate::nexus_vi::units(app.units);
    let d = &mut app.page_size;
    crate::nexus_title::show(ui, if margins { tl!("Cut White Margins") } else { tl!("Change Page Size") });
    ui.add_space(8.0);
    let length = |ui: &mut egui::Ui, label: &str, points: &mut f64, most: f64| {
        let l = ui.label(label);
        let mut v = *points * unit.per_point();
        let field = egui::DragValue::new(&mut v)
            .speed(unit.speed())
            .range(0.0..=most * unit.per_point())
            .max_decimals(2)
            .suffix(format!(" {}", unit.label()));
        if ui.add(crate::nexus_vi::drag(field)).labelled_by(l.id).changed() {
            *points = v / unit.per_point();
        }
        ui.end_row();
    };
    let busy = d.job.is_some();
    ui.add_enabled_ui(!busy, |ui| {
        widgets::form("nexus-page-size").show(ui, |ui| {
            ui.spacing_mut().interact_size.x = FIELD;
            if margins {
                length(ui, tl!("White to leave"), &mut d.keep, 720.0);
            } else {
                let l = ui.label(tl!("Paper"));
                let shown = d.paper.map_or(tl!("Custom size"), |p| p);
                craft_ui::ComboBox::from_id_salt("nexus-page-size-paper")
                    .icon(crate::nexus_combo::chevron)
                    .width(FIELD)
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (name, ..) in PAPERS {
                            ui.selectable_value(&mut d.paper, Some(name), name);
                        }
                        ui.selectable_value(&mut d.paper, None, tl!("Custom size"));
                    })
                    .response
                    .labelled_by(l.id);
                ui.end_row();
                if d.paper.is_none() {
                    length(ui, tl!("Width"), &mut d.own[0], 14_400.0);
                    length(ui, tl!("Height"), &mut d.own[1], 14_400.0);
                }
                ui.label("");
                ui.add(widgets::checkbox(&mut d.fit, tl!("Scale the content to fit")));
                ui.end_row();
            }
            pages_rows(ui, &mut d.range, current, count);
        });
    });
    ui.add_space(6.0);
    ui.scope(|ui| {
        ui.set_max_width(380.0);
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tl!("Looking at the pages…"));
            });
        } else if margins {
            ui.weak(tl!("Nothing is deleted: Set Page Boxes brings the margins back."));
        } else if d.paper.is_some() {
            ui.weak(tl!("Wide pages get the paper turned. Comments, links and form fields move along."));
        } else {
            ui.weak(tl!("Comments, links and form fields move along."));
        }
    });
    ui.add_space(12.0);
    let (mut ok, mut cancel) = (false, false);
    crate::nexus_button_row::show(ui, false, |ui| {
        if !busy {
            ok = widgets::pill_button(ui, tl!("OK"), true).clicked();
        }
        cancel = widgets::pill_button(ui, tl!("Cancel"), false).clicked();
    });
    if cancel {
        d.job = None;
        return true;
    }
    if busy {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        return false;
    }
    if !ok {
        return false;
    }
    let pages = d.pages(current, count);
    if !margins {
        let size = d.size();
        return app.apply_edit(Edit::ChangePageSize { pages, size });
    }
    let (keep, look) = (d.keep, app.session.get(id).map(Look::at));
    let Some(look) = look else { return true };
    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let told = stop.clone();
    let work = move || {
        let _ = tx.send(cut_margins(&look, &pages, keep, &|| !told.load(Ordering::Relaxed)));
    };
    if app.run_inline || cfg!(target_arch = "wasm32") {
        work();
    } else {
        std::thread::spawn(work);
    }
    app.page_size.job = Some(Job { stop, rx, bytes });
    ui.ctx().request_repaint();
    false
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    fn window(command: &str) -> Harness<'static, PdfCraftApp> {
        let bytes = pdfcraft_engine::Session::new().create_from_text("t", "Hồ sơ\u{c}Phụ lục").unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_| {
            let mut a = PdfCraftApp::new();
            a.wps = true;
            a.set_option("language", "vi").unwrap();
            a.open_bytes("t.pdf", None, bytes.to_vec()).unwrap();
            a
        });
        h.run_steps(4);
        assert!(h.state_mut().execute(command));
        h.run_steps(3);
        h
    }

    fn size(h: &Harness<'static, PdfCraftApp>, page: usize) -> (i32, i32) {
        let s = h.state();
        let p = &s.session.get(s.views[0].id).unwrap().info.pages[page];
        (p.width.round() as i32, p.height.round() as i32)
    }

    #[test]
    fn the_chosen_pages_go_on_the_chosen_paper() {
        let mut h = window("page.size");
        let before = size(&h, 1);
        h.state_mut().page_size.paper = Some("A3");
        h.state_mut().page_size.range = Range::Current;
        h.run_steps(2);
        h.get_by_label("Thu phóng nội dung cho vừa");
        h.get_by_label("OK").click();
        h.run_steps(4);
        assert_eq!(h.state().dialog, None);
        assert_eq!((size(&h, 0), size(&h, 1)), ((842, 1191), before));
    }

    #[test]
    fn a_size_nothing_fits_on_keeps_the_window_open() {
        let mut h = window("page.size");
        h.state_mut().page_size.paper = None;
        h.state_mut().page_size.own = [0.0, 100.0];
        h.run_steps(2);
        h.get_by_label("OK").click();
        h.run_steps(3);
        assert_eq!(h.state().dialog, Some(Dialog::PageSize(false)));
    }

    #[test]
    fn margins_are_cut_when_the_pages_were_looked_at() {
        let mut h = window("page.cut_margins");
        let before = size(&h, 0);
        h.get_by_label("OK").click();
        for _ in 0..400 {
            h.run_steps(1);
            if h.state().dialog.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(h.state().dialog, None);
        assert!(size(&h, 0).0 < before.0 && size(&h, 1).1 < before.1);
    }
}
