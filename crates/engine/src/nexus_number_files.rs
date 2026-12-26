//! NexusOffice: page numbers that run on through several PDF files.
//!
//! [`pages`] reads how many pages a file has, [`spans`] shares the numbers out, and [`run`]
//! writes a numbered copy of each file to a folder. Nothing that exists is replaced: neither the
//! files read nor what the folder already holds. A file that can't be done keeps its numbers, so
//! the others carry the ones that were shown before, and is reported with the reason.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pdfcraft_render::{OpenError, inspect};

use crate::{Edit, HeaderFooter, Session};

/// Files numbered in one go.
pub const MAX_FILES: usize = 1000;
/// Bytes of one file.
pub const MAX_BYTES: u64 = 512 << 20;
/// Characters of a prefix or suffix.
pub const MAX_AFFIX: usize = 128;
/// Digits a number can be filled up to.
pub const MAX_DIGITS: u8 = 12;
/// The largest first number: as many digits as a number can be filled up to.
pub const MAX_START: u64 = 999_999_999_999;

/// How the numbers look and where they go.
#[derive(Clone, Debug, PartialEq)]
pub struct Numbering {
    pub prefix: String,
    pub suffix: String,
    pub start: u64,
    /// Filled with zeros up to this many digits.
    pub digits: u8,
    /// Left, centre and right of the header, then of the footer (as [`HeaderFooter::text`]).
    pub place: usize,
    pub font: crate::FontFamily,
    pub font_size: f64,
}

impl Default for Numbering {
    /// Six digits at the bottom right.
    fn default() -> Self {
        Self { prefix: String::new(), suffix: String::new(), start: 1, digits: 6, place: 5, font: crate::FontFamily::Helvetica, font_size: 9.0 }
    }
}

/// Why the settings can't be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// The prefix or suffix is longer than [`MAX_AFFIX`].
    TooLong,
    /// The prefix or suffix has a character that ends the line, or another control character.
    ControlCharacter,
    /// No font at hand draws this character.
    Undrawable(char),
}

impl Numbering {
    /// `number` as it is written on a page.
    pub fn text(&self, number: u64) -> String {
        format!("{}{number:0width$}{}", self.prefix, self.suffix, width = usize::from(self.digits.clamp(1, MAX_DIGITS)))
    }

    /// What is wrong with the settings, if anything.
    pub fn problem(&self) -> Option<Unusable> {
        for affix in [&self.prefix, &self.suffix] {
            if affix.chars().count() > MAX_AFFIX {
                return Some(Unusable::TooLong);
            }
            if affix.chars().any(char::is_control) {
                return Some(Unusable::ControlCharacter);
            }
        }
        self.settings(1).first_undrawable().map(Unusable::Undrawable)
    }

    fn settings(&self, first: u64) -> HeaderFooter {
        let mut out = HeaderFooter { font: self.font, font_size: self.font_size, margins: [36.0; 4], ..HeaderFooter::default() };
        let digits = self.digits.clamp(1, MAX_DIGITS);
        if let Some(text) = out.text.get_mut(self.place) {
            let [prefix, suffix] = [&self.prefix, &self.suffix].map(|a| pdfcraft_edit::escape_affix(a));
            *text = format!("<<Bates Number~#{digits}#{first}#{prefix}#{suffix}>>");
        }
        out
    }
}

/// Why a file was not numbered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Password,
    /// It is signed: a changed copy would no longer be what was signed.
    Signed,
    /// Its owner doesn't allow changes.
    Restricted,
    /// Not a PDF that can be read, and what is wrong.
    Damaged(String),
    NoPages,
    TooLarge,
    Unreadable(String),
    /// It has another number of pages than when the numbers were shared out.
    Changed,
    Failed(String),
    /// The copy could not be written.
    Unwritable(String),
}

/// The numbers of one file's pages, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub first: u64,
    pub last: u64,
}

/// The numbers of files with so many pages, one after the other from `start`; `None` for a file
/// that can't be numbered (it takes no numbers) and for one past the largest number.
pub fn spans(start: u64, pages: &[Option<usize>]) -> Vec<Option<Span>> {
    let mut next = Some(start);
    pages
        .iter()
        .map(|pages| {
            let more = pages.and_then(|n| u64::try_from(n).ok()?.checked_sub(1))?;
            let first = next?;
            let last = first.checked_add(more);
            next = last.and_then(|l| l.checked_add(1));
            Some(Span { first, last: last? })
        })
        .collect()
}

fn read(path: &Path) -> Result<Arc<Vec<u8>>, Fault> {
    let refused = |e: std::io::Error| Fault::Unreadable(e.to_string());
    let file = std::fs::File::open(path).map_err(refused)?;
    let size = file.metadata().map_err(refused)?.len();
    if size > MAX_BYTES {
        return Err(Fault::TooLarge);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    file.take(MAX_BYTES.saturating_add(1)).read_to_end(&mut bytes).map_err(refused)?;
    if bytes.len() as u64 > MAX_BYTES { Err(Fault::TooLarge) } else { Ok(Arc::new(bytes)) }
}

fn not_opened(e: &OpenError) -> Fault {
    match e {
        OpenError::NeedsPassword | OpenError::WrongPassword => Fault::Password,
        e => Fault::Damaged(e.to_string()),
    }
}

/// How many pages the file has.
pub fn pages(path: &Path) -> Result<usize, Fault> {
    let bytes = read(path)?;
    let info = std::panic::catch_unwind(|| inspect(bytes, None)).map_err(|_| Fault::Damaged(String::new()))?.map_err(|e| not_opened(&e))?;
    if info.pages.is_empty() { Err(Fault::NoPages) } else { Ok(info.pages.len()) }
}

/// The numbered copy of `path`, whose pages take the numbers of `span`.
fn number(path: &Path, numbering: &Numbering, span: Span) -> Result<Arc<Vec<u8>>, Fault> {
    let bytes = read(path)?;
    let mut session = Session::new();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let id = session.open(name, None, bytes, None).map_err(|e| not_opened(&e))?;
    let doc = session.get(id).ok_or_else(|| Fault::Failed(String::new()))?;
    if doc.is_signed() {
        return Err(Fault::Signed);
    }
    if !doc.allows_modification() {
        return Err(Fault::Restricted);
    }
    let count = doc.info.pages.len();
    if u64::try_from(count).ok() != span.last.checked_sub(span.first).and_then(|n| n.checked_add(1)) {
        return Err(Fault::Changed);
    }
    let edit = Edit::AddHeaderFooter { pages: (0..count).collect(), settings: numbering.settings(span.first), replace: false };
    session.apply(id, edit).map_err(|e| Fault::Failed(e.to_string()))?;
    session.save_full_bytes(id).map_err(|e| Fault::Failed(e.to_string()))
}

/// Writes `bytes` to a new file in `folder`: `name`, or `name (2)` and so on when that is taken.
fn write_new(folder: &Path, name: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    for n in 1..10_000u32 {
        let path = folder.join(if n == 1 { format!("{stem}.pdf") } else { format!("{stem} ({n}).pdf") });
        // Fails on whatever has the name, so another program's file isn't replaced either.
        let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        if let Err(e) = written {
            // Ours, and half of a file: a full disk leaves nothing that looks finished.
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// Numbers each of `files` and writes the copies to `folder`. `tell` hears of each file (its place
/// in the list) as it is done, in order; setting `cancel` stops before the next one, and the
/// copies written so far stay. Returns whether every file was come to.
pub fn run(
    files: &[(PathBuf, Span)],
    numbering: &Numbering,
    folder: &Path,
    cancel: &AtomicBool,
    tell: &mut dyn FnMut(usize, Result<PathBuf, Fault>),
) -> bool {
    for (i, (path, span)) in files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let done = std::panic::catch_unwind(|| number(path, numbering, *span)).unwrap_or_else(|_| Err(Fault::Failed(String::new())));
        let done = done.and_then(|bytes| {
            let name = path.file_name().map_or(path.as_path(), Path::new);
            write_new(folder, name, &bytes).map_err(|e| Fault::Unwritable(e.to_string()))
        });
        tell(i, done);
    }
    true
}

#[cfg(test)]
mod tests;
