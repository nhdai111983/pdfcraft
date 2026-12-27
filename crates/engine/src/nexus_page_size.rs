//! NexusOffice: change the paper a page is on, and cut away its white margins.
//!
//! A new size moves what the page shows, scaled or as it is, to the middle of the new paper: the
//! content under one more matrix, clipped to what was visible, and with it comments, links, form
//! fields and the places bookmarks and links jump to. Every reader sees the new size; `UserUnit`,
//! which would say the same in one number, is ignored by many.
//!
//! White margins are found on the rendered page and only set the crop box: nothing is deleted.

use std::collections::{HashMap, HashSet};

use pdfcraft_cos::{Dict, Document as Cos, ObjRef, Object, PdfString, Stream};
use pdfcraft_organize::{BoxSpec, PageBox};
use pdfcraft_render::{PageRenderer, RenderRequest};

use crate::{Document, Edit, EditError};

/// Paper sizes offered, upright, in points.
pub const PAPERS: [(&str, f64, f64); 7] = [
    ("A3", 841.89, 1190.55),
    ("A4", 595.28, 841.89),
    ("A5", 419.53, 595.28),
    ("B5", 498.90, 708.66),
    ("Letter", 612.0, 792.0),
    ("Legal", 612.0, 1008.0),
    ("Tabloid", 792.0, 1224.0),
];

/// Smallest and largest side (ISO 32000-1 Annex C).
const SIDES: std::ops::RangeInclusive<f64> = 3.0..=14_400.0;
/// Deepest nesting looked into for destinations.
const MAX_DEPTH: usize = 32;

/// The paper to put pages on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    /// Upright (or as given); a page wider than tall gets the paper turned when `turn` is set.
    pub width: f64,
    pub height: f64,
    /// Scale what the page shows to fill the paper; otherwise it keeps its size.
    pub fit: bool,
    pub turn: bool,
}

/// The paper called `name`, in points.
pub fn paper(name: &str) -> Option<(f64, f64)> {
    PAPERS.iter().find(|(n, ..)| n.eq_ignore_ascii_case(name.trim())).map(|(_, w, h)| (*w, *h))
}

/// Scale, then move.
#[derive(Clone, Copy, Debug)]
struct Move {
    s: f64,
    x: f64,
    y: f64,
}

impl Move {
    fn px(self, v: f64) -> f64 {
        v * self.s + self.x
    }
    fn py(self, v: f64) -> f64 {
        v * self.s + self.y
    }
}

fn numbers(doc: &Cos, o: Option<&Object>) -> Option<Vec<f64>> {
    let o = doc.resolve(o?);
    o.as_array()?.iter().map(|v| doc.resolve(v).as_f64().filter(|n| n.is_finite())).collect()
}

fn reals(v: impl IntoIterator<Item = f64>) -> Object {
    Object::Array(v.into_iter().map(Object::Real).collect())
}

/// `x y x y …` moved.
fn points(v: &[f64], m: Move) -> Object {
    reals(v.iter().enumerate().map(|(i, n)| if i % 2 == 0 { m.px(*n) } else { m.py(*n) }))
}

/// `/Font 12 Tf` with its size scaled; 0 (fit to the field) stays.
fn scaled_font(da: &[u8], s: f64) -> Option<Vec<u8>> {
    let text = String::from_utf8_lossy(da);
    let mut words: Vec<String> = text.split_ascii_whitespace().map(str::to_string).collect();
    let at = words.iter().position(|w| w == "Tf")?.checked_sub(1)?;
    let size: f64 = words.get(at)?.parse().ok()?;
    if size == 0.0 || !size.is_finite() {
        return None;
    }
    *words.get_mut(at)? = format!("{:.2}", size * s);
    Some(words.join(" ").into_bytes())
}

/// A comment, link or form field moved with its page. Its drawn look follows its rectangle.
fn move_annotation(doc: &Cos, d: &mut Dict, m: Move) {
    for key in [&b"Rect"[..], b"QuadPoints", b"Vertices", b"L", b"CL"] {
        if let Some(v) = numbers(doc, d.get(key)) {
            d.set(key.to_vec(), points(&v, m));
        }
    }
    if let Some(list) = d.get(b"InkList").map(|o| doc.resolve(o)).and_then(|o| o.as_array().cloned()) {
        let strokes = list.iter().map(|s| numbers(doc, Some(s)).map_or_else(|| s.clone(), |v| points(&v, m))).collect();
        d.set(b"InkList".to_vec(), Object::Array(strokes));
    }
    for key in [&b"RD"[..], b"Border"] {
        if let Some(v) = numbers(doc, d.get(key)) {
            d.set(key.to_vec(), reals(v.iter().map(|n| n * m.s)));
        }
    }
    for key in [&b"LL"[..], b"LLE", b"LLO"] {
        if let Some(v) = d.get(key).and_then(|o| doc.resolve(o).as_f64()) {
            d.set(key.to_vec(), Object::Real(v * m.s));
        }
    }
    if let Some(mut bs) = d.get(b"BS").and_then(|o| doc.dict(o))
        && let Some(w) = bs.get(b"W").and_then(|o| doc.resolve(o).as_f64())
    {
        bs.set(b"W".to_vec(), Object::Real(w * m.s));
        d.set(b"BS".to_vec(), Object::Dict(bs));
    }
    let da = d.get(b"DA").map(|o| doc.resolve(o)).and_then(|o| o.as_string().and_then(|s| scaled_font(&s.bytes, m.s)));
    if let Some(da) = da {
        d.set(b"DA".to_vec(), Object::String(PdfString::literal(da)));
    }
}

/// `o` with every destination on a moved page moved: `[page /XYZ left top zoom]` and its kin.
fn move_destinations(o: &Object, pages: &HashMap<ObjRef, Move>, depth: usize) -> Option<Object> {
    if depth > MAX_DEPTH {
        return None;
    }
    match o {
        Object::Array(a) => {
            if let (Some(m), Some(kind)) = (a.first().and_then(Object::as_ref).and_then(|r| pages.get(&r)), a.get(1).and_then(Object::as_name)) {
                // Which of the numbers after the name are across, and which are up.
                let axes: &[bool] = match kind {
                    b"XYZ" => &[true, false],
                    b"FitH" | b"FitBH" => &[false],
                    b"FitV" | b"FitBV" => &[true],
                    b"FitR" => &[true, false, true, false],
                    _ => return None,
                };
                let mut out = a.clone();
                for (v, across) in out.iter_mut().skip(2).zip(axes) {
                    if let Some(n) = v.as_f64() {
                        *v = Object::Real(if *across { m.px(n) } else { m.py(n) });
                    }
                }
                return Some(Object::Array(out));
            }
            let moved: Vec<Option<Object>> = a.iter().map(|v| move_destinations(v, pages, depth + 1)).collect();
            moved.iter().any(Option::is_some).then(|| Object::Array(moved.into_iter().zip(a).map(|(m, v)| m.unwrap_or_else(|| v.clone())).collect()))
        }
        Object::Dict(d) => {
            let moved: Vec<(Vec<u8>, Object)> =
                d.iter().filter_map(|(k, v)| Some((AsRef::<[u8]>::as_ref(k).to_vec(), move_destinations(v, pages, depth + 1)?))).collect();
            if moved.is_empty() {
                return None;
            }
            let mut out = d.clone();
            for (k, v) in moved {
                out.set(k, v);
            }
            Some(Object::Dict(out))
        }
        _ => None,
    }
}

fn invalid(what: impl Into<String>) -> EditError {
    EditError::Invalid(what.into())
}

/// Put `pages` (0-based) on `size`.
pub(crate) fn resize(doc: &mut Cos, pages: &[usize], size: PageSize) -> Result<(), EditError> {
    if !SIDES.contains(&size.width) || !SIDES.contains(&size.height) {
        return Err(invalid(format!("a page side must be from {} to {} points", SIDES.start(), SIDES.end())));
    }
    let all = pdfcraft_organize::pages(doc)?;
    let boxes = pdfcraft_organize::page_boxes(doc)?;
    let mut moved: HashMap<ObjRef, Move> = HashMap::new();
    let mut annotations: HashSet<ObjRef> = HashSet::new();
    for &i in pages {
        let (Some(page), Some([_, crop, ..])) = (all.get(i).map(|p| p.obj), boxes.get(i)) else {
            return Err(invalid(format!("there is no page {}", i + 1)));
        };
        if moved.contains_key(&page) {
            continue;
        }
        let Some(d) = doc.get(page).as_dict().cloned() else { continue };
        let unit = d.get(b"UserUnit").and_then(|o| doc.resolve(o).as_f64()).filter(|u| u.is_finite() && *u > 0.0).unwrap_or(1.0);
        let sideways = pdfcraft_organize::page_rotation(doc, i)?.rem_euclid(180) == 90;
        // What the page shows, in points on paper, in its own axes.
        let (w, h) = ((crop[2] - crop[0]) * unit, (crop[3] - crop[1]) * unit);
        let (mut tw, mut th) = (size.width, size.height);
        // `size` is as people see the page: turned for a wide page, then into the page's axes.
        let wide = if sideways { h > w } else { w > h };
        if size.turn && wide != (tw > th) {
            std::mem::swap(&mut tw, &mut th);
        }
        if sideways {
            std::mem::swap(&mut tw, &mut th);
        }
        let k = if size.fit { (tw / w).min(th / h) } else { 1.0 };
        let s = k * unit;
        let m = Move { s, x: (tw - w * k) / 2.0 - crop[0] * s, y: (th - h * k) / 2.0 - crop[1] * s };

        let own = d.get(b"Contents").cloned();
        let old: Vec<Object> = match own {
            Some(Object::Array(a)) => a,
            Some(Object::Ref(r)) => match &*doc.get(r) {
                Object::Array(a) => a.clone(),
                _ => vec![Object::Ref(r)],
            },
            _ => vec![],
        };
        if !old.is_empty() {
            let [x0, y0, x1, y1] = *crop;
            let open = format!("q {:.6} 0 0 {:.6} {:.4} {:.4} cm {x0:.4} {y0:.4} {:.4} {:.4} re W n q\n", m.s, m.s, m.x, m.y, x1 - x0, y1 - y0);
            let open = doc.add(Object::Stream(Stream::flate(Dict::new(), open.as_bytes())));
            let close = doc.add(Object::Stream(Stream::flate(Dict::new(), b"\nQ Q\n")));
            let mut contents = vec![Object::Ref(open)];
            contents.extend(old);
            contents.push(Object::Ref(close));
            doc.update_dict(page, |d| d.set(b"Contents".to_vec(), Object::Array(contents))).map_err(pdfcraft_organize::OrganizeError::from)?;
        }

        let list = d.get(b"Annots").map(|o| doc.resolve(o)).and_then(|o| o.as_array().cloned()).unwrap_or_default();
        let mut direct = false;
        let mut kept = Vec::with_capacity(list.len());
        for a in list {
            if let Some(r) = a.as_ref() {
                if annotations.insert(r)
                    && let Some(mut d) = doc.get(r).as_dict().cloned()
                {
                    move_annotation(doc, &mut d, m);
                    doc.set(r, d);
                }
                kept.push(a);
            } else if let Object::Dict(mut d) = a {
                move_annotation(doc, &mut d, m);
                direct = true;
                kept.push(Object::Dict(d));
            } else {
                kept.push(a);
            }
        }
        doc.update_dict(page, |d| {
            let paper = reals([0.0, 0.0, tw, th]);
            d.set(b"MediaBox".to_vec(), paper.clone());
            // Said here, so one inherited from above does not come back.
            d.set(b"CropBox".to_vec(), paper);
            for key in [&b"BleedBox"[..], b"TrimBox", b"ArtBox", b"UserUnit", b"Thumb"] {
                d.remove(key);
            }
            if direct {
                d.set(b"Annots".to_vec(), Object::Array(kept));
            }
        })
        .map_err(pdfcraft_organize::OrganizeError::from)?;
        moved.insert(page, m);
    }
    let found: Vec<(ObjRef, Object)> = doc.scan_objects().filter_map(|(r, o)| Some((r, move_destinations(&o, &moved, 0)?))).collect();
    for (r, o) in found {
        doc.set(r, o);
    }
    Ok(())
}

/// Longest side a page is rendered at to find its margins, in pixels.
const LOOK_SIDE: f32 = 900.0;
/// How far from white a pixel is ink (0–255): scans have grey paper and specks of noise.
const INK: u8 = 60;

/// The part of a page of `w`×`h` pixels (opaque RGBA) that has ink: left, top, right, bottom.
/// A row or column counts from two inked pixels up, so a lone speck does not.
fn inked(rgba: &[u8], w: usize, h: usize) -> Option<[usize; 4]> {
    let (mut rows, mut columns) = (vec![0u32; h], vec![0u32; w]);
    for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate().take(w * h) {
        if p[..3].iter().any(|c| 255 - c > INK) {
            if let Some(r) = rows.get_mut(i / w) {
                *r += 1;
            }
            if let Some(c) = columns.get_mut(i % w) {
                *c += 1;
            }
        }
    }
    let ends = |v: &[u32]| Some((v.iter().position(|n| *n > 1)?, v.iter().rposition(|n| *n > 1)? + 1));
    let ((top, bottom), (left, right)) = (ends(&rows)?, ends(&columns)?);
    Some([left, top, right, bottom])
}

/// A document as it is now, to find its margins on another thread.
pub struct Look {
    src: crate::export::ExportSource,
    pages: Vec<pdfcraft_render::PageInfo>,
}

impl Look {
    pub fn at(doc: &Document) -> Look {
        Look { src: doc.export_source(), pages: doc.info.pages.clone() }
    }
}

/// The edit that crops `pages` of `doc` to what is on them, `margin` points of white left round
/// it. Blank pages stay as they are; `None` when nothing would change, or when `go_on` (asked
/// before each page) said to stop.
pub fn cut_margins(doc: &Look, pages: &[usize], margin: f64, go_on: &dyn Fn() -> bool) -> Result<Option<Edit>, String> {
    let margin = if margin.is_finite() { margin.clamp(0.0, 1000.0) } else { 0.0 };
    let src = &doc.src;
    let mut renderer = PageRenderer::new(src.bytes.clone(), src.config.clone());
    let mut edits = vec![];
    for &page in pages {
        if !go_on() {
            return Ok(None);
        }
        let (w, h) = src.sizes.get(page).copied().ok_or_else(|| format!("page {} does not exist", page + 1))?;
        let info = doc.pages.get(page).ok_or_else(|| format!("page {} does not exist", page + 1))?;
        let scale = pdfcraft_render::effective_scale(w, h, LOOK_SIDE / w.max(h).max(1.0));
        let r = renderer.render(RenderRequest { page, scale, ..Default::default() });
        if let Some(e) = r.error {
            return Err(format!("page {}: {e}", page + 1));
        }
        let mut rgba = r.rgba.to_vec();
        crate::print_raster::over_white(&mut rgba, false);
        let Some([left, top, right, bottom]) = inked(&rgba, r.width as usize, r.height as usize) else { continue };
        let side = |px: usize, sign: f64, max: f32| (px as f64 / f64::from(scale) + sign * margin).clamp(0.0, f64::from(max)) as f32;
        let (a, b) = (info.view_to_user(side(left, -1.0, w), side(top, -1.0, h)), info.view_to_user(side(right, 1.0, w), side(bottom, 1.0, h)));
        let rect = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])].map(f64::from);
        edits.push(Edit::SetPageBox { pages: vec![page], which: PageBox::Crop, spec: BoxSpec::Rect(rect) });
    }
    Ok((!edits.is_empty()).then(|| Edit::Batch { label: "Cut white margins".into(), edits }))
}

#[cfg(test)]
mod tests;
