//! NexusOffice: Pages ▸ Number pages across files… — a window that gives the pages of several PDF
//! files numbers that run on from file to file, and writes numbered copies to a folder.
//!
//! Each file shows its first and last number before anything is written. The files are read and
//! written on a thread ([`pdfcraft_engine::nexus_number_files`]), and like the folder search the
//! window belongs to the program, not to one document.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use pdfcraft_engine::nexus_number_files::{self as engine, Fault, MAX_DIGITS, MAX_FILES, MAX_START, Numbering, Span, Unusable};

use crate::nexus_folder_search::fit_middle;
use crate::theme::{self, Tokens};
use crate::{PdfCraftApp, widgets};

const ROW: f32 = 26.0;
/// Where the numbers can go, as [`Numbering::place`] counts them.
const PLACES: [&str; 6] = ["Top left", "Top center", "Top right", "Bottom left", "Bottom center", "Bottom right"];

struct File {
    id: u64,
    path: PathBuf,
    /// How many pages it has, once read.
    pages: Option<Result<usize, Fault>>,
    /// The copy written, or why there is none.
    out: Option<Result<PathBuf, Fault>>,
}

enum Said {
    Pages(u64, Result<usize, Fault>),
    Done(u64, Result<PathBuf, Fault>),
    /// The files were gone through; not when stopped before the last.
    End(bool),
}

/// The numbering going on; dropping it stops it before the next file.
struct Job {
    cancel: Arc<AtomicBool>,
    files: usize,
    done: usize,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

struct State {
    files: Vec<File>,
    next_id: u64,
    /// The row the buttons move or remove, by its file's id.
    chosen: Option<u64>,
    numbering: Numbering,
    folder: Option<PathBuf>,
    send: mpsc::Sender<Said>,
    said: mpsc::Receiver<Said>,
    /// Set when the window closes: files not read yet needn't be.
    closed: Arc<AtomicBool>,
    job: Option<Job>,
    /// How the last run ended: whether it came to every file.
    ended: Option<bool>,
    failed: Option<String>,
    /// More files were chosen than are numbered in one go.
    too_many: bool,
    /// How high everything under the list was, so the list leaves room for just that and the
    /// window keeps its size when a run ends with more to say.
    below: f32,
    /// The egui pass that drew it last: two apps in one window draw it once.
    drawn: Option<u64>,
}

impl State {
    fn new() -> State {
        let (send, said) = mpsc::channel();
        State {
            files: Vec::new(),
            next_id: 0,
            chosen: None,
            numbering: Numbering::default(),
            folder: None,
            send,
            said,
            closed: Arc::new(AtomicBool::new(false)),
            job: None,
            ended: None,
            failed: None,
            too_many: false,
            below: 240.0,
            drawn: None,
        }
    }

    /// The numbers of each file; `None` for one that takes none, or isn't read yet.
    fn spans(&self) -> Vec<Option<Span>> {
        let mut known = true;
        let pages: Vec<Option<usize>> = self.files.iter().map(|f| f.pages.as_ref()?.as_ref().ok().copied()).collect();
        // Behind a file that isn't read yet the numbers aren't known.
        let spans = engine::spans(self.numbering.start, &pages);
        spans
            .into_iter()
            .zip(&self.files)
            .map(|(span, f)| {
                known &= f.pages.is_some();
                span.filter(|_| known)
            })
            .collect()
    }

    /// Forget how the last run ended: what it was run on has changed.
    fn changed(&mut self) {
        self.ended = None;
        for f in &mut self.files {
            f.out = None;
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Relaxed);
    }
}

thread_local! {
    static WINDOW: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Runs `work` on a thread, or here when `inline`. Returns why it could not.
fn spawn(inline: bool, name: &str, work: impl FnOnce() + Send + 'static) -> Option<String> {
    if inline {
        work();
        return None;
    }
    std::thread::Builder::new().name(name.into()).spawn(work).err().map(|e| e.to_string())
}

/// Add `paths` to the list, each once, and read how many pages they have.
fn add(s: &mut State, paths: Vec<PathBuf>, ctx: Option<egui::Context>, inline: bool) {
    s.changed();
    let mut new = Vec::new();
    for path in paths {
        if s.files.iter().any(|f| f.path == path) {
            continue;
        }
        if s.files.len() >= MAX_FILES {
            s.too_many = true;
            break;
        }
        new.push((s.next_id, path.clone()));
        s.files.push(File { id: s.next_id, path, pages: None, out: None });
        s.next_id = s.next_id.saturating_add(1);
    }
    let (send, closed) = (s.send.clone(), s.closed.clone());
    let failed = spawn(inline, "number-files-read", move || {
        for (id, path) in new {
            if closed.load(Ordering::Relaxed) {
                return;
            }
            let _ = send.send(Said::Pages(id, engine::pages(&path)));
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        }
    });
    if failed.is_some() {
        s.failed = failed;
    }
}

fn start(s: &mut State, ctx: &egui::Context, inline: bool) {
    let Some(folder) = s.folder.clone() else { return };
    let spans = s.spans();
    s.changed();
    s.failed = None;
    s.below += 40.0;
    let ids: Vec<u64> = s.files.iter().zip(&spans).filter(|(_, span)| span.is_some()).map(|(f, _)| f.id).collect();
    let files: Vec<(PathBuf, Span)> = s.files.iter().zip(&spans).filter_map(|(f, span)| Some((f.path.clone(), (*span)?))).collect();
    let cancel = Arc::new(AtomicBool::new(false));
    s.job = Some(Job { cancel: cancel.clone(), files: files.len(), done: 0 });
    let (send, numbering, ctx) = (s.send.clone(), s.numbering.clone(), ctx.clone());
    let failed = spawn(inline, "number-files", move || {
        let all = engine::run(&files, &numbering, &folder, &cancel, &mut |i, done| {
            if let Some(id) = ids.get(i) {
                let _ = send.send(Said::Done(*id, done));
                ctx.request_repaint();
            }
        });
        let _ = send.send(Said::End(all));
        ctx.request_repaint();
    });
    if failed.is_some() {
        s.job = None;
        s.failed = failed;
    }
}

fn receive(s: &mut State) {
    while let Ok(said) = s.said.try_recv() {
        match said {
            Said::Pages(id, pages) => {
                if let Some(f) = s.files.iter_mut().find(|f| f.id == id) {
                    f.pages = Some(pages);
                }
            }
            Said::Done(id, out) => {
                if let Some(job) = &mut s.job {
                    job.done = job.done.saturating_add(1);
                }
                if let Some(f) = s.files.iter_mut().find(|f| f.id == id) {
                    f.out = Some(out);
                }
            }
            Said::End(all) => {
                s.job = None;
                s.ended = Some(all);
                // Room for what it says before it is drawn: measured short, it would stretch the
                // window, which then stays so.
                s.below += 160.0;
            }
        }
    }
}

impl PdfCraftApp {
    /// Pages ▸ Number pages across files…: show the window.
    pub(crate) fn open_number_files(&mut self) {
        if cfg!(target_arch = "wasm32") {
            self.notify_tr("Numbering several files needs the desktop app");
            return;
        }
        WINDOW.with_borrow_mut(|w| {
            let s = w.get_or_insert_with(State::new);
            s.numbering.font = crate::nexus_vi::default_family(s.numbering.font);
        });
    }
}

/// What was chosen in the window.
enum Choice {
    Add,
    Folder,
    Start,
    Cancel,
    Close,
    Show(PathBuf),
}

/// Draw the window when it is open. Called once a frame by the app in front.
pub(crate) fn show(app: &mut PdfCraftApp, ctx: &egui::Context) {
    let Some(mut s) = WINDOW.take() else { return };
    let pass = ctx.cumulative_pass_nr();
    if s.drawn.replace(pass) == Some(pass) {
        WINDOW.set(Some(s));
        return;
    }
    receive(&mut s);
    let t = Tokens::get(ctx);
    let (mut open, mut choice) = (true, None);
    let area = ctx.content_rect();
    let (width, height) = (720.0_f32.min(area.width() - 24.0), 600.0_f32.min(area.height() - 48.0));
    egui::Window::new(tl!("Number pages across files"))
        .id(egui::Id::unique("nexus_number_files"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([width, height])
        .min_width(width.min(480.0))
        .min_height(height.min(440.0))
        .max_height(area.height() - 24.0)
        .default_pos(area.center() - egui::vec2(width, height) / 2.0)
        .show(ctx, |ui| {
            widgets::begin_dialog(ui);
            widgets::window_room(ui, |ui| choice = body(ui, &mut s, &t));
        });
    match choice {
        Some(Choice::Start) => start(&mut s, ctx, app.run_inline),
        Some(Choice::Cancel) => {
            if let Some(job) = &s.job {
                job.cancel.store(true, Ordering::Relaxed);
            }
        }
        Some(Choice::Show(path)) => {
            #[cfg(not(target_arch = "wasm32"))]
            app.reveal_path(&path);
            #[cfg(target_arch = "wasm32")]
            let _ = path;
        }
        Some(Choice::Add) => pick(app, true),
        Some(Choice::Folder) => pick(app, false),
        Some(Choice::Close) => open = false,
        None => {}
    }
    if open {
        WINDOW.set(Some(s));
    }
}

/// Ask for files to add, or for the folder the copies go to.
#[cfg(not(target_arch = "wasm32"))]
fn pick(app: &mut PdfCraftApp, files: bool) {
    use crate::file_filter::AddFilterAnyCase as _;
    use crate::pickers::Ask;
    let dialog = rfd::AsyncFileDialog::new();
    let with = |f: Box<dyn FnOnce(&mut State)>| WINDOW.with_borrow_mut(|w| w.as_mut().map(f));
    if files {
        let dialog = dialog.set_title(tl!("Add files")).add_filter_any_case("PDF", &["pdf"]);
        app.ask(Ask::Files(dialog), None, move |app, paths| {
            let (ctx, inline) = (app.ctx.clone(), app.run_inline);
            with(Box::new(move |s| add(s, paths, ctx, inline)));
        });
    } else {
        let dialog = dialog.set_title(tl!("Choose a folder for the numbered copies"));
        app.ask_one(Ask::Folder(dialog), None, move |_, dir| {
            with(Box::new(move |s| s.folder = Some(dir)));
        });
    }
}

#[cfg(target_arch = "wasm32")]
fn pick(_: &mut PdfCraftApp, _: bool) {}

fn count(n: usize, one: &str, other: &str) -> String {
    crate::i18n::trn(crate::i18n::current(), n as u64, one, other)
}

fn why(fault: &Fault) -> String {
    let because =
        |plain: &str, more: &str| if more.is_empty() { plain.to_string() } else { format!("{plain} ({})", crate::nexus_errors::say_once(more)) };
    match fault {
        Fault::Password => tl!("needs a password to open").to_string(),
        Fault::Signed => tl!("is signed, and a numbered copy would break the signature").to_string(),
        Fault::Restricted => tl!("doesn't allow changes").to_string(),
        Fault::Damaged(_) => tl!("is damaged or not a PDF").to_string(),
        Fault::NoPages => tl!("has no pages").to_string(),
        Fault::TooLarge => tl!("is too large").to_string(),
        Fault::Changed => tl!("was changed after its numbers were worked out").to_string(),
        Fault::Unreadable(e) => because(tl!("can't be read"), e),
        Fault::Failed(e) => because(tl!("couldn't be numbered"), e),
        Fault::Unwritable(e) => because(tl!("the copy couldn't be written"), e),
    }
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

fn body(ui: &mut egui::Ui, s: &mut State, t: &Tokens) -> Option<Choice> {
    let mut choice = None;
    let running = s.job.is_some();
    let mut list_end = 0.0;
    ui.add_enabled_ui(!running, |ui| {
        list_buttons(ui, s, &mut choice);
        let height = (ui.available_height() - s.below).max(4.0 * ROW);
        // Without the frame round the list, which counts as under it: left out, the window would
        // grow by it on every frame.
        list_end = ui.cursor().top() + height;
        list(ui, s, t, height);
        ui.add_space(8.0);
        settings(ui, s, t);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(tl!("Save copies to…")).clicked() {
                choice = Some(Choice::Folder);
            }
            match &s.folder {
                Some(folder) => {
                    let (path, font) = (folder.to_string_lossy(), theme::regular(12.5));
                    let line = fit_middle(&path, ui.available_width() - 4.0, |s| widgets::text_width(ui, s, &font));
                    widgets::label_ltr(ui, line, font, t.text).on_hover_text(path.as_ref());
                }
                None => drop(ui.label(egui::RichText::new(tl!("No folder chosen")).color(t.text_muted))),
            }
        });
    });
    ui.separator();
    if let Some(chosen) = status(ui, s, t) {
        choice = Some(chosen);
    }
    let below = ui.min_rect().bottom() - list_end;
    if (below - s.below).abs() > 0.5 {
        s.below = below;
        ui.ctx().request_repaint();
    }
    choice
}

fn list_buttons(ui: &mut egui::Ui, s: &mut State, choice: &mut Option<Choice>) {
    ui.horizontal_wrapped(|ui| {
        if ui.button(tl!("Add files…")).clicked() {
            *choice = Some(Choice::Add);
        }
        let at = s.chosen.and_then(|id| s.files.iter().position(|f| f.id == id));
        let up = at.and_then(|i| i.checked_sub(1));
        let down = at.and_then(|i| i.checked_add(1)).filter(|i| *i < s.files.len());
        for (label, to) in [(tl!("Move up"), up), (tl!("Move down"), down)] {
            if ui.add_enabled(to.is_some(), egui::Button::new(label)).clicked()
                && let (Some(from), Some(to)) = (at, to)
            {
                s.files.swap(from, to);
                s.changed();
            }
        }
        if ui.add_enabled(at.is_some(), egui::Button::new(tl!("Remove"))).clicked()
            && let Some(i) = at
        {
            s.files.remove(i);
            // The next row, so several can be removed in turn.
            s.chosen = s.files.get(i).or(s.files.last()).map(|f| f.id);
            s.too_many = false;
            s.changed();
        }
        if ui.add_enabled(s.files.len() > 1, egui::Button::new(tl!("Sort by name"))).clicked() {
            s.files.sort_by_cached_key(|f| natural(&name(&f.path)));
            s.changed();
        }
    });
}

/// A name's text and numbers apart, so "tập 2" comes before "tập 10".
fn natural(name: &str) -> Vec<(u64, String)> {
    let mut parts: Vec<(u64, String)> = vec![(0, String::new())];
    let lower = name.to_lowercase();
    let mut rest = lower.as_str();
    while let Some(c) = rest.chars().next() {
        let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        if let Some((number, more)) = rest.split_at_checked(digits).filter(|(n, _)| !n.is_empty()) {
            parts.push((number.parse().unwrap_or(u64::MAX), String::new()));
            rest = more;
            continue;
        }
        if let Some((_, text)) = parts.last_mut() {
            text.push(c);
        }
        rest = rest.get(c.len_utf8()..).unwrap_or_default();
    }
    parts
}

/// What a file's row says at its right, and whether that is a refusal.
fn numbers(f: &File, span: Option<Span>, numbering: &Numbering) -> (String, bool) {
    if let Some(Err(e)) = &f.out {
        return (why(e), true);
    }
    match (&f.pages, span) {
        (Some(Err(e)), _) => (why(e), true),
        (Some(Ok(_)), Some(span)) => {
            let (first, last) = (numbering.text(span.first), numbering.text(span.last));
            let done = if matches!(f.out, Some(Ok(_))) { "✓ " } else { "" };
            (if span.first == span.last { format!("{done}{first}") } else { format!("{done}{first} – {last}") }, false)
        }
        _ => ("…".to_string(), false),
    }
}

fn list(ui: &mut egui::Ui, s: &mut State, t: &Tokens, height: f32) {
    let spans = s.spans();
    let mut chosen = s.chosen;
    egui::Frame::NONE.stroke(egui::Stroke::new(1.0, t.border)).corner_radius(6).inner_margin(4).show(ui, |ui| {
        ui.set_min_size(egui::vec2(ui.available_width(), height));
        ui.set_max_height(height);
        if s.files.is_empty() {
            ui.label(egui::RichText::new(tl!("Add the PDF files to number, in the order the numbers run.")).color(t.text_muted));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(height).show_rows(ui, ROW, s.files.len(), |ui, range| {
            for i in range {
                let (Some(f), Some(span)) = (s.files.get(i), spans.get(i)) else { continue };
                if row(ui, t, f, i, *span, &s.numbering, chosen == Some(f.id)).clicked() {
                    chosen = Some(f.id);
                }
            }
        });
    });
    s.chosen = chosen;
}

fn row(ui: &mut egui::Ui, t: &Tokens, f: &File, i: usize, span: Option<Span>, numbering: &Numbering, selected: bool) -> egui::Response {
    let (said, refused) = numbers(f, span, numbering);
    let pages = f.pages.as_ref().and_then(|p| p.as_ref().ok()).map(|n| count(*n, "{n} page", "{n} pages")).unwrap_or_default();
    let title = format!("{}. {}", i.saturating_add(1), name(&f.path));
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, format!("{title}, {pages}, {said}")));
    let look = ui.style().interact_selectable(&r, selected);
    if selected || r.hovered() || r.has_focus() {
        ui.painter().rect(rect.shrink(1.0), 4.0, look.bg_fill, look.bg_stroke, egui::StrokeKind::Inside);
    }
    let (small, inner) = (theme::regular(12.5), rect.shrink2(egui::vec2(8.0, 0.0)));
    // Two columns: the file, then its pages and numbers.
    let right = inner.width() * 0.52;
    let pages_width = 64.0;
    let colour = if refused { ui.visuals().error_fg_color } else { t.text };
    let left = |x: f32| egui::pos2(x, rect.center().y);
    let place = inner.right() - right;
    widgets::paint_left(ui, left(inner.left()), &title, theme::medium(13.0), t.text, inner.width() - right - 8.0);
    if refused {
        widgets::paint_left(ui, left(place), &said, small, colour, right);
    } else {
        widgets::paint_left(ui, left(place), &pages, small.clone(), t.text_muted, pages_width);
        let line = fit_middle(&said, right - pages_width - 8.0, |s| widgets::text_width(ui, s, &small));
        widgets::paint_left(ui, left(place + pages_width + 8.0), &line, small, colour, right - pages_width - 8.0);
    }
    theme::hand(r).on_hover_text(format!("{}\n{said}", f.path.to_string_lossy()))
}

fn settings(ui: &mut egui::Ui, s: &mut State, t: &Tokens) {
    let before = s.numbering.clone();
    let n = &mut s.numbering;
    let half = ((ui.available_width() - 220.0) / 2.0).clamp(90.0, 200.0);
    widgets::form("number-files").num_columns(4).show(ui, |ui| {
        for (id, label, text) in [("number-prefix", tl!("Prefix"), &mut n.prefix), ("number-suffix", tl!("Suffix"), &mut n.suffix)] {
            let l = ui.label(label);
            ui.add(widgets::line(text).id(egui::Id::unique(id)).desired_width(half)).labelled_by(l.id);
        }
        ui.end_row();
        let l = ui.label(tl!("First number"));
        ui.add(egui::DragValue::new(&mut n.start).range(0..=MAX_START)).labelled_by(l.id);
        let l = ui.label(tl!("Digits"));
        ui.add(egui::DragValue::new(&mut n.digits).range(1..=MAX_DIGITS)).labelled_by(l.id);
        ui.end_row();
        let l = ui.label(tl!("Position"));
        let shown = PLACES.get(n.place).copied().unwrap_or_default();
        let picked = craft_ui::ComboBox::from_id_salt("number-place").icon(crate::nexus_combo::chevron).selected_text(tl!(shown)).show_ui(ui, |ui| {
            for (i, place) in PLACES.iter().enumerate() {
                ui.selectable_value(&mut n.place, i, tl!(place));
            }
        });
        picked.response.labelled_by(l.id);
        let l = ui.label(tl!("Font size"));
        ui.add(crate::nexus_vi::drag(egui::DragValue::new(&mut n.font_size).range(4.0..=72.0).speed(0.5))).labelled_by(l.id);
        ui.end_row();
    });
    let problem = n.problem();
    if *n != before {
        s.changed();
    }
    match problem {
        None => {
            let example = crate::i18n::fmt(tl!("The first page reads {text}"), &[("text", &s.numbering.text(s.numbering.start))]);
            ui.add(egui::Label::new(egui::RichText::new(example).color(t.text_muted)).truncate());
        }
        Some(problem) => {
            let line = match problem {
                Unusable::TooLong => {
                    crate::i18n::fmt(tl!("The prefix and the suffix can have {n} characters each"), &[("n", &engine::MAX_AFFIX.to_string())])
                }
                Unusable::ControlCharacter => tl!("The prefix and the suffix are one line each").to_string(),
                Unusable::Undrawable(c) => crate::i18n::fmt(tl!("No font here can write the character {c}"), &[("c", &c.to_string())]),
            };
            ui.colored_label(ui.visuals().error_fg_color, line);
        }
    }
}

/// How far the run is, or how it ended with what became of each file it could not do, and under it
/// the window's answers.
fn status(ui: &mut egui::Ui, s: &State, t: &Tokens) -> Option<Choice> {
    let mut choice = None;
    if let Some(job) = &s.job {
        let done = job.done.saturating_add(1).min(job.files);
        ui.label(crate::i18n::fmt(tl!("Numbering… file {d} of {t}"), &[("d", &done.to_string()), ("t", &job.files.to_string())]));
        let part = if job.files == 0 { 0.0 } else { job.done as f32 / job.files as f32 };
        ui.add(egui::ProgressBar::new(part).desired_height(4.0));
        ui.add_space(8.0);
        crate::nexus_button_row::show(ui, false, |ui| {
            if widgets::pill_button(ui, tl!("Cancel"), false).clicked() {
                choice = Some(Choice::Cancel);
            }
        });
        return choice;
    }
    let reading = s.files.iter().any(|f| f.pages.is_none());
    if reading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tl!("Reading the files…"));
        });
    }
    if let Some(e) = &s.failed {
        ui.colored_label(ui.visuals().error_fg_color, crate::nexus_errors::say_once(e));
    }
    if s.too_many {
        ui.label(crate::i18n::fmt(tl!("Only the first {n} files were added"), &[("n", &MAX_FILES.to_string())]));
    }
    if let Some(all) = s.ended {
        choice = ending(ui, s, t, all);
    }
    let usable = s.files.iter().any(|f| matches!(f.pages, Some(Ok(_))));
    let ready = usable && !reading && s.folder.is_some() && s.numbering.problem().is_none();
    ui.add_space(8.0);
    crate::nexus_button_row::show(ui, false, |ui| {
        if ui.add_enabled_ui(ready, |ui| widgets::pill_button(ui, tl!("Number pages"), true)).inner.clicked() {
            choice = Some(Choice::Start);
        }
        if widgets::pill_button(ui, tl!("Close"), false).clicked() {
            choice = Some(Choice::Close);
        }
    });
    choice
}

/// What the last run did: `all` when it came to every file.
fn ending(ui: &mut egui::Ui, s: &State, t: &Tokens, all: bool) -> Option<Choice> {
    let mut choice = None;
    let written: Vec<&PathBuf> = s.files.iter().filter_map(|f| f.out.as_ref()?.as_ref().ok()).collect();
    let mut line = count(written.len(), "{n} numbered copy was written.", "{n} numbered copies were written.");
    if !all {
        line = format!("{} {line}", tl!("Stopped before the end."));
    }
    ui.horizontal(|ui| {
        let said = ui.label(egui::RichText::new(line).font(theme::semibold(12.5)));
        // The run ends away from the focus: said to a screen reader.
        ui.ctx().accesskit_node_builder(said.id, |node| node.set_live(egui::accesskit::Live::Polite));
        if let Some(first) = written.first()
            && ui.button(tl!("Open folder")).clicked()
        {
            choice = Some(Choice::Show((*first).clone()));
        }
    });
    let refused: Vec<(&File, &Fault)> = s
        .files
        .iter()
        .filter_map(|f| Some((f, f.pages.as_ref().and_then(|p| p.as_ref().err()).or_else(|| f.out.as_ref()?.as_ref().err())?)))
        .collect();
    if refused.is_empty() {
        return choice;
    }
    let title = count(refused.len(), "{n} file could not be numbered:", "{n} files could not be numbered:");
    ui.colored_label(ui.visuals().error_fg_color, title);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("number-refused").auto_shrink([false, true]).max_height(80.0).show_rows(
            ui,
            20.0,
            refused.len(),
            |ui, range| {
                for (f, fault) in refused.get(range).unwrap_or_default() {
                    let text = format!("{}: {}", name(&f.path), why(fault));
                    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::hover());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text.as_str()));
                    widgets::paint_left(ui, rect.left_center(), &text, theme::regular(12.5), t.text, rect.width());
                    r.on_hover_text(text.as_str());
                }
            },
        );
    });
    choice
}

#[cfg(test)]
#[path = "nexus_number_files_tests.rs"]
mod tests;
