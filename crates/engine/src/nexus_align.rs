//! NexusOffice: Align and Distribute for the objects of a page selected together: text, pictures
//! and added content.

use pdfcraft_edit::EditError;

use crate::{Document, Edit, EditableObject, ObjectTarget};

/// What is done to the objects, as the page is displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrange {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
    /// Even gaps from left to right, the outermost staying.
    Across,
    /// Even gaps from top to bottom.
    Down,
}

impl Arrange {
    /// How the tools name each.
    pub const NAMES: [(&'static str, Self); 8] = [
        ("left", Self::Left),
        ("center", Self::Centre),
        ("right", Self::Right),
        ("top", Self::Top),
        ("middle", Self::Middle),
        ("bottom", Self::Bottom),
        ("distribute_horizontal", Self::Across),
        ("distribute_vertical", Self::Down),
    ];

    pub fn named(name: &str) -> Option<Self> {
        Self::NAMES.iter().find(|(n, _)| *n == name).map(|(_, how)| *how)
    }

    /// The fewest objects it does something to.
    pub fn least(self) -> usize {
        if self.spreads() { 3 } else { 2 }
    }

    fn spreads(self) -> bool {
        matches!(self, Self::Across | Self::Down)
    }

    fn label(self) -> &'static str {
        if self.spreads() { "Distribute objects" } else { "Align objects" }
    }

    fn across(self) -> bool {
        matches!(self, Self::Left | Self::Centre | Self::Right | Self::Across)
    }

    /// How far each of `spans` (its start and end along the axis, growing right or down) goes.
    fn moves(self, spans: &[[f64; 2]]) -> Vec<f64> {
        let start = spans.iter().map(|s| s[0]).fold(f64::INFINITY, f64::min);
        let end = spans.iter().map(|s| s[1]).fold(f64::NEG_INFINITY, f64::max);
        if !self.spreads() {
            return spans
                .iter()
                .map(|s| match self {
                    Self::Left | Self::Top => start - s[0],
                    Self::Right | Self::Bottom => end - s[1],
                    _ => (start + end - s[0] - s[1]) / 2.0,
                })
                .collect();
        }
        let mut order: Vec<(usize, [f64; 2])> = spans.iter().copied().enumerate().collect();
        order.sort_by(|(_, a), (_, b)| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
        let (Some((_, first)), Some((_, last))) = (order.first(), order.last()) else { return Vec::new() };
        let lengths: f64 = spans.iter().map(|s| s[1] - s[0]).sum();
        let gap = (last[1] - first[0] - lengths) / order.len().saturating_sub(1).max(1) as f64;
        let mut at = first[0];
        let mut moves = vec![0.0; spans.len()];
        for (index, span) in order {
            if let Some(m) = moves.get_mut(index) {
                *m = at - span[0];
            }
            at += span[1] - span[0] + gap;
        }
        moves
    }
}

/// What aligning does: the edit, one step to undo, and how far each object goes in user space.
#[derive(Clone, Debug)]
pub struct Arranged {
    pub edit: Edit,
    pub offsets: Vec<[f64; 2]>,
}

impl Document {
    /// The edit that aligns or distributes `targets` (from [`Document::editable_objects`]) of
    /// `page`; `None` when all are in place already.
    pub fn arrange_objects(&self, page: usize, targets: &[ObjectTarget], how: Arrange) -> Result<Option<Arranged>, String> {
        let least = how.least();
        if targets.len() < least {
            return Err(format!("select at least {least} objects"));
        }
        let inventory = self.editable_objects(page)?;
        let objects: Vec<&EditableObject> = targets.iter().filter_map(|t| inventory.iter().find(|o| o.target == *t)).collect();
        if objects.len() != targets.len() {
            return Err("a selected object no longer exists; select the objects again".into());
        }
        // How the page is turned: a point to the right, and one down, in user space.
        let axis = self.object_move_offset(page, if how.across() { [1.0, 0.0] } else { [0.0, 1.0] })?;
        let long = axis[0] * axis[0] + axis[1] * axis[1];
        if long.is_nan() || long <= 0.0 {
            return Err("the page has no area".into());
        }
        let along = |x: f64, y: f64| (x * axis[0] + y * axis[1]) / long;
        let spans: Vec<[f64; 2]> = objects
            .iter()
            .map(|o| {
                let (a, b) = (along(o.rect[0], o.rect[1]), along(o.rect[2], o.rect[3]));
                [a.min(b), a.max(b)]
            })
            .collect();
        // Less than this is what rounding leaves.
        let offsets: Vec<[f64; 2]> = how.moves(&spans).into_iter().map(|m| if m.abs() < 0.01 { [0.0, 0.0] } else { axis.map(|a| a * m) }).collect();
        let edits: Vec<Edit> = targets
            .iter()
            .zip(&offsets)
            .filter(|(_, offset)| **offset != [0.0, 0.0])
            .map(|(target, offset)| Edit::MoveObjects { page, objects: vec![*target], offset: *offset })
            .collect();
        Ok((!edits.is_empty()).then(|| Arranged { edit: Edit::Batch { label: how.label().into(), edits }, offsets }))
    }
}

/// The page whose objects `edits` only move, if that is all they do.
pub(crate) fn moved_page(edits: &[Edit]) -> Option<usize> {
    let mut pages = edits.iter().map(|e| if let Edit::MoveObjects { page, .. } = e { Some(*page) } else { None });
    let first = pages.next().flatten()?;
    pages.all(|p| p == Some(first)).then_some(first)
}

/// Runs a batch that only moves objects of one page at once, so that every reference in it is to
/// the page before the batch; `None` for any other batch.
pub(crate) fn run_moves(doc: &mut pdfcraft_cos::Document, edits: &[Edit]) -> Option<Result<(), EditError>> {
    let page = moved_page(edits)?;
    let moves: Vec<(ObjectTarget, [f64; 2])> = edits
        .iter()
        .filter_map(|e| if let Edit::MoveObjects { objects, offset, .. } = e { Some((objects, *offset)) } else { None })
        .flat_map(|(objects, offset)| objects.iter().map(move |t| (*t, offset)))
        .collect();
    Some(pdfcraft_edit::move_each(doc, page, &moves))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;

    #[test]
    fn edges_middles_and_gaps() {
        let spans = [[10.0, 30.0], [50.0, 60.0], [100.0, 140.0]];
        let after = |how: Arrange| -> Vec<[f64; 2]> { how.moves(&spans).iter().zip(spans).map(|(m, s)| [s[0] + m, s[1] + m]).collect() };
        assert!(after(Arrange::Left).iter().all(|s| s[0] == 10.0));
        assert!(after(Arrange::Bottom).iter().all(|s| s[1] == 140.0));
        assert!(after(Arrange::Centre).iter().all(|s| s[0] + s[1] == 150.0));
        let spread = after(Arrange::Across);
        assert_eq!([spread[0], spread[2]], [spans[0], spans[2]], "the outermost stay");
        assert!((spread[1][0] - spread[0][1] - (spread[2][0] - spread[1][1])).abs() < 1e-9, "{spread:?}");
    }

    /// Three paragraphs of different places and widths: on a page turned or not, their displayed
    /// left edges meet, in one step to undo, with their text as it was.
    #[test]
    fn paragraphs_align_as_the_page_is_displayed_in_one_step() {
        for turned in [false, true] {
            let mut s = Session::new();
            let bytes = s.create_from_text("Letter", "One.\n\nĐoạn thứ hai.\n\nThe third paragraph.").unwrap();
            let id = s.open("a.pdf", None, bytes, None).unwrap();
            if turned {
                s.apply(id, Edit::RotatePages { pages: vec![0], degrees: 90 }).unwrap();
            }
            let doc = |s: &Session| s.get(id).unwrap().editable_objects(0).unwrap();
            let targets: Vec<ObjectTarget> = doc(&s).iter().map(|o| o.target).collect();
            assert_eq!(targets.len(), 3);
            for (i, target) in targets.iter().enumerate().skip(1) {
                s.apply(id, Edit::MoveObjects { page: 0, objects: vec![*target], offset: [i as f64 * 17.0, -(i as f64) * 40.0] }).unwrap();
            }
            let before = doc(&s);
            let arranged = s.get(id).unwrap().arrange_objects(0, &targets, if turned { Arrange::Top } else { Arrange::Left }).unwrap().unwrap();
            s.apply(id, arranged.edit).unwrap();
            let after = doc(&s);
            let texts = |objects: &[EditableObject]| objects.iter().map(|o| o.text.clone()).collect::<Vec<_>>();
            assert_eq!(texts(&before), texts(&after));
            assert!(before.iter().any(|o| (o.rect[0] - before[0].rect[0]).abs() > 10.0));
            assert!(after.iter().all(|o| (o.rect[0] - after[0].rect[0]).abs() < 0.1), "turned {turned}: {after:?}");
            assert!(s.get(id).unwrap().arrange_objects(0, &targets, if turned { Arrange::Top } else { Arrange::Left }).unwrap().is_none());
            assert_eq!(s.get(id).unwrap().can_undo(), Some("Align objects"));
            s.undo(id).unwrap();
            assert_eq!(doc(&s), before, "one Undo");
        }
    }
}
