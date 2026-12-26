//! NexusOffice: Edit ▸ Search in a folder… — a window that looks for a phrase in every PDF of a
//! folder and lists the matches by file as they are found; click one to open its file there.
//!
//! The search runs on threads of its own ([`pdfcraft_engine::nexus_folder_search`]). Its window
//! belongs to the program, not to one document: a host that gives each document an app of its own
//! (all drawn on one thread) shows the same window over whichever is in front, so opening a result
//! in a new tab keeps the list at hand. The place to show in a file still being opened waits here
//! too, and the app that gets the file takes it.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use egui::text::LayoutJob;
use egui::{Color32, TextFormat};
use pdfcraft_engine::DocId;
use pdfcraft_engine::nexus_folder_search::{Event, Found, Hit, Limits, Met, Query, Skipped, Summary, Why, has_marks, run};
use web_time::{Duration, Instant};

use crate::canvas::Find;
use crate::theme::{self, Tokens};
use crate::{PdfCraftApp, icons, widgets};

/// A file that takes longer than this to open (it asks for a password, say) opens where it
/// would have.
const REVEAL_WAIT: Duration = Duration::from_secs(60);
const ROW: f32 = 24.0;

/// A search going on; dropping it stops the search.
struct Job {
    events: mpsc::Receiver<Said>,
    cancel: Arc<AtomicBool>,
}

enum Said {
    Event(Event),
    Done(Summary),
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The window's fields, and the search it shows.
struct State {
    query: Query,
    folder: Option<PathBuf>,
    subfolders: bool,
    focus: bool,
    job: Option<Job>,
    /// What was searched for, by which the results open.
    asked: Query,
    asked_folder: PathBuf,
    /// Files to search, once known, and those done.
    files: Option<usize>,
    done: usize,
    /// Results in the order they came, each file folded or not.
    found: Vec<(Found, bool)>,
    skipped: Vec<Skipped>,
    summary: Option<Summary>,
    /// The search could not be started.
    failed: Option<String>,
    /// The result opened last.
    chosen: Option<(usize, usize)>,
    /// The egui pass that drew it last: two apps in one window draw it once.
    drawn: Option<u64>,
}

impl State {
    fn new() -> State {
        State {
            query: Query::default(),
            folder: None,
            subfolders: true,
            focus: true,
            job: None,
            asked: Query::default(),
            asked_folder: PathBuf::new(),
            files: None,
            done: 0,
            found: Vec::new(),
            skipped: Vec::new(),
            summary: None,
            failed: None,
            chosen: None,
            drawn: None,
        }
    }
}

/// The place to show in a file being opened.
#[derive(Clone)]
struct Reveal {
    path: String,
    query: Query,
    page: usize,
    nth: usize,
    since: Instant,
}

thread_local! {
    static WINDOW: RefCell<Option<State>> = const { RefCell::new(None) };
    /// The window was asked for from the find bar or panel, which can't reach the app.
    static ASKED: Cell<bool> = const { Cell::new(false) };
    /// "Ignore accents" as the person set it, for every search of the program; `None` until then.
    static CHOICE: Cell<Option<bool>> = const { Cell::new(None) };
    static REVEAL: RefCell<Option<Reveal>> = const { RefCell::new(None) };
}

/// Whether a search for `text` ignores accents: as the person chose, and until they do, in a
/// Vietnamese interface, when it is typed without any ("tai chinh" finds "Tài chính", while
/// "tài chính" finds only itself).
pub(crate) fn ignores_marks(text: &str) -> bool {
    CHOICE.get().unwrap_or_else(|| crate::i18n::current().code() == "vi" && !has_marks(text))
}

/// Whether the person asked for accents to be ignored, rather than what they typed.
pub(crate) fn ignores_by_choice() -> bool {
    CHOICE.get() == Some(true)
}

/// The choice as the preferences keep it.
pub(crate) fn choice() -> Option<bool> {
    CHOICE.get()
}

pub(crate) fn set_choice(ignore: bool) {
    CHOICE.set(Some(ignore));
}

/// A match waiting for its page's text, in the document `doc`.
#[derive(Debug)]
pub(crate) struct Waiting {
    doc: DocId,
    query: String,
    page: usize,
    nth: usize,
}

// ---- searching ----------------------------------------------------------------------------------

fn start(s: &mut State, ctx: &egui::Context, inline: bool) {
    let Some(folder) = s.folder.clone() else { return };
    if s.query.text.trim().is_empty() {
        return;
    }
    s.job = None;
    s.query.ignore_marks = ignores_marks(&s.query.text);
    s.asked = s.query.clone();
    s.asked_folder.clone_from(&folder);
    (s.files, s.done, s.summary, s.failed, s.chosen) = (None, 0, None, None, None);
    s.found.clear();
    s.skipped.clear();
    let (send, events) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    s.job = Some(Job { events, cancel: cancel.clone() });
    let (query, subfolders, ctx) = (s.asked.clone(), s.subfolders, ctx.clone());
    let work = move || {
        let summary = run(&folder, subfolders, &query, &Limits::default(), &|_| true, &cancel, &mut |event| {
            let _ = send.send(Said::Event(event));
            ctx.request_repaint();
        });
        let _ = send.send(Said::Done(summary));
        ctx.request_repaint();
    };
    if inline {
        work();
    } else if let Err(e) = std::thread::Builder::new().name("folder-search".into()).spawn(work) {
        s.job = None;
        s.failed = Some(e.to_string());
    }
}

/// Take what the search has found since the last frame.
fn receive(s: &mut State) {
    let Some(job) = &s.job else { return };
    loop {
        match job.events.try_recv() {
            Ok(Said::Event(Event::Listed(n))) => s.files = Some(n),
            Ok(Said::Event(Event::Searched)) => s.done = s.done.saturating_add(1),
            Ok(Said::Event(Event::Found(f))) => s.found.push((f, true)),
            Ok(Said::Event(Event::Skipped(f))) => s.skipped.push(f),
            Ok(Said::Done(summary)) => {
                s.summary = Some(summary);
                break;
            }
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                s.failed = Some(String::new());
                break;
            }
        }
    }
    s.job = None;
}

// ---- opening a result ---------------------------------------------------------------------------

impl PdfCraftApp {
    /// Edit ▸ Search in a folder…: show the window, set up from the document in front.
    pub(crate) fn open_folder_search(&mut self) {
        if cfg!(target_arch = "wasm32") {
            self.notify_tr("Searching a folder needs the desktop app");
            return;
        }
        let view = self.active.and_then(|i| self.views.get(i));
        let find = view.and_then(|v| v.find.as_ref()).filter(|f| !f.query.trim().is_empty());
        let folder = view.and_then(|v| self.session.get(v.id)).and_then(|d| Path::new(d.path.as_deref()?).parent().map(Path::to_path_buf));
        WINDOW.with_borrow_mut(|w| {
            let s = w.get_or_insert_with(State::new);
            s.focus = true;
            if let Some(f) = find.filter(|_| s.job.is_none()) {
                s.query = Query { text: f.query.clone(), case_sensitive: f.case_sensitive, whole_words: f.whole_words, ignore_marks: false };
            }
            if s.folder.is_none() {
                s.folder = folder.filter(|f| f.is_dir());
            }
        });
    }

    /// Open `path` at the `nth` match of `query` on `page`, in the tab that shows it or a new one.
    fn open_folder_result(&mut self, path: &Path, query: &Query, page: usize, nth: usize) {
        let path = path.to_string_lossy().into_owned();
        REVEAL.set(Some(Reveal { path: path.clone(), query: query.clone(), page, nth, since: Instant::now() }));
        #[cfg(not(target_arch = "wasm32"))]
        self.open_path(&path);
    }

    /// Show the place a folder-search result asked for, when this app has its file. Every frame.
    pub(crate) fn reveal_folder_result(&mut self) {
        if ASKED.take() {
            self.open_folder_search();
        }
        let wanted = REVEAL.with_borrow_mut(|r| {
            if r.as_ref().is_some_and(|r| r.since.elapsed() > REVEAL_WAIT) {
                *r = None;
            }
            let i = self.tab_showing(&r.as_ref()?.path)?;
            r.take().map(|r| (i, r))
        });
        if let Some((i, r)) = wanted {
            self.active = Some(i);
            let in_panel = self.right == Some(crate::RightPanel::Search);
            if let Some(view) = self.views.get_mut(i) {
                view.go_to_page(r.page);
                view.find = Some(Find {
                    query: r.query.text,
                    case_sensitive: r.query.case_sensitive,
                    whole_words: r.query.whole_words,
                    in_panel,
                    ..Find::default()
                });
                view.rerun_find();
                self.nexus_reveal =
                    Some(Waiting { doc: view.id, query: view.find.as_ref().map(|f| f.query.clone()).unwrap_or_default(), page: r.page, nth: r.nth });
            }
        }
        let Some(Waiting { doc, ref query, page, nth }) = self.nexus_reveal else { return };
        let Some(view) = self.views.iter_mut().find(|v| v.id == doc) else {
            self.nexus_reveal = None;
            return;
        };
        // Unless the reader searched for something else before the text came.
        let still = view.find.as_ref().is_some_and(|f| f.query == *query);
        if still && !view.texts.contains_key(&page) && !view.text_failed.contains(&page) {
            return;
        }
        self.nexus_reveal = None;
        let at = view.find.as_ref().filter(|_| still).and_then(|f| {
            let first = f.matches.iter().position(|(p, _)| *p == page)?;
            let i = first.saturating_add(nth);
            Some(if f.matches.get(i).is_some_and(|(p, _)| *p == page) { i } else { first })
        });
        if let Some(i) = at {
            view.go_to_match(i);
        }
    }
}

// ---- the window ---------------------------------------------------------------------------------

/// A line of the results.
enum Row {
    File(usize),
    Hit(usize, usize),
    /// Matches of the file that are counted but not listed.
    More(usize),
    Skipped(usize),
    /// The heading over the files that could not be searched.
    SkippedTitle,
}

/// What was chosen in the window.
enum Choice {
    Start,
    Stop,
    Folder,
    Open(usize, usize),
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
    let (mut open, mut choice, mut escape) = (true, None, false);
    let area = ctx.content_rect();
    // Low in the window: a result is shown in the middle of it, and must not be covered.
    let (width, height) = (720.0_f32.min(area.width() - 24.0), (area.height() / 2.0 - 90.0).clamp(240.0, 440.0));
    egui::Window::new(tl!("Search in a folder"))
        .id(egui::Id::unique("nexus_folder_search"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([width, height])
        .min_width(width.min(420.0))
        .min_height(height.min(240.0))
        .default_pos(egui::pos2(area.center().x - width / 2.0, area.bottom() - height - 32.0))
        .show(ctx, |ui| {
            widgets::begin_dialog(ui);
            // With the window's own margin, the room a dialog has at its sides.
            let own = ui.style().spacing.window_margin;
            let side = |own: i8| widgets::DIALOG_PAD_X.saturating_sub(own).max(0);
            let room = egui::Margin { left: side(own.left), right: side(own.right), top: 8, bottom: 8 };
            egui::Frame::NONE.inner_margin(room).show(ui, |ui| (choice, escape) = body(ui, &mut s, &t));
        });
    match choice {
        Some(Choice::Start) => start(&mut s, ctx, app.run_inline),
        Some(Choice::Stop) => {
            if let Some(job) = &s.job {
                job.cancel.store(true, Ordering::Relaxed);
            }
        }
        Some(Choice::Folder) => {
            let mut dialog = rfd::AsyncFileDialog::new().set_title(tl!("Choose a folder to search"));
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(folder) = &s.folder {
                dialog = dialog.set_directory(folder);
            }
            #[cfg(target_arch = "wasm32")]
            let _ = &mut dialog;
            pick_folder(app, dialog);
        }
        Some(Choice::Open(file, hit)) => {
            s.chosen = Some((file, hit));
            if let Some((f, h)) = s.found.get(file).and_then(|(f, _)| Some((f, f.hits.get(hit)?))) {
                app.open_folder_result(&f.path, &s.asked, h.page, h.nth);
            }
        }
        None => {}
    }
    if open && !escape {
        WINDOW.set(Some(s));
    }
}

fn pick_folder(app: &mut PdfCraftApp, dialog: rfd::AsyncFileDialog) {
    #[cfg(not(target_arch = "wasm32"))]
    app.ask_one(crate::pickers::Ask::Folder(dialog), None, |_, dir| {
        WINDOW.with_borrow_mut(|w| {
            if let Some(s) = w {
                s.folder = Some(dir);
            }
        });
    });
    #[cfg(target_arch = "wasm32")]
    let _ = (app, dialog);
}

/// The fields, the state of the search and its results. Returns what was chosen, and whether
/// Escape closes the window.
fn body(ui: &mut egui::Ui, s: &mut State, t: &Tokens) -> (Option<Choice>, bool) {
    let mut choice = None;
    let mut escape = false;
    let searching = s.job.is_some();
    let ready = !s.query.text.trim().is_empty() && s.folder.is_some();
    ui.horizontal(|ui| {
        let label = if searching { tl!("Stop") } else { tl!("Search") };
        let button = widgets::pill_width(ui, label);
        let field = widgets::line(&mut s.query.text)
            .id(egui::Id::unique("nexus_folder_query"))
            .hint_text(tl!("Word or phrase to look for"))
            .desired_width((ui.available_width() - button - ui.spacing().item_spacing.x).max(120.0));
        let r = ui.add(field).accessible_name(tl!("Word or phrase to look for"));
        widgets::focus_selecting_all(ui, &r, &s.query.text, &mut s.focus);
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && ready && !searching {
            choice = Some(Choice::Start);
        }
        escape = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
        if searching {
            if widgets::pill_button(ui, label, false).clicked() {
                choice = Some(Choice::Stop);
            }
        } else if ui.add_enabled_ui(ready, |ui| widgets::pill_button(ui, label, true)).inner.clicked() {
            choice = Some(Choice::Start);
        }
    });
    ui.horizontal(|ui| {
        if ui.button(tl!("Choose folder…")).clicked() {
            choice = Some(Choice::Folder);
        }
        match &s.folder {
            Some(folder) => {
                let path = folder.to_string_lossy();
                let font = theme::regular(12.5);
                let line = fit_middle(&path, ui.available_width() - 4.0, |s| widgets::text_width(ui, s, &font));
                widgets::label_ltr(ui, line, font, t.text).on_hover_text(path.as_ref());
            }
            None => drop(ui.label(egui::RichText::new(tl!("No folder chosen")).color(t.text_muted))),
        }
    });
    // The box follows what is typed until it is ticked or cleared.
    let mut ignore = ignores_marks(&s.query.text);
    let shown = ignore;
    options(
        ui,
        &mut [
            (&mut s.subfolders, tl!("Include subfolders")),
            (&mut ignore, tl!("Ignore accents")),
            (&mut s.query.case_sensitive, tl!("Case-sensitive")),
            (&mut s.query.whole_words, tl!("Whole words only")),
        ],
    );
    if ignore != shown {
        CHOICE.set(Some(ignore));
    }
    ui.separator();
    status(ui, s, t);
    if let Some(chosen) = results(ui, s, t) {
        choice = Some(chosen);
    }
    (choice, escape)
}

fn count(n: usize, one: &str, other: &str) -> String {
    crate::i18n::trn(crate::i18n::current(), n as u64, one, other)
}

/// How far the search is, or how it ended, and the caps it met.
fn status(ui: &mut egui::Ui, s: &State, t: &Tokens) {
    let found: usize = s.found.iter().map(|(f, _)| f.count).sum();
    let total = |n: usize| {
        let matches = count(n, "{n} match", "{n} matches");
        crate::i18n::fmt(tl!("{matches} in {files}"), &[("matches", &matches), ("files", &count(s.found.len(), "{n} file", "{n} files"))])
    };
    if let Some(why) = &s.failed {
        let line = crate::i18n::fmt(tl!("The search stopped unexpectedly. {e}"), &[("e", why)]);
        ui.colored_label(ui.visuals().error_fg_color, line.trim_end());
        return;
    }
    if s.job.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            let progress = match s.files {
                None => tl!("Looking for PDF files…").to_string(),
                Some(n) => crate::i18n::fmt(tl!("Searching… file {d} of {t}"), &[("d", &s.done.to_string()), ("t", &n.to_string())]),
            };
            ui.label(progress);
            if found > 0 {
                ui.label(egui::RichText::new(total(found)).color(t.text_muted));
            }
        });
        let part = s.files.filter(|n| *n > 0).map_or(0.0, |n| s.done as f32 / n as f32);
        ui.add(egui::ProgressBar::new(part).desired_height(4.0));
        return;
    }
    let Some(summary) = &s.summary else {
        ui.label(
            egui::RichText::new(tl!("Searches the text of every PDF in the folder. Scanned pages need text recognition first.")).color(t.text_muted),
        );
        return;
    };
    let line = if summary.count > 0 {
        total(summary.count)
    } else if s.files == Some(0) {
        tl!("There are no PDF files in this folder").to_string()
    } else {
        crate::i18n::fmt(tl!("“{text}” was not found"), &[("text", &s.asked.text)])
    };
    let line = if summary.cancelled { format!("{} {line}", tl!("Stopped before the end.")) } else { line };
    let said = ui.label(egui::RichText::new(line).font(theme::semibold(12.5)));
    // The search ends away from the focus: said to a screen reader.
    ui.ctx().accesskit_node_builder(said.id, |node| node.set_live(egui::accesskit::Live::Polite));
    let limits = Limits::default();
    for met in &summary.met {
        let line = match met {
            Met::Files => crate::i18n::fmt(
                tl!("Only the first {n} PDF files were searched. Choose a smaller folder for the others."),
                &[("n", &limits.files.to_string())],
            ),
            Met::Entries => tl!("The folder holds too many files and folders: not all of it was searched. Choose a smaller folder.").to_string(),
            Met::Bytes => crate::i18n::fmt(
                tl!("The search stopped after {n} GB of files. Choose a smaller folder for the others."),
                &[("n", &(limits.total_bytes >> 30).to_string())],
            ),
            Met::Hits => crate::i18n::fmt(
                tl!("The search stopped at {n} matches. Look for a longer phrase or choose a smaller folder."),
                &[("n", &limits.hits.to_string())],
            ),
            Met::Time => continue,
        };
        ui.horizontal_wrapped(|ui| {
            ui.add(icons::image("triangle-alert", 14.0, t.text_muted));
            ui.label(line);
        });
    }
}

fn rows(s: &State) -> Vec<Row> {
    let mut rows = Vec::new();
    for (i, (f, unfolded)) in s.found.iter().enumerate() {
        rows.push(Row::File(i));
        if *unfolded {
            rows.extend((0..f.hits.len()).map(|h| Row::Hit(i, h)));
            if f.hits.len() < f.count {
                rows.push(Row::More(i));
            }
        }
    }
    // At the end, so they never push the results about; with the search over, so does this.
    if s.job.is_none() && !s.skipped.is_empty() {
        rows.push(Row::SkippedTitle);
        rows.extend((0..s.skipped.len()).map(Row::Skipped));
    }
    rows
}

/// `path` as shown: from the folder that was searched.
fn shown(path: &Path, folder: &Path) -> String {
    let short = path.strip_prefix(folder).ok().filter(|p| !p.as_os_str().is_empty()).unwrap_or(path);
    short.to_string_lossy().into_owned()
}

fn why(why: &Why) -> String {
    let because =
        |plain: &str, more: &str| if more.is_empty() { plain.to_string() } else { format!("{plain} ({})", crate::nexus_errors::say_once(more)) };
    match why {
        Why::Password => tl!("needs a password to open").to_string(),
        Why::NoText => tl!("has no text, only scanned pages or pictures").to_string(),
        Why::Damaged(_) => tl!("is damaged or not a PDF").to_string(),
        Why::TooLarge => tl!("is too large").to_string(),
        Why::NotAllowed => tl!("may not be read").to_string(),
        Why::Unreadable(e) => because(tl!("can't be read"), e),
        Why::SomePages(n) => count(*n, "{n} page could not be searched", "{n} pages could not be searched"),
    }
}

fn page_name(page: usize) -> String {
    crate::i18n::fmt(tl!("Page {label}"), &[("label", &page.saturating_add(1).to_string())])
}

/// Adds the match between the words around it.
fn excerpt(job: &mut LayoutJob, hit: &Hit, t: &Tokens) {
    let plain = TextFormat { font_id: theme::regular(12.5), color: t.text_muted, ..Default::default() };
    let strong = TextFormat {
        font_id: theme::semibold(12.5),
        color: t.text,
        background: Color32::from_rgba_unmultiplied(255, 214, 0, 90),
        ..Default::default()
    };
    // The nearest words, so the match stays in sight in a narrow window.
    let skip = hit.before.chars().count().saturating_sub(28);
    let near: String = hit.before.chars().skip(skip).collect();
    job.append(&format!("{}{near}", if skip > 0 { "…" } else { "" }), 0.0, plain.clone());
    job.append(&hit.text, 0.0, strong);
    job.append(&hit.after, 0.0, plain);
}

/// `text` within `max_width`, what doesn't fit left out of its middle: a path's drive and its
/// last folders are what tell it from another.
fn fit_middle(text: &str, max_width: f32, width_of: impl Fn(&str) -> f32) -> String {
    if width_of(text) <= max_width {
        return text.to_owned();
    }
    // No line is wider than this many characters; a longer path isn't laid out whole.
    let all: Vec<char> = text.chars().collect();
    let cut = |keep: usize| -> String {
        let (head, tail) = (keep / 3, keep.saturating_sub(keep / 3));
        all.iter().take(head).chain(&['…']).chain(all.iter().skip(all.len().saturating_sub(tail))).collect()
    };
    let (mut fits, mut over) = (0usize, all.len().min(400));
    while fits.saturating_add(1) < over {
        let middle = fits.midpoint(over);
        if width_of(&cut(middle)) <= max_width { fits = middle } else { over = middle }
    }
    cut(fits)
}

fn results(ui: &mut egui::Ui, s: &mut State, t: &Tokens) -> Option<Choice> {
    let rows = rows(s);
    let mut choice = None;
    let mut fold = None;
    // Every row is as high as `show_rows` reckons, or the last ones would be out of reach.
    let spacing = ui.spacing_mut();
    spacing.item_spacing.y = 2.0;
    spacing.interact_size.y = ROW;
    spacing.button_padding.y = 2.0;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, rows.len(), |ui, range| {
        for row in rows.get(range).unwrap_or_default() {
            let line = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_height(ROW);
                    add(ui);
                });
            };
            match row {
                Row::File(i) => line(ui, &mut |ui| {
                    let Some((f, unfolded)) = s.found.get(*i) else { return };
                    let mut job = LayoutJob::default();
                    let font = |font_id, color| TextFormat { font_id, color, ..Default::default() };
                    job.append(if *unfolded { "▾ " } else { "▸ " }, 0.0, font(theme::regular(12.5), t.text_muted));
                    job.append(&shown(&f.path, &s.asked_folder), 0.0, font(theme::semibold(13.0), t.text));
                    job.append(&count(f.count, "{n} match", "{n} matches"), 10.0, font(theme::regular(12.0), t.text_muted));
                    let r = ui.add(egui::Button::new(job).frame(false).truncate()).on_hover_text(f.path.to_string_lossy());
                    if theme::hand(r).clicked() {
                        fold = Some(*i);
                    }
                }),
                Row::Hit(i, h) => line(ui, &mut |ui| {
                    let Some(hit) = s.found.get(*i).and_then(|(f, _)| f.hits.get(*h)) else { return };
                    ui.add_space(16.0);
                    let page = TextFormat { font_id: theme::regular(12.5), color: t.text, ..Default::default() };
                    let mut job = LayoutJob::single_section(format!("{}   ", page_name(hit.page)), page);
                    excerpt(&mut job, hit, t);
                    let r = ui.add(egui::Button::selectable(s.chosen == Some((*i, *h)), job).truncate());
                    if theme::hand(r).clicked() {
                        choice = Some(Choice::Open(*i, *h));
                    }
                }),
                Row::More(i) => line(ui, &mut |ui| {
                    let Some((f, _)) = s.found.get(*i) else { return };
                    ui.add_space(22.0);
                    let more = count(f.count.saturating_sub(f.hits.len()), "and {n} more match in this file", "and {n} more matches in this file");
                    ui.label(egui::RichText::new(more).color(t.text_muted));
                }),
                Row::SkippedTitle => line(ui, &mut |ui| {
                    let title = count(s.skipped.len(), "{n} file could not be searched", "{n} files could not be searched");
                    ui.label(egui::RichText::new(title).font(theme::semibold(13.0)));
                }),
                Row::Skipped(i) => line(ui, &mut |ui| {
                    let Some(f) = s.skipped.get(*i) else { return };
                    ui.add_space(16.0);
                    let text = format!("{}: {}", shown(&f.path, &s.asked_folder), why(&f.why));
                    widgets::label_ltr_truncated(ui, text.as_str(), theme::regular(12.5), t.text_muted).on_hover_text(text.as_str());
                }),
            }
        }
    });
    if let Some((_, unfolded)) = fold.and_then(|i| s.found.get_mut(i)) {
        *unfolded = !*unfolded;
    }
    choice
}

/// Check boxes side by side, as many on a line as fit whole: a wrapping layout would break the
/// last one's label instead. Returns whether one was changed.
fn options(ui: &mut egui::Ui, boxes: &mut [(&mut bool, &str)]) -> bool {
    let spacing = ui.spacing();
    let (gap, side) = (spacing.item_spacing.x, spacing.icon_width + spacing.icon_spacing + 4.0);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let room = ui.available_width();
    let mut changed = false;
    let mut rest = boxes;
    while !rest.is_empty() {
        let mut used = 0.0;
        let fit = rest.iter().take_while(|(_, label)| {
            used += side + widgets::text_width(ui, label, &font) + gap;
            used - gap <= room
        });
        let fit = fit.count().max(1);
        let (line, others) = std::mem::take(&mut rest).split_at_mut(fit);
        ui.horizontal(|ui| {
            for (on, label) in line {
                changed |= ui.add(widgets::checkbox(on, *label)).changed();
            }
        });
        rest = others;
    }
    changed
}

fn folder_button(ui: &mut egui::Ui) {
    if !cfg!(target_arch = "wasm32") && ui.button(tl!("Search in a folder…")).clicked() {
        ASKED.set(true);
        ui.ctx().request_repaint();
    }
}

/// What the find bar's options offer of the folder search: its option, and its window.
pub(crate) fn find_options(ui: &mut egui::Ui, find: &mut Find) {
    let mut ignore = ignores_marks(&find.query);
    if ui.add(widgets::checkbox(&mut ignore, tl!("Ignore accents"))).changed() {
        CHOICE.set(Some(ignore));
        // Search again with the new option.
        find.case_query.clear();
    }
    folder_button(ui);
}

/// The Search panel in the Nexus layout: [`crate::search_ui::panel`] with the option to ignore
/// accents among the others, and the folder search under them.
pub(crate) fn panel(ui: &mut egui::Ui, t: &Tokens, view: &mut crate::canvas::DocView, pages: usize) {
    widgets::begin_dialog(ui);
    let searched = view.texts.len().saturating_add(view.text_failed.len());
    let Some(find) = view.find.as_mut() else { return };
    find.in_panel = true;
    find.set_strict(false);
    let l = ui.label(egui::RichText::new(tl!("What word or phrase would you like to search for?")).color(t.text_muted));
    let field = widgets::line(&mut find.query).id(egui::Id::unique("search-panel-input")).hint_text(tl!("Search")).desired_width(f32::INFINITY);
    let r = ui.add(field).accessible_name(tl!("Search")).labelled_by(l.id);
    widgets::focus_selecting_all(ui, &r, &find.query, &mut find.focus);
    let mut ignore = ignores_marks(&find.query);
    let shown = ignore;
    let changed = options(
        ui,
        &mut [
            (&mut find.whole_words, tl!("Whole words only")),
            (&mut find.case_sensitive, tl!("Case-sensitive")),
            (&mut ignore, tl!("Ignore accents")),
        ],
    );
    if ignore != shown {
        CHOICE.set(Some(ignore));
    }
    if changed {
        find.case_query.clear();
    }
    folder_button(ui);
    if find.query != find.case_query {
        view.rerun_find();
    }
    let Some(find) = view.find.as_ref() else { return };
    ui.add_space(6.0);
    let of = [("s", searched.to_string()), ("p", pages.to_string())];
    let of: Vec<(&str, &str)> = of.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut said = match find.matches.len() {
        _ if find.query.trim().is_empty() => String::new(),
        0 if searched < pages => crate::i18n::fmt(tl!("Searching… {s} of {p} pages"), &of),
        n => count(n, "{n} match", "{n} matches"),
    };
    if !find.matches.is_empty() && searched < pages {
        said.push_str(&crate::i18n::fmt(tl!(" (searching… {s} of {p} pages)"), &of));
    }
    ui.label(egui::RichText::new(said).font(theme::semibold(12.5)));
    ui.add_space(4.0);
    let (mut go, mut last_page) = (None, None);
    for (i, (page, range)) in find.matches.iter().enumerate().take(2000) {
        let Some(text) = view.texts.get(page) else { continue };
        if last_page.replace(*page) != Some(*page) {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(page_name(*page)).small().color(t.text_faint));
        }
        let mut job = LayoutJob::default();
        excerpt(&mut job, &pdfcraft_engine::nexus_folder_search::hit(text, *page, 0, range), t);
        let selected = find.current == Some(i);
        if ui.add(egui::Button::selectable(selected, job).truncate()).on_hover_text(tl!("Go to this result")).clicked() {
            go = Some(i);
        }
    }
    if let Some(i) = go {
        view.go_to_match(i);
    }
}

#[cfg(test)]
#[path = "nexus_folder_search_tests.rs"]
mod tests;
