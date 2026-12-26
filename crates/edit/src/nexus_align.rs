//! NexusOffice: objects of a page moved together, each by an offset of its own (aligning them and
//! spacing them evenly).

use std::collections::{BTreeMap, BTreeSet};

use pdfcraft_cos::Document;

use crate::{EditError, MAX_MOVE_OBJECTS, ObjectKind, ObjectTarget, editable_objects, move_objects};

/// Moves each object of `moves` by its offset (user space), as [`move_objects`] does several by
/// one. Every reference is to the page as it is before any of them moves. All or nothing.
pub fn move_each(doc: &mut Document, page: usize, moves: &[(ObjectTarget, [f64; 2])]) -> Result<(), EditError> {
    if moves.is_empty() || moves.len() > MAX_MOVE_OBJECTS {
        return Err(EditError::Invalid("select between 1 and 1000 objects to move".into()));
    }
    if moves.iter().flat_map(|(_, offset)| offset).any(|v| !v.is_finite() || v.abs() > 1e9) {
        return Err(EditError::Invalid("the object move is too large".into()));
    }
    let there: BTreeSet<ObjectTarget> = editable_objects(doc, page)?.into_iter().map(|o| o.target).collect();
    let mut unique = BTreeSet::new();
    for (target, _) in moves {
        if !unique.insert(*target) {
            return Err(EditError::Invalid("an object was selected more than once".into()));
        }
        if !there.contains(target) {
            return Err(EditError::Invalid("a selected object no longer exists; select the objects again".into()));
        }
    }
    // Those that go as far go together.
    let groups = |kind: ObjectKind| -> Vec<(Vec<usize>, [f64; 2])> {
        let mut groups: BTreeMap<[u64; 2], (Vec<usize>, [f64; 2])> = BTreeMap::new();
        for (target, offset) in moves.iter().filter(|(t, offset)| t.kind == kind && *offset != [0.0, 0.0]) {
            groups.entry(offset.map(f64::to_bits)).or_insert_with(|| (Vec::new(), *offset)).0.push(target.index);
        }
        groups.into_values().collect()
    };
    let mut work = doc.clone();
    crate::TextBlock::translate_each(&mut work, page, &groups(ObjectKind::Text))?;
    // Neither pictures nor added items change their places in the page's order by moving.
    for (indexes, offset) in groups(ObjectKind::Image) {
        crate::images::translate_images(&mut work, page, &indexes, offset)?;
    }
    for (indexes, offset) in groups(ObjectKind::Added) {
        let targets: Vec<_> = indexes.into_iter().map(|index| ObjectTarget { kind: ObjectKind::Added, index }).collect();
        move_objects(&mut work, page, &targets, offset)?;
    }
    editable_objects(&work, page)?;
    *doc = work;
    Ok(())
}
