//! NexusOffice: a page's text watermark apart from the page's own text, for exports that set the
//! two differently: in a document that flows, "BẢN NHÁP" across a page is no paragraph of it.

use pdfcraft_cos::{Document, Object};

use crate::place::{contents, stream_tag};
use crate::{EditError, MarkKind, TextBlock, page_list, reading_blocks, remove_marks};

/// The text watermark of a page, as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TextWatermark {
    /// Its lines.
    pub blocks: Vec<TextBlock>,
    /// 0 (not seen) to 1.
    pub opacity: f64,
}

/// A document's text watermarks, and the document without them.
#[derive(Clone)]
pub struct Apart {
    pub without: Document,
    /// The watermark of each page.
    pub of_page: Vec<Option<TextWatermark>>,
}

/// `doc` without the text watermarks added here (Add watermark), and the one of each page. `None`
/// when no page has one. A picture watermark is no text, and stays.
pub fn apart(doc: &Document) -> Result<Option<Apart>, EditError> {
    if !crate::marks_present(doc).contains(&MarkKind::Watermark) {
        return Ok(None);
    }
    let mut alone = doc.clone();
    let mut marks = Vec::new();
    for (i, page) in page_list(doc).iter().enumerate() {
        let own: Vec<Object> =
            contents(&mut alone, page)?.into_iter().filter(|o| stream_tag(&alone, o).as_deref() == Some(MarkKind::Watermark.tag())).collect();
        if own.is_empty() {
            marks.push(None);
            continue;
        }
        let opacity = own.iter().find_map(|o| opacity(&alone, o)).unwrap_or(1.0);
        alone.update_dict(page.obj, |d| d.set(b"Contents".to_vec(), Object::Array(own)))?;
        let blocks: Vec<TextBlock> = reading_blocks(&alone, i)?.into_iter().filter(|b| !b.text.trim().is_empty()).collect();
        marks.push((!blocks.is_empty()).then_some(TextWatermark { blocks, opacity }));
    }
    let pages: Vec<usize> = marks.iter().enumerate().filter(|(_, m)| m.is_some()).map(|(i, _)| i).collect();
    if pages.is_empty() {
        return Ok(None);
    }
    let mut without = doc.clone();
    remove_marks(&mut without, &pages, MarkKind::Watermark)?;
    Ok(Some(Apart { without, of_page: marks }))
}

/// The opacity a watermark's content sets: its graphics state is named after it (`/PCGS50 gs`).
fn opacity(doc: &Document, mark: &Object) -> Option<f64> {
    let Object::Stream(stream) = &*doc.resolve(mark) else { return None };
    let content = stream.decoded_within(1 << 20).ok()?;
    let text = String::from_utf8_lossy(&content);
    let (_, after) = text.split_once("/PCGS")?;
    let percent: f64 = after.split_ascii_whitespace().next()?.parse().ok()?;
    Some((percent / 100.0).clamp(0.0, 1.0))
}
