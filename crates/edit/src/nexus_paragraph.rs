//! NexusOffice: a paragraph on a page as a word processor has it, with space before and after, and
//! what stands under it moving when it takes more or less room. A page holds only glyphs at places,
//! so the space is measured from where the lines stand, and setting it moves objects.
//!
//! Text and pictures under a paragraph move as one with it, down to the first wide gap (a footer
//! stays). Nothing moves across a ruled line, which can't move with them: a change that would put
//! text over a table, a picture that stays or the page's end is refused, and typing that does so moves
//! nothing and is said ([`covers`]).

use pdfcraft_cos::Document;

use crate::{
    BlockKey, BlockStyle, EditError, EditableObject, MAX_MOVE_OBJECTS, ObjectKind, ObjectTarget, TextBlock, TextLine, TextSession, editable_objects,
    move_objects, page_rules, rewrite_block, text_blocks, text_lines,
};

/// The most space before or after a paragraph, in points.
pub const MAX_SPACE: f64 = 500.0;
/// A gap this high (points) ends what moves with a paragraph.
const WIDE_GAP: f64 = 36.0;
/// What is left of a wide gap that text grows into.
const LEFT_GAP: f64 = 12.0;
/// Changes smaller than this (points) are what rounding leaves.
const STEP: f64 = 0.05;
/// How near a ruled line comes to the text it belongs to: a cell's border, an underline.
const RULE_REACH: f64 = 8.0;

/// How a paragraph stands among the page's others.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spacing {
    /// From one line to the next, in font sizes; `None` for a single line.
    pub lines: Option<f64>,
    /// Points between it and the paragraph above, and below, beyond the usual step from line to
    /// line; `None` when there is none near.
    pub before: Option<f64>,
    pub after: Option<f64>,
    /// Its lines but the last end at one edge.
    pub justified: bool,
    /// It has a list's items.
    pub list: bool,
}

fn upright(block: &TextBlock) -> bool {
    block.rotation.abs() < 0.01 && block.rect.iter().all(|v| v.is_finite())
}

/// Whether two boxes share some of the page's width.
fn over(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0].max(b[0]) < a[2].min(b[2])
}

/// The baselines of a block's rows, from the top.
fn baselines(block: &TextBlock, lines: &[TextLine]) -> Vec<f64> {
    block.rows.iter().filter_map(|row| row.first()).filter_map(|i| lines.get(*i)).map(|l| l.baseline()[1]).collect()
}

/// The step from line to line in `block`; a single line has the usual one.
fn leading(block: &TextBlock, lines: &[TextLine]) -> f64 {
    let rows = baselines(block, lines);
    let mut steps: Vec<f64> = rows.windows(2).map(|w| w[0] - w[1]).filter(|s| *s > 0.0).collect();
    steps.sort_by(f64::total_cmp);
    steps.get(steps.len() / 2).copied().unwrap_or(block.size * 1.2)
}

/// Whether the lines that wrap end at one right edge though their words can't have filled it alike.
fn justified(block: &TextBlock, lines: &[TextLine]) -> bool {
    let soft: Vec<bool> = joins(block).iter().map(Option::is_some).collect();
    let rect =
        |row: &Vec<usize>| row.iter().filter_map(|i| lines.get(*i)).map(|l| l.rect).reduce(|a, b| [a[0].min(b[0]), a[1], a[2].max(b[2]), a[3]]);
    let wrapped: Vec<[f64; 4]> = block.rows.iter().zip(soft).filter(|(_, soft)| *soft).filter_map(|(row, _)| rect(row)).collect();
    let near = |v: f64, edge: f64| (v - edge).abs() <= 0.12 * block.size;
    wrapped.len() >= 2 && wrapped.iter().all(|r| near(r[2], block.rect[2]))
}

/// The spacing of paragraph `at` among `blocks`, the page's paragraphs.
pub fn spacing(blocks: &[TextBlock], lines: &[TextLine], at: usize) -> Spacing {
    let Some(block) = blocks.get(at).filter(|b| upright(b)) else { return Spacing::default() };
    let rows = baselines(block, lines);
    let (Some(first), Some(last)) = (rows.first().copied(), rows.last().copied()) else { return Spacing::default() };
    let others = || blocks.iter().enumerate().filter(|(i, b)| *i != at && upright(b) && over(b.rect, block.rect)).map(|(_, b)| b);
    let half = 0.5 * block.size;
    let above = others().filter(|b| b.rect[1] >= block.rect[3] - half).min_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    let below = others().filter(|b| b.rect[3] <= block.rect[1] + half).max_by(|a, b| a.rect[3].total_cmp(&b.rect[3]));
    // Farther than this it is another part of the page.
    let gap = |step: f64, leading: f64| (step < leading + 100.0).then(|| ((step - leading).max(0.0) * 10.0).round() / 10.0);
    let before = above.and_then(|b| baselines(b, lines).last().and_then(|y| gap(y - first, leading(if rows.len() > 1 { block } else { b }, lines))));
    let after = below.and_then(|b| baselines(b, lines).first().and_then(|y| gap(last - y, leading(if b.rows.len() > 1 { b } else { block }, lines))));
    let multiple = (rows.len() > 1 && block.size > 0.0).then(|| (leading(block, lines) / block.size * 100.0).round() / 100.0);
    Spacing {
        lines: multiple,
        before,
        after,
        justified: justified(block, lines),
        list: block.editor_text.split('\n').any(crate::nexus_list::is_item),
    }
}

/// For each newline of the block's `editor_text`, what a wrap put there took the place of (a space,
/// or nothing inside a Chinese word); `None` where the line was ended by hand.
fn joins(block: &TextBlock) -> Vec<Option<String>> {
    let mut rest = block.reflow_text.as_str();
    let mut out = Vec::new();
    let rows: Vec<&str> = block.editor_text.split('\n').collect();
    // Where another program's row is full, only its words can say whether it wrapped: three rows or
    // more that each start as a sentence does are lines of their own.
    let sentence = |row: &&str| row.trim_start().starts_with(char::is_uppercase) && row.contains(char::is_lowercase);
    if rows.len() > 2 && rows.iter().all(sentence) {
        return vec![None; rows.len() - 1];
    }
    for (i, row) in rows.iter().enumerate() {
        let Some(at) = rest.find(row) else { return vec![None; rows.len().saturating_sub(1)] };
        if i > 0 {
            let between = rest.get(..at).unwrap_or_default();
            out.push((!between.contains('\n')).then(|| between.to_string()));
        }
        rest = rest.get(at + row.len()..).unwrap_or_default();
    }
    out
}

/// `draft`, typed in the paragraph's editor (a newline at the end of every visual row), with the
/// rows that only wrapped joined again, so that they wrap anew. Rows typed or split since end where
/// they were ended.
pub fn joined(block: &TextBlock, draft: &str) -> String {
    let breaks = breaks(block, draft);
    let mut out = String::with_capacity(draft.len());
    for (i, row) in draft.split('\n').enumerate() {
        match i.checked_sub(1).and_then(|b| breaks.get(b)).map(Option::as_ref) {
            None => {}
            // A space typed at the row's end is already there.
            Some(Some(join)) if !(join == " " && out.ends_with([' ', '\n'])) => out.push_str(join),
            Some(Some(_)) => {}
            Some(None) => out.push('\n'),
        }
        out.push_str(row);
    }
    out
}

/// Where in `draft` its rows only wrapped: the places of those `\n`.
pub fn wraps(block: &TextBlock, draft: &str) -> Vec<usize> {
    draft.match_indices('\n').zip(breaks(block, draft)).filter(|(_, b)| b.is_some()).map(|((at, _), _)| at).collect()
}

/// For each newline of `draft`, what it took the place of when the row only wrapped ([`joins`]).
fn breaks(block: &TextBlock, draft: &str) -> Vec<Option<String>> {
    let joins = joins(block);
    let old: Vec<&str> = block.editor_text.split('\n').collect();
    let new: Vec<&str> = draft.split('\n').collect();
    let same = old.len() == new.len();
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    let was = |i: usize| {
        // The row's place among the old ones: counted from the top above a change, and from the
        // end below it.
        let from_end = new.len() - i;
        if same || i < head {
            Some(i)
        } else if from_end <= tail + 1 {
            old.len().checked_sub(from_end)
        } else {
            None
        }
    };
    // Enter at the end of a row: its old break is the one after the new row.
    let again = |i: usize, w: usize| was(i.saturating_add(1)) == Some(w);
    let place = |i: usize| was(i).filter(|w| i.saturating_add(2) >= new.len() || !again(i, *w));
    (0..new.len().saturating_sub(1)).map(|i| place(i).and_then(|w| joins.get(w)).cloned().flatten()).collect()
}

/// Objects that stand side by side, and so move together.
struct Band {
    top: f64,
    bottom: f64,
    objects: Vec<EditableObject>,
}

/// What stands under `block`, from the top, in its column or across the page.
fn bands(block: &TextBlock, at: usize, objects: &[EditableObject]) -> Vec<Band> {
    let own = |o: &EditableObject| o.target == ObjectTarget { kind: ObjectKind::Text, index: at };
    let edge = block.rect[1];
    // Something beside the paragraph that goes on below it: the page has columns.
    let beside = |o: &&EditableObject| !own(o) && !over(o.rect, block.rect) && o.rect[1] < edge - block.size && o.rect[3] > edge;
    let columns: Vec<[f64; 4]> = objects.iter().filter(beside).map(|o| o.rect).collect();
    let mut under: Vec<EditableObject> = objects
        .iter()
        .filter(|o| !own(o) && o.rect[3] <= edge + 0.5 * block.size)
        .filter(|o| columns.is_empty() || over(o.rect, block.rect))
        .cloned()
        .collect();
    under.sort_by(|a, b| b.rect[3].total_cmp(&a.rect[3]));
    let mut out: Vec<Band> = Vec::new();
    for o in under {
        match out.last_mut().filter(|b| o.rect[3] > b.bottom) {
            Some(band) => {
                band.bottom = band.bottom.min(o.rect[1]);
                band.objects.push(o);
            }
            None => out.push(Band { top: o.rect[3], bottom: o.rect[1], objects: vec![o] }),
        }
    }
    // A band that reaches into another column can't move with this one.
    let across = |b: &Band| b.objects.iter().any(|o| columns.iter().any(|c| over(o.rect, *c)));
    let stop = out.iter().position(across).unwrap_or(out.len());
    if let Some(b) = out.get_mut(stop) {
        b.objects.clear();
    }
    out.truncate(stop.saturating_add(1));
    out
}

/// What moves under a paragraph, or that nothing can.
enum Push {
    Move(Vec<EditableObject>),
    Blocked,
}

/// What moves when the room under `block` changes by `down` points (more is down).
fn push(block: &TextBlock, bands: Vec<Band>, rules: &[[f64; 4]], crop: [f64; 4], down: f64) -> Push {
    let mut moving = Vec::new();
    let mut edge = block.rect[1];
    for (i, band) in bands.into_iter().enumerate() {
        let gap = edge - band.top;
        // The first band keeps its distance; a wide gap further down takes the change up.
        if i > 0 && gap >= WIDE_GAP && gap - down >= LEFT_GAP {
            return Push::Move(moving);
        }
        let ruled = |o: &EditableObject| {
            let [x0, y0, x1, y1] = o.rect;
            let near = |l: &[f64; 4]| l[2] >= x0 - RULE_REACH && l[0] <= x1 + RULE_REACH && l[3] >= y0 - RULE_REACH && l[1] <= y1 + RULE_REACH;
            // The rule under the paragraph itself is not theirs.
            rules.iter().any(|l| near(l) && l[1] < edge - 1.0)
        };
        if band.objects.is_empty() || band.objects.iter().any(ruled) {
            // It stays: there has to be room before it.
            return if gap - down >= 0.0 { Push::Move(moving) } else { Push::Blocked };
        }
        edge = band.bottom;
        moving.extend(band.objects);
    }
    // Lines alone, with no text on them, and the page's end.
    let end = rules.iter().filter(|l| l[3] < edge && l[2] - l[0] > l[3] - l[1]).map(|l| l[3]).fold(crop[1], f64::max);
    if edge - down >= end { Push::Move(moving) } else { Push::Blocked }
}

/// The objects as they are now numbered: moving or rewriting text can number the page's
/// paragraphs anew.
fn found(doc: &Document, page: usize, objects: &[EditableObject]) -> Result<Vec<ObjectTarget>, EditError> {
    let now = editable_objects(doc, page)?;
    let same = |a: &EditableObject, b: &EditableObject| {
        a.target.kind == b.target.kind && a.text == b.text && a.rect.iter().zip(&b.rect).all(|(x, y)| (x - y).abs() <= 0.01)
    };
    let find = |o: &EditableObject| now.iter().find(|n| n.target == o.target && same(n, o)).or_else(|| now.iter().find(|n| same(n, o)));
    let mut targets: Vec<ObjectTarget> = Vec::with_capacity(objects.len());
    for o in objects {
        let target = find(o).ok_or_else(|| EditError::Invalid("the text below the paragraph can't be moved".into()))?.target;
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
    Ok(targets)
}

fn shift(doc: &mut Document, page: usize, objects: &[EditableObject], down: f64) -> Result<(), EditError> {
    if objects.is_empty() || down.abs() < STEP {
        return Ok(());
    }
    let targets = found(doc, page, objects)?;
    for some in targets.chunks(MAX_MOVE_OBJECTS) {
        move_objects(doc, page, some, [0.0, -down])?;
    }
    Ok(())
}

/// The width of paragraph `at` when `text` makes a list of it and none of its rows wrapped: its box
/// is as wide as its widest row, which has to stay whole beside its mark where there is room.
fn list_width(blocks: &[TextBlock], at: usize, text: &str, style: &BlockStyle, crop: [f64; 4]) -> Option<f64> {
    let block = blocks.get(at).filter(|b| upright(b) && style.hanging)?;
    let marks = |text: &str| text.split('\n').map(|row| crate::nexus_list::lead(row).chars().count()).max().unwrap_or(0);
    let more = marks(text).saturating_sub(marks(&block.editor_text));
    // A single line has the room up to the margin already.
    if more == 0 || block.lines.len() == 1 || joins(block).iter().any(Option::is_some) {
        return None;
    }
    // Digits, dots, bullets and spaces are all narrower than this.
    let mark = more as f64 * 0.65 * style.size.unwrap_or(block.size);
    let beside = |b: &&TextBlock| b.rect[0] >= block.rect[2] && b.rect[1] < block.rect[3] && block.rect[1] < b.rect[3];
    let edge = blocks.iter().filter(beside).map(|b| b.rect[0]).fold(crop[2], f64::min) - block.size;
    let own = block.rect[2] - block.rect[0];
    let width = (own + mark).min(edge - block.rect[0]);
    (width > own).then_some(width)
}

/// Rewrites paragraph `at` as [`rewrite_block`] does, with [`BlockStyle::space_before`] and
/// [`BlockStyle::space_after`], and with what stands under it moved to keep its distance
/// ([`BlockStyle::push`]). All or nothing.
pub fn rewrite(doc: &mut Document, page: usize, at: usize, text: Option<&str>, style: &BlockStyle) -> Result<(), EditError> {
    let mut plain = style.of_the_text();
    let lines = text_lines(doc, page)?;
    let blocks = text_blocks(doc, page)?;
    let block =
        blocks.get(at).ok_or_else(|| EditError::Invalid(format!("page {} has no paragraph {}", page.saturating_add(1), at.saturating_add(1))))?;
    let spaces = [style.space_before, style.space_after];
    if spaces.iter().flatten().any(|s| !(0.0..=MAX_SPACE).contains(s)) {
        return Err(EditError::Invalid(format!("the space before or after a paragraph is from 0 to {MAX_SPACE} points")));
    }
    let asked = spaces.iter().any(Option::is_some);
    // Rows that only wrapped wrap anew, and are not ended by hand from now on.
    let formatted = asked || style.line_spacing.is_some() || style.size.is_some() || style.hanging;
    let rows = text.filter(|_| formatted && style.ranges.is_empty() && style.sources.is_empty()).map(|t| joined(block, t));
    let unchanged =
        plain == BlockStyle::default() && text.is_none_or(|t| [&block.editor_text, &block.text, &block.reflow_text].iter().any(|own| *own == t));
    let text = rows.as_deref().or(text);
    let crop = pdfcraft_model::pages(doc).get(page).map(|p| p.crop(doc)).ok_or(EditError::NoSuchPage(page))?;
    plain.width = plain.width.or_else(|| list_width(&blocks, at, text?, style, crop));
    if !upright(block) || style.offset.is_some_and(|[_, dy]| dy != 0.0) {
        if asked {
            return Err(EditError::Invalid("the space around turned or moved text can't be set".into()));
        }
        rewrite_block(doc, page, at, text, &plain)?;
        return Ok(());
    }
    let draft = if unchanged { Some(block.rect) } else { TextSession::open(doc, page, at)?.layout(text.unwrap_or(&block.text), &plain)?.draft_rect };
    let now = spacing(&blocks, &lines, at);
    let change = |want: Option<f64>, is: Option<f64>| want.map_or(0.0, |w| w - is.unwrap_or(0.0));
    let before = change(style.space_before, now.before);
    let grown = draft.map_or(0.0, |r| block.rect[1] - r[1]);
    let down = before + grown + change(style.space_after, now.after);
    // Formatting keeps the distance of what follows; typing moves it only when it is in the way.
    let objects = editable_objects(doc, page)?;
    let under = bands(block, at, &objects);
    let room = under.first().map_or(f64::INFINITY, |b| block.rect[1] - b.top);
    let needed = formatted || (grown > STEP && room - grown < -0.05 * block.size);
    let rules = page_rules(doc, page).unwrap_or_default();
    let pushed = if needed { push(block, under, &rules, crop, down) } else { Push::Move(Vec::new()) };
    let moving = match pushed {
        Push::Move(objects) => objects,
        Push::Blocked if formatted => {
            return Err(EditError::Invalid("there is no room for it: it would cover what stands below, or run off the page".into()));
        }
        Push::Blocked => Vec::new(),
    };
    let mut work = doc.clone();
    // Whichever makes room goes first, so that no two paragraphs meet and are taken for one.
    if down > 0.0 {
        shift(&mut work, page, &moving, down)?;
    }
    let itself = |doc: &Document| -> Result<usize, EditError> {
        let blocks = text_blocks(doc, page)?;
        BlockKey::of(block).find(&blocks, at).ok_or_else(|| EditError::Invalid("the paragraph can't be told from the text around it".into()))
    };
    let index = itself(&work)?;
    if !unchanged {
        rewrite_block(&mut work, page, index, text, &plain)?;
    }
    if before.abs() >= STEP
        && let Some(r) = draft
    {
        let blocks = text_blocks(&work, page)?;
        let index = if unchanged { Some(index) } else { crate::block_overlapping(&blocks, r) };
        let index = index.ok_or_else(|| EditError::Invalid("the paragraph can't be told from the text around it".into()))?;
        move_objects(&mut work, page, &[ObjectTarget { kind: ObjectKind::Text, index }], [0.0, -before])?;
    }
    if down < 0.0 {
        shift(&mut work, page, &moving, down)?;
    }
    *doc = work;
    Ok(())
}

/// Whether `next`'s page `page`, an edit away from `prev`'s, has text over other text or a picture
/// that was clear of it, or text below the page's end.
pub fn covers(prev: &Document, next: &Document, page: usize) -> bool {
    /// Pairs compared: a page of more objects is not looked at past them.
    const MOST: usize = 500;
    let count = |doc: &Document| -> Option<(usize, usize)> {
        let objects = editable_objects(doc, page).ok()?;
        let end = pdfcraft_model::pages(doc).get(page)?.crop(doc)[1];
        let objects = objects.get(..objects.len().min(MOST))?;
        let on = |a: [f64; 4], b: [f64; 4]| {
            let high = a[3].min(b[3]) - a[1].max(b[1]);
            a[2].min(b[2]) - a[0].max(b[0]) > 1.0 && high > 0.25 * (a[3] - a[1]).min(b[3] - b[1])
        };
        let pairs = objects
            .iter()
            .enumerate()
            .map(|(i, a)| objects.iter().skip(i.saturating_add(1)).filter(|b| (a.text.is_some() || b.text.is_some()) && on(a.rect, b.rect)).count());
        Some((pairs.sum(), objects.iter().filter(|o| o.text.is_some() && o.rect[1] < end).count()))
    };
    count(prev).zip(count(next)).is_some_and(|(was, is)| is.0 > was.0 || is.1 > was.1)
}

#[cfg(test)]
mod tests;
