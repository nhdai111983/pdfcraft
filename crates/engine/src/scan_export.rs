//! NexusOffice: Export a PDF with its scanned pages read on the way. A page that is a picture of a
//! page has no words to export; [`OfficeJob`] recognizes them and puts paragraphs and tables in the
//! exported file instead of the picture. The document itself never changes: the job works on a copy
//! of its bytes, on any thread.
//!
//! Everything is laid out in the frame of the straightened picture the engine read, so lines are
//! level. The engine's lines become rows, cut where a printed line or a wide gap stands between two
//! words; rows that run on become paragraphs; and the ruled lines found in the picture go to the
//! exporter with them, which reads drawn tables from ruled lines as it does on any other page.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdfcraft_export::{Block, Page};
use pdfcraft_forms::detect::raster;
use pdfcraft_ocr::{OcrError, RecognizeOptions, Recognizer, Shows};

use crate::compare::{OfficeExport, OfficeFormat};
use crate::ocr::{Line, OcrImage, OcrJob, OcrSettings, OcrShot, Recognizers, SHEET, Word};
use crate::{DocId, Session};

/// Most words one export recognizes; the pages after that are left as pictures, with the reason.
const MAX_WORDS: usize = 500_000;
/// Most rows of one page that are joined into paragraphs or compared with its lines; a page of
/// more keeps one paragraph a row.
const MAX_ROWS: usize = 3_000;
/// Most ruled lines of one page that are compared with its words.
const MAX_LINES: usize = 1_000;
/// The resolution ruled lines are looked for at (pixels per point): finer only costs time.
const LINE_SCALE: f64 = 150.0 / 72.0;
/// Words lower than this (points) are specks.
const SPECK: f64 = 2.0;
/// A gap between two words wider than this many times their size separates columns.
const COLUMN_GAP: f64 = 2.0;
/// Sizes this close to the body text's (as a fraction of it) are the body text's: measured off the
/// ink, the size of one line is a little different from the next.
const SAME_SIZE: f64 = 0.2;
/// A page with a longer side than this many points (22 inches, the largest a word processor's page
/// can be) is laid out as a sheet: its box is most often the picture's size in pixels, and its
/// letters would be as many times too large.
const LARGEST: f64 = 1584.0;
/// Most table cells of one page that are read again as numbers (three short readings each).
const MAX_REREAD: usize = 40;
/// How large the letters of a cell are made for that, in pixels to the font size.
const REREAD_SIZE: f64 = 46.0;

/// What was recognized for one export.
#[derive(Default)]
pub(crate) struct Reading {
    pub(crate) pages: BTreeMap<usize, ScannedPage>,
    /// The pages that gave no words, each with the reason.
    pub(crate) failed: Vec<(usize, String)>,
    /// The language they were read in, for a document that names none.
    pub(crate) language: Option<String>,
}

/// The words of a scanned page, laid out for the exporters.
pub(crate) struct ScannedPage {
    blocks: Vec<Block>,
    rules: Vec<[f64; 4]>,
    width: f64,
    height: f64,
    /// The picture lay on its side: the page is as wide as it was high.
    turned: bool,
}

/// An export that recognizes the text of scanned pages first ([`Session::office_job`]).
pub struct OfficeJob {
    name: String,
    bytes: Arc<Vec<u8>>,
    password: Option<String>,
    javascript: bool,
    format: OfficeFormat,
    settings: OcrSettings,
}

impl Session {
    /// Capture what exporting document `id` with its scanned pages read by `settings` needs. The
    /// caller has checked that the document may be copied.
    pub fn office_job(&self, id: DocId, format: OfficeFormat, settings: OcrSettings) -> Option<OfficeJob> {
        let doc = self.get(id)?;
        Some(OfficeJob {
            name: doc.name.clone(),
            bytes: doc.bytes.clone(),
            password: doc.password.clone(),
            javascript: self.javascript(),
            format,
            // What decides which pages are read is the export's own rule (`scanned_pages`), and a
            // level picture is what the layout needs.
            settings: OcrSettings {
                skip_text_pages: true,
                native_text_only: true,
                skip_text_files: false,
                force_ocr: false,
                deskew: true,
                region: None,
                output_mode: Default::default(),
                ..settings
            },
        })
    }
}

impl OfficeJob {
    /// Read the scanned pages and export. `progress(done, total)` is called before each page and
    /// once more before the file is made; returning `false` stops, and nothing is made (`Ok(None)`).
    pub fn run(self, recognizers: &Recognizers, mut progress: impl FnMut(usize, usize) -> bool) -> Result<Option<OfficeExport>, String> {
        let mut session = Session::new();
        // Before the open: open-time (XFA) scripts read it there.
        session.set_javascript(self.javascript);
        let id = session.open(&self.name, None, self.bytes, self.password.as_deref()).map_err(|e| e.to_string())?;
        let doc = session.get(id).ok_or("the document could not be read")?;
        let scanned = doc.scanned_pages();
        let mut reading = Reading::default();
        if !scanned.is_empty() {
            let job = session.ocr_job(id, &scanned, self.settings.clone()).ok_or("the document could not be read")?;
            match read(job, recognizers, &mut progress) {
                Some(found) => reading = found,
                None => return Ok(None),
            }
            // The engine's codes are the start of language tags; two at once name the first.
            reading.language = self.settings.language.split('+').next().filter(|_| !reading.pages.is_empty()).map(str::to_string);
        }
        if !progress(scanned.len(), scanned.len()) {
            return Ok(None);
        }
        Ok(Some(doc.export_office_reading(self.format, reading)))
    }
}

/// Read `job`'s pages; `None` when `progress` stopped it.
fn read(job: OcrJob, recognizers: &Recognizers, progress: &mut impl FnMut(usize, usize) -> bool) -> Option<Reading> {
    let mut steps = job.steps();
    let mut out = Reading::default();
    let mut words = 0usize;
    loop {
        if !progress(steps.done(), steps.total()) {
            return None;
        }
        let shot = match steps.next_page() {
            None => return Some(out),
            Some(Ok(shot)) => shot,
            Some(Err(skipped)) => {
                out.failed.push((skipped.page, skipped.skipped.unwrap_or_default()));
                continue;
            }
        };
        let page = shot.page;
        if words >= MAX_WORDS {
            out.failed.push((page, format!("the export has reached {MAX_WORDS} recognized words")));
            continue;
        }
        // A recognizer that panics costs its page, not the export.
        match crate::guard(|| scanned_page(&shot, recognizers)).unwrap_or_else(Err) {
            Ok((read, n)) => {
                words = words.saturating_add(n);
                out.pages.insert(page, read);
            }
            Err(why) => out.failed.push((page, why)),
        }
    }
}

/// Recognize one page and lay out its words; and how many there are.
fn scanned_page(shot: &OcrShot, recognizers: &Recognizers) -> Result<(ScannedPage, usize), String> {
    let image = shot.image().ok_or("the page has no picture")?;
    let (scale, turned) = shot.frame();
    if !(scale.is_finite() && scale > 0.0) {
        return Err("the page has no size".into());
    }
    let size = shot.size();
    let longest = size[0].max(size[1]);
    let shrink = if longest > LARGEST { f64::from(SHEET) / longest } else { 1.0 };
    let (scale, size) = (scale / shrink, size.map(|v| v * shrink));
    let rules = ruled_lines(image, scale);
    let clear = without_lines(image, &rules, scale);
    let lines = shot.recognize(recognizers, clear.as_ref().unwrap_or(image))?;
    let words = lines.iter().map(|l| l.words.len()).sum();
    let image = clear.as_ref().unwrap_or(image);
    let engine = std::iter::once(&recognizers.primary).chain(&recognizers.secondary).find(|r| r.reads_numbers());
    let reread = |rect: [f64; 4], size: f64| number_in(image, rect, size, engine?.as_ref(), shot.language());
    let shown = [f64::from(image.width()) / scale, f64::from(image.height()) / scale];
    let page = lay_out(&lines, &rules, scale, shown, if turned { [size[1], size[0]] } else { size }, turned, &reread);
    if page.blocks.is_empty() { Err("no text was found".into()) } else { Ok((page, words)) }
}

/// One line of text, or the part of one in a column or a table cell.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    text: String,
    /// [x0, y0, x1, y1] in points, y up.
    rect: [f64; 4],
    size: f64,
    /// Whether it is the whole of the engine's line.
    whole: bool,
}

/// The words of `lines` and the ruled lines of a picture of `shown` points, read at `scale` pixels per
/// point, on a page of `[width, height]` points. `reread` reads the number in a box of the picture
/// whose letters are of a size, both in pixels.
fn lay_out(
    lines: &[Line],
    rules: &[[f64; 4]],
    scale: f64,
    shown: [f64; 2],
    [width, height]: [f64; 2],
    turned: bool,
    reread: &dyn Fn([f64; 4], f64) -> Option<String>,
) -> ScannedPage {
    // Straightening can grow the picture around the page: both have one centre.
    let (left, top) = ((shown[0] - width) / 2.0, (shown[1] - height) / 2.0);
    let on_page = |[x0, y0, x1, y1]: [f64; 4]| [x0 - left, height - (y1 - top), x1 - left, height - (y0 - top)];
    let rules: Vec<[f64; 4]> = rules.iter().copied().map(on_page).collect();
    let upright: Vec<[f64; 4]> = rules.iter().filter(|r| r[3] - r[1] > r[2] - r[0]).take(MAX_LINES).copied().collect();
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        let words: Vec<(String, [f64; 4])> = line
            .words
            .iter()
            .map(|w| (w, on_page(w.rect.map(|v| f64::from(v) / scale))))
            .filter(|(_, r)| r.iter().all(|v| v.is_finite()) && r[2] > r[0] && r[3] > r[1])
            // A dash is as low as a speck.
            .filter(|(w, r)| r[3] - r[1] >= SPECK || !w.text.contains(char::is_alphanumeric))
            .filter_map(|(w, r)| Some((clean(w, r, &upright)?, r)))
            .collect();
        rows.extend(cut(&words, &upright));
    }
    let body = level_sizes(&mut rows);
    let zones = drawn_grids(&rules);
    for (i, [x0, y0, x1, y1]) in number_cells(&rows, &zones, &upright) {
        let Some(row) = rows.get_mut(i) else { continue };
        let rect = [x0 + left, height - y1 + top, x1 + left, height - y0 + top].map(|v| v * scale);
        if let Some(number) = reread(rect, row.size * scale) {
            row.text = number;
        }
    }
    ScannedPage { blocks: paragraphs(rows, &zones, body), rules, width, height, turned }
}

/// A word's text without the printed line beside it read as a letter; `None` when nothing is left.
fn clean(word: &Word, rect: [f64; 4], upright: &[[f64; 4]]) -> Option<String> {
    const LINES: [char; 7] = ['|', '¦', '[', ']', '{', '}', '!'];
    let text = word.text.trim();
    if text.is_empty() {
        return None;
    }
    let beside = |x: f64| upright.iter().any(|u| (u[0] - x).abs() <= 3.0 && u[1] <= rect[3] && rect[1] <= u[3]);
    let text = if text.starts_with(LINES) && beside(rect[0]) { text.trim_start_matches(LINES) } else { text };
    let text = if text.ends_with(LINES) && beside(rect[2]) { text.trim_end_matches(LINES) } else { text };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// A line's words as rows: cut where a printed line or a wide gap stands between two words.
fn cut(words: &[(String, [f64; 4])], upright: &[[f64; 4]]) -> Vec<Row> {
    let size = size_of(words);
    let mut parts: Vec<Vec<&(String, [f64; 4])>> = Vec::new();
    for word in words {
        let apart = parts.last().and_then(|p| p.last()).is_none_or(|(_, last)| {
            let (from, to) = (last[2], word.1[0]);
            let mid = (word.1[1] + word.1[3]) / 2.0;
            to - from > COLUMN_GAP * size
                // The reading order jumped back: another column's words.
                || to < last[0]
                || upright.iter().any(|u| {
                    let x = (u[0] + u[2]) / 2.0;
                    from - 1.5 <= x && x <= to + 1.5 && u[1] <= mid && mid <= u[3] && u[3] - u[1] > 1.2 * size
                })
        });
        match parts.last_mut() {
            Some(part) if !apart => part.push(word),
            _ => parts.push(vec![word]),
        }
    }
    let whole = parts.len() == 1;
    parts
        .into_iter()
        .filter_map(|part| {
            let rect = part.iter().map(|w| w.1).reduce(around)?;
            Some(Row { text: part.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" "), rect, size, whole })
        })
        .collect()
}

fn around(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// The font size of a line: the middle one of what its words' boxes, tight around their ink, say.
fn size_of(words: &[(String, [f64; 4])]) -> f64 {
    let mut sizes: Vec<f64> = words.iter().map(|(text, r)| (r[3] - r[1]) / ink_height(text)).collect();
    sizes.sort_by(f64::total_cmp);
    sizes.get(sizes.len() / 2).copied().unwrap_or(11.0).clamp(3.0, 400.0)
}

/// How high `text`'s ink is as a fraction of the font size, the marks of Vietnamese letters
/// included: "Ộ" reaches from below the line to well above a capital.
fn ink_height(text: &str) -> f64 {
    const TWO_MARKS: &str = "ấầẩẫắằẳẵếềểễốồổỗ";
    const ONE_MARK: &str = "àáảãăâèéẻẽêìíỉĩòóỏõôớờởỡùúủũứừửữỳýỷỹäëïöüñç";
    const DOT_BELOW: &str = "ạậặẹệịọộợụựỵ";
    let (mut up, mut down) = (0.0f64, 0.0f64);
    for c in text.chars() {
        let small = c.to_lowercase().next().unwrap_or(c);
        let base = if c.is_uppercase() || c.is_numeric() || "bdđfhklt!?/\\()[]{}|'\"%&@".contains(c) {
            0.7
        } else if "ij;:".contains(c) {
            0.68
        } else if c.is_alphabetic() {
            0.5
        } else {
            0.0
        };
        let marks = if TWO_MARKS.contains(small) {
            0.38
        } else if ONE_MARK.contains(small) || "ậặệộ".contains(small) {
            0.22
        } else {
            0.0
        };
        up = up.max(base + marks);
        down = down.max(if DOT_BELOW.contains(small) || "gjpqy()[]{}|,;_".contains(c) { 0.2 } else { 0.0 });
    }
    // Only dashes and dots: their ink says nothing about the size.
    if up < 0.5 { 0.93 } else { up + down }
}

/// Bring each row's size to the body text's when it is about that, else to half a point; returns the
/// body text's size (the one most of the letters are set in).
fn level_sizes(rows: &mut [Row]) -> f64 {
    let mut by: Vec<(f64, usize)> = rows.iter().map(|r| (r.size, r.text.len())).collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = by.iter().map(|e| e.1).sum::<usize>() / 2;
    let mut seen = 0;
    let middle = by.iter().find(|e| {
        seen += e.1;
        seen > half
    });
    let round = |v: f64| (v * 2.0).round() / 2.0;
    let body = round(middle.map_or(11.0, |e| e.0)).max(4.0);
    for r in rows {
        r.size = if (r.size / body - 1.0).abs() <= SAME_SIZE { body } else { round(r.size) };
    }
    body
}

/// The boxes of the drawings of lines that meet, two or more each way and more than a frame's four:
/// tables, whose rows are not lines of a paragraph.
fn drawn_grids(rules: &[[f64; 4]]) -> Vec<[f64; 4]> {
    const MEET: f64 = 3.0;
    let rules = rules.get(..MAX_LINES.min(rules.len())).unwrap_or_default();
    let flat = |r: &[f64; 4]| r[2] - r[0] >= r[3] - r[1];
    let mut left: Vec<usize> = (0..rules.len()).collect();
    let mut out = Vec::new();
    while let Some(first) = left.pop() {
        let mut group = vec![first];
        let mut k = 0;
        while let Some(a) = group.get(k).and_then(|i| rules.get(*i)) {
            let meets = |b: &[f64; 4]| flat(a) != flat(b) && a[0] <= b[2] + MEET && b[0] <= a[2] + MEET && a[1] <= b[3] + MEET && b[1] <= a[3] + MEET;
            let (near, rest): (Vec<usize>, Vec<usize>) = left.iter().partition(|i| rules.get(**i).is_some_and(meets));
            group.extend(near);
            left = rest;
            k += 1;
        }
        let members: Vec<[f64; 4]> = group.iter().filter_map(|i| rules.get(*i).copied()).collect();
        let across = members.iter().filter(|r| flat(r)).count();
        if across >= 2
            && members.len() - across >= 2
            && members.len() > 4
            && let Some(rect) = members.into_iter().reduce(around)
        {
            out.push(rect);
        }
    }
    out
}

/// Whether `text` is a number: digits and `. , % -`.
fn is_number(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit() || ".,%- ".contains(c))
}

/// The short cells of the drawn tables that were read as letters in a column of numbers ("oo" for
/// 35), as the row's place in `rows` and the box to read again. An engine reads a digit or two alone
/// in a cell worse than anything else on a page.
fn number_cells(rows: &[Row], grids: &[[f64; 4]], upright: &[[f64; 4]]) -> Vec<(usize, [f64; 4])> {
    let mut out = Vec::new();
    for g in grids {
        let mut lines: Vec<f64> = upright.iter().map(|u| (u[0] + u[2]) / 2.0).filter(|x| g[0] - 1.0 <= *x && *x <= g[2] + 1.0).collect();
        lines.sort_by(f64::total_cmp);
        let mut columns: BTreeMap<usize, Vec<(usize, &Row)>> = BTreeMap::new();
        for (i, r) in rows.iter().enumerate() {
            let (x, y) = ((r.rect[0] + r.rect[2]) / 2.0, (r.rect[1] + r.rect[3]) / 2.0);
            if g[0] < x && x < g[2] && g[1] < y && y < g[3] {
                columns.entry(lines.partition_point(|l| *l < x)).or_default().push((i, r));
            }
        }
        for (column, cells) in columns {
            let numbers = cells.iter().filter(|c| is_number(&c.1.text)).count();
            // The top cell is most often the column's name.
            let top = cells.iter().map(|c| c.1.rect[3]).fold(f64::NEG_INFINITY, f64::max);
            // Two at the least, and more than half of the others.
            if numbers < 2 || numbers * 2 <= cells.len().saturating_sub(1) {
                continue;
            }
            let from = column.checked_sub(1).and_then(|c| lines.get(c)).copied().unwrap_or(g[0]) + 1.5;
            let to = lines.get(column).copied().unwrap_or(g[2]) - 1.5;
            let short = cells.into_iter().filter(|c| c.1.rect[3] < top && c.1.text.chars().count() <= 3 && !is_number(&c.1.text));
            out.extend(short.map(|(i, r)| {
                let [x0, y0, x1, y1] = r.rect;
                (i, [(x0 - r.size).max(from).min(x0), y0 - 0.35 * r.size, (x1 + r.size).min(to).max(x1), y1 + 0.35 * r.size])
            }));
        }
    }
    out.truncate(MAX_REREAD);
    out
}

/// The number in the box `rect` of `image`, whose letters are `size` pixels large, when `engine` is
/// sure of it: read as a line of any letters and twice, larger, as a number.
fn number_in(image: &OcrImage, rect: [f64; 4], size: f64, engine: &dyn Recognizer, languages: &str) -> Option<String> {
    let px = |v: f64, most: u32| v.clamp(0.0, f64::from(most)) as u32;
    let (w, h) = (image.width(), image.height());
    let cell = crate::ocr::crop(image, px(rect[0], w), px(rect[1], h), px(rect[2].ceil(), w), px(rect[3].ceil(), h)).as_ref().and_then(on_white)?;
    let to_size = (REREAD_SIZE / size.max(1.0)).clamp(0.25, 4.0);
    let readings = [(1.0, Shows::Line), (1.5, Shows::Number), (2.0, Shows::Number)].map(|(times, shows)| {
        let words = enlarged(&cell, to_size * times)
            .and_then(|i| engine.recognize(&i, &RecognizeOptions { language: languages.to_string(), shows }))
            .unwrap_or_default();
        let mut words = words.into_iter().flat_map(|l| l.words);
        match (words.next(), words.next()) {
            (Some(one), None) => (one.text.trim().to_string(), one.confidence.unwrap_or(0.0)),
            _ => Default::default(),
        }
    });
    agreed(&readings)
}

/// The number two of the `readings` (text and confidence) are sure of, with none that is nearly as
/// sure of something else. A wrong number is worse than letters where one should be.
fn agreed(readings: &[(String, f32)]) -> Option<String> {
    const SURE: f32 = 90.0;
    const DOUBT: f32 = 80.0;
    let (text, _) = readings.iter().find(|r| r.1 >= SURE && is_number(&r.0))?;
    let twice = readings.iter().filter(|r| r.1 >= SURE && r.0 == *text).count() >= 2;
    (twice && !readings.iter().any(|r| r.1 >= DOUBT && r.0 != *text)).then(|| text.clone())
}

/// `image` in black on white with its paper's grain gone: what is left of the grain is what an
/// engine stumbles over in so small a picture. `None` when there is no ink.
fn on_white(image: &OcrImage) -> Option<OcrImage> {
    /// How much darker than the paper its grain is.
    const GRAIN: u32 = 12;
    const FAINT: u32 = 40;
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    let grey: Vec<u8> = (0..h).flat_map(|y| (0..w).filter_map(move |x| image.gray(x, y))).collect();
    let mut sorted = grey.clone();
    sorted.sort_unstable();
    let (ink, paper) = (u32::from(*sorted.first()?), u32::from(*sorted.get(sorted.len() / 2)?));
    if paper < ink + FAINT {
        return None;
    }
    let range = paper - GRAIN - ink;
    let white = |v: u8| u8::try_from((u32::from(v) - ink) * 255 / range).unwrap_or(255);
    OcrImage::new(image.width(), image.height(), grey.into_iter().flat_map(|v| [white(v), white(v), white(v), 255]).collect()).ok()
}

/// `image` `by` times as large (between its pixels, blended), with a white margin around it: an
/// engine misses letters at the edge.
fn enlarged(image: &OcrImage, by: f64) -> Result<OcrImage, OcrError> {
    const MARGIN: i64 = 20;
    let side = |v: u32| (f64::from(v) * by).ceil().max(1.0) as i64;
    let (w, h) = (side(image.width()), side(image.height()));
    let (wide, high) = (w + 2 * MARGIN, h + 2 * MARGIN);
    if wide.max(high) > i64::from(pdfcraft_ocr::MAX_SIDE) || wide.saturating_mul(high) > i64::from(pdfcraft_ocr::MAX_PIXELS) {
        return Err(OcrError::ImageTooLarge);
    }
    let at = |x: f64, y: f64| f64::from(image.gray(x as i64, y as i64).unwrap_or(255));
    let mut out = Vec::with_capacity((wide * high * 4) as usize);
    for y in -MARGIN..h + MARGIN {
        for x in -MARGIN..w + MARGIN {
            let v = if (0..w).contains(&x) && (0..h).contains(&y) {
                let (sx, sy) = ((x as f64 + 0.5) / by - 0.5, (y as f64 + 0.5) / by - 0.5);
                let (x0, y0) = (sx.floor(), sy.floor());
                let (fx, fy) = (sx - x0, sy - y0);
                let row = |y: f64| at(x0, y) * (1.0 - fx) + at(x0 + 1.0, y) * fx;
                (row(y0) * (1.0 - fy) + row(y0 + 1.0) * fy).round() as u8
            } else {
                255
            };
            out.extend_from_slice(&[v, v, v, 255]);
        }
    }
    OcrImage::new(wide as u32, high as u32, out)
}

/// The rows as paragraphs: one that runs on is joined to the row it runs into.
fn paragraphs(rows: Vec<Row>, grids: &[[f64; 4]], body: f64) -> Vec<Block> {
    let join = rows.len() <= MAX_ROWS;
    let in_grid = |r: &Row| {
        let (x, y) = ((r.rect[0] + r.rect[2]) / 2.0, (r.rect[1] + r.rect[3]) / 2.0);
        grids.iter().any(|g| g[0] < x && x < g[2] && g[1] < y && y < g[3])
    };
    // The edges of the column each row stands in: the left and right edges most of the text beside
    // it (above and below) keeps to.
    let edges: Vec<[f64; 2]> = if join { rows.iter().map(|r| column(r, &rows)).collect() } else { Vec::new() };
    let mut out: Vec<Block> = Vec::with_capacity(rows.len());
    let mut last: Option<(Row, [f64; 2])> = None;
    for (i, row) in rows.into_iter().enumerate() {
        let edge = edges.get(i).copied().filter(|_| row.whole && !in_grid(&row));
        let runs_on = last.as_ref().zip(edge).is_some_and(|((above, col), _)| runs_on(above, &row, *col, body));
        match out.last_mut().filter(|_| runs_on) {
            Some(block) => {
                if !block.text.ends_with('-') {
                    block.text.push(' ');
                }
                block.text.push_str(&row.text);
                block.rect = around(block.rect, row.rect);
            }
            None => out.push(Block {
                text: row.text.clone(),
                rect: row.rect,
                size: row.size,
                bold: false,
                italic: false,
                color: [0.0; 3],
                rotation: 0.0,
                space_around: [false; 2],
                font: String::new(),
            }),
        }
        last = edge.map(|e| (row, e));
    }
    out
}

/// The left and right edges of the text that stands over or under `row`, short of the few rows that
/// reach furthest (a heading across two columns, a page number in the margin).
fn column(row: &Row, rows: &[Row]) -> [f64; 2] {
    let near = || rows.iter().filter(|r| r.whole && r.rect[0] < row.rect[2] && row.rect[0] < r.rect[2]);
    let mut lefts: Vec<f64> = near().map(|r| r.rect[0]).collect();
    let mut rights: Vec<f64> = near().map(|r| r.rect[2]).collect();
    lefts.sort_by(f64::total_cmp);
    rights.sort_by(f64::total_cmp);
    let at = |v: &[f64], share: f64| v.get((v.len() as f64 * share) as usize).or(v.last()).copied();
    [at(&lefts, 0.1).unwrap_or(row.rect[0]), at(&rights, 0.85).unwrap_or(row.rect[2])]
}

/// Whether the text of `above`, whose column has the edges `[left, right]`, runs on in `next`.
fn runs_on(above: &Row, next: &Row, [left, right]: [f64; 2], body: f64) -> bool {
    let size = above.size;
    // Body text only: a heading of two rows is centred more often than not.
    if size != body || next.size != body {
        return false;
    }
    let full = above.rect[2] >= right - (4.0 * size).max(0.12 * (right - left));
    // A first line set in, or an item's marker, starts a paragraph; an item's own second line may
    // hang under its text.
    let hangs = pdfcraft_export::starts_list_item(&above.text) && next.rect[0] >= above.rect[0];
    let at_edge = next.rect[0] <= left + size || (hangs && next.rect[0] <= above.rect[0] + 4.0 * size);
    let down = (above.rect[1] + above.rect[3] - next.rect[1] - next.rect[3]) / 2.0;
    full && at_edge && down > 0.5 * size && down <= 2.2 * size && !pdfcraft_export::starts_list_item(&next.text)
}

/// The ruled lines of the picture, as [x0, y0, x1, y1] in points from its top left, y down.
fn ruled_lines(image: &OcrImage, scale: f64) -> Vec<[f64; 4]> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    // A whole number of pixels to one, so that thin lines stay (the darkest pixel counts).
    let mut by = ((scale / LINE_SCALE).round() as usize).max(1);
    while (w / by).saturating_mul(h / by) > raster::MAX_PIXELS {
        by += 1;
    }
    let (nw, nh) = (w / by, h / by);
    let mut small = Vec::with_capacity(nw.saturating_mul(nh).saturating_mul(4));
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = 0u32;
            let mut darkest = 255u32;
            for (dx, dy) in (0..by).flat_map(|dy| (0..by).map(move |dx| (dx, dy))) {
                let v = u32::from(image.gray((x * by + dx) as i64, (y * by + dy) as i64).unwrap_or(255));
                sum += v;
                darkest = darkest.min(v);
            }
            let mean = sum / (by * by) as u32;
            let v = u8::try_from((mean + darkest) / 2).unwrap_or(255);
            small.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let small_scale = scale / by as f64;
    let height = nh as f64 / small_scale;
    let (Ok(nw), Ok(nh)) = (u32::try_from(nw), u32::try_from(nh)) else { return Vec::new() };
    raster::lines(&small, nw, nh, small_scale).into_iter().map(|[x0, y0, x1, y1]| [x0, height - y1, x1, height - y0]).collect()
}

/// `image` with the lines of its drawn tables painted over with the paper beside them: an engine
/// takes a grid for a drawing and reads nothing in it, or its lines for letters. A stroke that
/// crosses a line stays. `None` when there is no table.
fn without_lines(image: &OcrImage, rules: &[[f64; 4]], scale: f64) -> Option<OcrImage> {
    let grids = drawn_grids(rules);
    let in_grid = |r: &[f64; 4]| grids.iter().any(|g| g[0] <= r[0] && g[1] <= r[1] && r[2] <= g[2] && r[3] <= g[3]);
    let lines: Vec<&[f64; 4]> = rules.iter().take(MAX_LINES).filter(|r| in_grid(r)).collect();
    if lines.is_empty() {
        return None;
    }
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    let mut rgba = image.rgba().to_vec();
    for r in lines {
        let flat = r[2] - r[0] >= r[3] - r[1];
        let (from, to, low, high) = if flat { (r[0], r[2], r[1], r[3]) } else { (r[1], r[3], r[0], r[2]) };
        let px = |v: f64| (v * scale) as i64;
        // Room for a line that is not quite level, and the paper on both sides of it.
        let room = px(2.0).max(2);
        let (low, high) = (px(low) - room, px(high) + room);
        let thickest = (high - low - 2 * room) * 2 + 3;
        for along in px(from) - room..=px(to) + room {
            let at = |across: i64| if flat { (along, across) } else { (across, along) };
            let index = |across: i64| {
                let (x, y) = at(across);
                usize::try_from((y * w + x) * 4).ok().filter(|_| (0..w).contains(&x) && (0..h).contains(&y))
            };
            // What the lines before this one left: where two cross, the second finds only a dot.
            let grey = |rgba: &[u8], across: i64| {
                let px = index(across).and_then(|i| rgba.get(i..i + 3))?;
                Some((px.iter().map(|v| u32::from(*v)).sum::<u32>() / 3) as u8)
            };
            let Some(paper) = grey(&rgba, low).max(grey(&rgba, high)) else { continue };
            let dark = |rgba: &[u8], across: i64| grey(rgba, across).is_some_and(|v| u32::from(v) * 5 < u32::from(paper) * 4);
            let mut across = low + 1;
            while across < high {
                if !dark(&rgba, across) {
                    across += 1;
                    continue;
                }
                let start = across;
                while across < high && dark(&rgba, across) {
                    across += 1;
                }
                // Longer than the line is thick: part of a letter.
                if across - start > thickest {
                    continue;
                }
                for c in start - 1..=across {
                    if let Some(p) = index(c).and_then(|i| rgba.get_mut(i..i + 3)) {
                        p.fill(paper);
                    }
                }
            }
        }
    }
    OcrImage::new(image.width(), image.height(), rgba).ok()
}

impl ScannedPage {
    /// Put the words on `page` in place of the picture they were read in. Pictures that lie on that
    /// one (a logo, a stamp placed on the scan) stay, and what was read inside them goes. Whether
    /// the page has a drawn table the exporters can't read as one.
    pub(crate) fn put_on(self, page: &mut Page) -> bool {
        let area = |r: [f64; 4]| (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0);
        let shared = |a: [f64; 4], b: [f64; 4]| area([a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]);
        // A page laid out smaller than it is takes what lies on it along.
        let by = self.width / page.width.max(1e-3);
        if !self.turned && by < 0.99 {
            for image in &mut page.images {
                image.rect = image.rect.map(|v| v * by);
                image.size = image.size.map(|v| v * by);
            }
            (page.width, page.height) = (self.width, self.height);
        }
        let rects: Vec<[f64; 4]> = page.images.iter().map(|i| i.rect).collect();
        let sheet = page.width * page.height;
        // Bounded: a page of very many pictures is strips of one scan.
        let few = rects.len() <= 200 && !self.turned;
        let mut place = rects.iter();
        page.images.retain(|_| {
            let Some(r) = place.next() else { return false };
            few && area(*r) < 0.5 * sheet && rects.iter().any(|o| area(*o) > 2.0 * area(*r) && shared(*r, *o) >= 0.9 * area(*r))
        });
        let kept: Vec<[f64; 4]> = page.images.iter().map(|i| i.rect).collect();
        let covered = |b: &Block| kept.iter().any(|k| shared(b.rect, *k) > 0.5 * area(b.rect));
        page.blocks = self.blocks.into_iter().filter(|b| !covered(b)).collect();
        let grids = drawn_grids(&self.rules).into_iter().filter(|g| page.blocks.iter().any(|b| shared(b.rect, *g) > 0.0)).count();
        page.rules = self.rules;
        page.background = None;
        (page.width, page.height) = (self.width, self.height);
        pdfcraft_export::table_count(page) < grids
    }
}

#[cfg(test)]
mod tests;
