//! NexusOffice: a phrase searched for in every PDF of a folder.
//!
//! [`run`] walks the folder, reads the files on a few threads and hands each result to the caller
//! as it comes, so a window can list them while the search goes on. A folder can hold anything:
//! the number of files, their size, the pages of one and the matches kept are capped
//! ([`Limits`]), a cap that was met is reported ([`Summary::met`]), and links to other folders are
//! not followed, so a loop of links can't keep it going. A file that can't be searched never
//! stops the others; it is reported with the reason.
//!
//! [`find`] is the matching, also used for one page in the window: the find bar's rules, with
//! letters written as one character or with combining marks taken as the same, and optionally
//! with the marks ignored ("hoa don" finds "hóa đơn").

use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use pdfcraft_render::{OpenError, PageRenderer, PageText, RenderConfig, RenderRequest, RequestKind, inspect};

/// What to look for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub case_sensitive: bool,
    pub whole_words: bool,
    /// Letters match whatever marks they carry: "hoa don" finds "hóa đơn" and the other way round.
    pub ignore_marks: bool,
}

/// How much one search may read and keep.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// PDF files searched.
    pub files: usize,
    /// Files and folders looked at to find them.
    pub entries: usize,
    /// Bytes of one file.
    pub file_bytes: u64,
    /// Bytes of all files.
    pub total_bytes: u64,
    /// Pages of one file.
    pub pages: usize,
    /// Matches listed for one file (all of its matches are counted).
    pub hits_per_file: usize,
    /// Matches listed for all files; the search stops there.
    pub hits: usize,
    /// How long it may take, for callers that have to wait for it.
    pub time: Option<Duration>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            files: 5_000,
            entries: 200_000,
            file_bytes: 512 << 20,
            total_bytes: 20 << 30,
            pages: 10_000,
            hits_per_file: 200,
            hits: 5_000,
            time: None,
        }
    }
}

/// A cap that was met: part of the folder was not searched, or part of the matches not listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Met {
    /// [`Limits::files`]: the folder has more PDF files.
    Files,
    /// [`Limits::entries`]: the folder has more files and folders than were looked at.
    Entries,
    /// [`Limits::total_bytes`].
    Bytes,
    /// [`Limits::hits`].
    Hits,
    /// [`Limits::time`].
    Time,
}

impl Met {
    /// The name tools report it by.
    pub fn code(self) -> &'static str {
        match self {
            Met::Files => "files",
            Met::Entries => "entries",
            Met::Bytes => "bytes",
            Met::Hits => "matches",
            Met::Time => "time",
        }
    }
}

/// One match: where it is and the words around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// 0-based page.
    pub page: usize,
    /// Which of the page's matches this is, from 0.
    pub nth: usize,
    pub before: String,
    pub text: String,
    pub after: String,
}

/// The matches of one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    /// All the matches; `hits` lists at most [`Limits::hits_per_file`].
    pub count: usize,
    pub hits: Vec<Hit>,
}

/// Why a file (or folder) was not searched, or not all of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Password,
    /// No page has text: scanned pages, mostly.
    NoText,
    /// Not a PDF that can be read, and what is wrong.
    Damaged(String),
    TooLarge,
    /// The caller may not read it: a link that leads out of the folders it was given.
    NotAllowed,
    /// The system would not give the file or folder.
    Unreadable(String),
    /// This many pages could not be read, or are past [`Limits::pages`]; the others were searched.
    SomePages(usize),
}

impl Why {
    /// The name tools report it by.
    pub fn code(&self) -> &'static str {
        match self {
            Why::Password => "password",
            Why::NoText => "no_text",
            Why::Damaged(_) => "damaged",
            Why::TooLarge => "too_large",
            Why::NotAllowed => "not_allowed",
            Why::Unreadable(_) => "unreadable",
            Why::SomePages(_) => "some_pages",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub path: PathBuf,
    pub why: Why,
}

/// What happens while [`run`] goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The folder was walked: this many files will be searched.
    Listed(usize),
    /// Another file was finished with.
    Searched,
    Found(Found),
    Skipped(Skipped),
}

/// How a search ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Files finished with, searched or skipped.
    pub files: usize,
    /// All the matches counted.
    pub count: usize,
    /// The caps that were met, each once.
    pub met: Vec<Met>,
    /// Stopped by the caller.
    pub cancelled: bool,
}

/// Characters of context kept on each side of a match.
const CONTEXT: usize = 48;
/// Folders inside folders followed.
const MAX_DEPTH: usize = 64;

// ---- matching -----------------------------------------------------------------------------------

fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// `s` with its letters as single characters, or without their marks.
fn normal(s: &str, ignore_marks: bool) -> Cow<'_, str> {
    if s.is_ascii() {
        return Cow::Borrowed(s);
    }
    if !ignore_marks {
        return ComposingNormalizerBorrowed::new_nfc().normalize(s);
    }
    let plain = DecomposingNormalizerBorrowed::new_nfd().normalize(s);
    let letters = plain.chars().filter(|c| !is_mark(*c)).map(|c| match c {
        'đ' => 'd',
        'Đ' => 'D',
        c => c,
    });
    Cow::Owned(letters.collect())
}

/// Whether `text` has a letter that ignoring marks would change ("hóa", "đi").
pub fn has_marks(text: &str) -> bool {
    normal(text, true) != normal(text, false)
}

/// The page with the marks that are glyphs of their own put on the letter before them, and its
/// letters as [`normal`] writes them. Every glyph keeps its place, a moved mark as an empty one.
fn normal_page(page: &PageText, ignore_marks: bool) -> Cow<'_, PageText> {
    // Ready-made letters need no work unless their marks are ignored: most pages, on each key typed.
    if page.glyphs.iter().all(|g| g.text.is_ascii() || !ignore_marks && !g.text.chars().any(is_mark)) {
        return Cow::Borrowed(page);
    }
    let mut out = page.clone();
    let mut letter: Option<usize> = None;
    for i in 0..out.glyphs.len() {
        let Some(text) = out.glyphs.get(i).map(|g| g.text.clone()) else { break };
        if !text.is_empty() && text.chars().all(is_mark) {
            if let Some(owner) = letter.and_then(|l| out.glyphs.get_mut(l)) {
                owner.text.push_str(&text);
                if let Some(g) = out.glyphs.get_mut(i) {
                    g.text.clear();
                }
                // Drawn over its letter, so it starts no word.
                if let Some(gap) = out.space_before.get_mut(i) {
                    *gap = false;
                }
            }
            continue;
        }
        letter = Some(i);
    }
    for g in &mut out.glyphs {
        if let Cow::Owned(text) = normal(&g.text, ignore_marks) {
            g.text = text;
        }
    }
    Cow::Owned(out)
}

/// The glyph ranges of at most `limit` matches of `query` on `page`, by the find bar's rules.
pub fn find(page: &PageText, query: &Query, limit: usize) -> Vec<Range<usize>> {
    let normal_text = normal(&query.text, query.ignore_marks);
    let text = normal_page(page, query.ignore_marks);
    let mut hits = text.find_opts_limited(&normal_text, query.case_sensitive, query.whole_words, limit);
    for hit in &mut hits {
        // With the marks drawn after its last letter.
        while text.glyphs.get(hit.end).is_some_and(|g| g.text.is_empty()) && page.glyphs.get(hit.end).is_some_and(|g| !g.text.is_empty()) {
            hit.end = hit.end.saturating_add(1);
        }
    }
    hits
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The match `at` on `page`, the `nth` of the page numbered `number`, with the words around it.
pub fn hit(page: &PageText, number: usize, nth: usize, at: &Range<usize>) -> Hit {
    let context = |range: Range<usize>| page.text_of(range);
    let (before, after) =
        (context(at.start.saturating_sub(CONTEXT)..at.start), context(at.end..at.end.saturating_add(CONTEXT).min(page.glyphs.len())));
    // A space beside the match is a glyph of its own, or a gap the text of a range leaves out.
    let gap =
        |i: usize| page.space_before.get(i).copied().unwrap_or(false) || i.checked_sub(1).is_some_and(|p| page.line_of.get(p) != page.line_of.get(i));
    let space_before = gap(at.start) || before.ends_with(char::is_whitespace);
    let space_after = gap(at.end) || after.starts_with(char::is_whitespace);
    let mut before = flat(&before);
    let mut after = flat(&after);
    if !before.is_empty() && space_before {
        before.push(' ');
    }
    if !after.is_empty() && space_after {
        after.insert(0, ' ');
    }
    Hit { page: number, nth, before, text: flat(&context(at.clone())), after }
}

// ---- one file -----------------------------------------------------------------------------------

fn read(path: &Path, max: u64) -> Result<Vec<u8>, Why> {
    use std::io::Read;
    let refused = |e: std::io::Error| Why::Unreadable(e.to_string());
    let file = std::fs::File::open(path).map_err(refused)?;
    let meta = file.metadata().map_err(refused)?;
    if meta.len() > max {
        return Err(Why::TooLarge);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(meta.len()).unwrap_or(0));
    file.take(max.saturating_add(1)).read_to_end(&mut bytes).map_err(refused)?;
    if bytes.len() as u64 > max { Err(Why::TooLarge) } else { Ok(bytes) }
}

/// Searches one file: its matches, and what of it was not searched. `None` when stopped.
fn search_file(path: &Path, query: &Query, limits: &Limits, stop: &dyn Fn() -> bool) -> Option<(Option<Found>, Option<Why>)> {
    let bytes = match read(path, limits.file_bytes) {
        Ok(bytes) => Arc::new(bytes),
        Err(why) => return Some((None, Some(why))),
    };
    let pages = match inspect(bytes.clone(), None) {
        Ok(info) => info.pages.len(),
        Err(OpenError::NeedsPassword | OpenError::WrongPassword) => return Some((None, Some(Why::Password))),
        Err(e) => return Some((None, Some(Why::Damaged(e.to_string())))),
    };
    let mut renderer = PageRenderer::new(bytes, RenderConfig::default());
    let mut found = Found { path: path.to_path_buf(), count: 0, hits: Vec::new() };
    let mut unread = pages.saturating_sub(limits.pages);
    let mut any_text = false;
    for number in 0..pages.min(limits.pages) {
        if stop() {
            return None;
        }
        let page = renderer.render(RenderRequest { page: number, kind: RequestKind::Text, tile: None, scale: 1.0, tag: 0, preview: false });
        let text = match (page.error, page.text) {
            (None, text) => text.unwrap_or_default(),
            (Some(_), _) => {
                unread = unread.saturating_add(1);
                continue;
            }
        };
        any_text |= text.glyphs.iter().any(|g| !g.text.trim().is_empty());
        for (nth, at) in find(&text, query, usize::MAX).iter().enumerate() {
            found.count = found.count.saturating_add(1);
            if found.hits.len() < limits.hits_per_file {
                found.hits.push(hit(&text, number, nth, at));
            }
        }
    }
    let why = if unread > 0 {
        Some(Why::SomePages(unread))
    } else if !any_text {
        Some(Why::NoText)
    } else {
        None
    };
    Some(((found.count > 0).then_some(found), why))
}

// ---- the folder ---------------------------------------------------------------------------------

#[derive(Default)]
struct Listing {
    files: Vec<PathBuf>,
    skipped: Vec<Skipped>,
    met: Vec<Met>,
}

/// The PDF files of `folder`, those of a folder before its subfolders', by name.
fn list(folder: &Path, subfolders: bool, limits: &Limits, allowed: &dyn Fn(&Path) -> bool, stop: &dyn Fn() -> bool) -> Listing {
    let mut out = Listing::default();
    let mut waiting = vec![(folder.to_path_buf(), 0usize)];
    let (mut seen, mut bytes) = (0usize, 0u64);
    while let Some((dir, depth)) = waiting.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                out.skipped.push(Skipped { path: dir, why: Why::Unreadable(e.to_string()) });
                continue;
            }
        };
        let (mut files, mut folders) = (Vec::new(), Vec::new());
        for entry in entries {
            if stop() {
                return out;
            }
            seen = seen.saturating_add(1);
            if seen > limits.entries {
                out.met.push(Met::Entries);
                waiting.clear();
                break;
            }
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            let is_pdf = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
            if kind.is_dir() {
                if subfolders && depth < MAX_DEPTH {
                    folders.push(path);
                } else if subfolders {
                    out.met.push(Met::Entries);
                }
            } else if is_pdf && std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
                // A link to a file is that file; a link to a folder is never entered.
                files.push(path);
            }
        }
        files.sort();
        folders.sort();
        for path in files {
            if !allowed(&path) {
                out.skipped.push(Skipped { path, why: Why::NotAllowed });
                continue;
            }
            if out.files.len() >= limits.files {
                out.met.push(Met::Files);
                return out;
            }
            bytes = bytes.saturating_add(std::fs::metadata(&path).map_or(0, |m| m.len()));
            if bytes > limits.total_bytes {
                out.met.push(Met::Bytes);
                return out;
            }
            out.files.push(path);
        }
        waiting.extend(folders.into_iter().rev().map(|f| (f, depth.saturating_add(1))));
    }
    out
}

/// Searches the PDF files of `folder` (and its subfolders). `tell` hears of each file as it is
/// done, in no fixed order; `allowed` says which files may be read; setting `cancel` stops at the
/// next page.
pub fn run(
    folder: &Path,
    subfolders: bool,
    query: &Query,
    limits: &Limits,
    allowed: &dyn Fn(&Path) -> bool,
    cancel: &AtomicBool,
    tell: &mut dyn FnMut(Event),
) -> Summary {
    let end = limits.time.and_then(|t| Instant::now().checked_add(t));
    let late = || end.is_some_and(|end| Instant::now() >= end);
    let stop = || cancel.load(Ordering::Relaxed) || late();
    let Listing { files, skipped, mut met } = list(folder, subfolders, limits, allowed, &stop);
    tell(Event::Listed(files.len()));
    for s in skipped {
        tell(Event::Skipped(s));
    }
    let mut summary = Summary::default();
    let workers = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get).saturating_sub(1).clamp(1, 4).min(files.len());
    // Set when enough matches are listed: the threads stop as for a cancel.
    let enough = AtomicBool::new(false);
    let next = AtomicUsize::new(0);
    let mut listed = 0usize;
    std::thread::scope(|scope| {
        let (send, results) = mpsc::sync_channel(workers);
        for _ in 0..workers {
            let (send, files, next, enough, stop) = (send.clone(), &files, &next, &enough, &stop);
            scope.spawn(move || {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if stop() || enough.load(Ordering::Relaxed) {
                        return;
                    }
                    // A file that breaks the reader is one that can't be searched, not the end of the search.
                    let read = std::panic::AssertUnwindSafe(|| search_file(path, query, limits, stop));
                    let result = std::panic::catch_unwind(read).unwrap_or(Some((None, Some(Why::Damaged(String::new())))));
                    let Some(result) = result else { return };
                    if send.send((path, result)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        for (path, (found, why)) in results {
            if enough.load(Ordering::Relaxed) {
                continue;
            }
            summary.files = summary.files.saturating_add(1);
            if let Some(mut found) = found {
                summary.count = summary.count.saturating_add(found.count);
                let room = limits.hits.saturating_sub(listed);
                if found.hits.len() >= room {
                    found.hits.truncate(room);
                    // The last file's matches may just fit: only what is left out counts as met.
                    if summary.files < files.len() || found.hits.len() < found.count.min(limits.hits_per_file) {
                        met.push(Met::Hits);
                    }
                    enough.store(true, Ordering::Relaxed);
                }
                listed = listed.saturating_add(found.hits.len());
                tell(Event::Found(found));
            }
            if let Some(why) = why {
                tell(Event::Skipped(Skipped { path: path.clone(), why }));
            }
            tell(Event::Searched);
        }
    });
    summary.cancelled = cancel.load(Ordering::Relaxed);
    if !summary.cancelled && !enough.load(Ordering::Relaxed) && late() && (summary.files < files.len() || files.is_empty()) {
        met.push(Met::Time);
    }
    met.sort_unstable();
    met.dedup();
    summary.met = met;
    summary
}

#[cfg(test)]
mod tests;
