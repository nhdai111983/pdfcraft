//! NexusOffice: a page's text watermark as a watermark of the Word document: text drawn behind the
//! page from its section's header, so it is no paragraph of the document and moves nothing.

use craft_opc::{PackageOut, RT_BASE, RelOut, RelsOut};
use craft_xml::esc;

use crate::layout::Block;

/// A text watermark, apart from the page's own text.
#[derive(Clone, Debug, PartialEq)]
pub struct Watermark {
    pub lines: Vec<Block>,
    /// 0 (not seen) to 1.
    pub opacity: f64,
}

/// The longest side a shape gets, in points (Word's largest page).
const MAX_SIDE: f64 = 1584.0;
/// Characters of a watermark's text.
const MAX_TEXT: usize = 1000;

/// The headers of a document with watermarks: each different one once, the empty one for pages
/// without (a section without a header of its own would show the one before it). None at all when
/// no page has a watermark.
pub(crate) struct Headers {
    parts: Vec<String>,
    of_page: Vec<usize>,
}

impl Headers {
    pub(crate) fn new(watermarks: &[Option<Watermark>]) -> Headers {
        let mut out = Headers { parts: Vec::new(), of_page: Vec::new() };
        if watermarks.iter().all(Option::is_none) {
            return out;
        }
        let mut known = std::collections::HashMap::new();
        for mark in watermarks {
            let part = mark.as_ref().map(shape).unwrap_or_default();
            let next = known.len();
            let at = *known.entry(part.clone()).or_insert(next);
            if at == next {
                out.parts.push(part);
            }
            out.of_page.push(at);
        }
        out
    }

    /// What the section of page `page` says of its header.
    pub(crate) fn reference(&self, page: usize) -> String {
        self.of_page.get(page).map(|n| format!("<w:headerReference w:type=\"default\" r:id=\"rIdHeader{n}\"/>")).unwrap_or_default()
    }

    pub(crate) fn add_to(&self, pkg: &mut PackageOut, rels: &mut RelsOut) {
        for (n, shape) in self.parts.iter().enumerate() {
            let target = format!("header{n}.xml");
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:v=\"urn:schemas-microsoft-com:vml\" xmlns:o=\"urn:schemas-microsoft-com:office:office\" xmlns:w10=\"urn:schemas-microsoft-com:office:word\"><w:p>{shape}</w:p></w:hdr>"
            );
            pkg.xml_part(&format!("word/{target}"), "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml", xml.into_bytes());
            rels.items.push(RelOut { id: format!("rIdHeader{n}"), ty: format!("{RT_BASE}header"), target, external: false });
        }
    }
}

/// How long and how high `line` is along its own direction. Its box is upright, so a turned
/// line's length comes from the box's longer reach (as a quarter turn has no width to divide by).
fn length(line: &Block) -> f64 {
    let (w, h) = (line.rect[2] - line.rect[0], line.rect[3] - line.rect[1]);
    let (sin, cos) = line.rotation.to_radians().sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    let along = if cos >= sin { (w - line.size * sin) / cos } else { (h - line.size * cos) / sin };
    if along.is_finite() { along.max(1.0) } else { 1.0 }
}

/// The run that draws `mark` in the middle of the page, behind its text.
fn shape(mark: &Watermark) -> String {
    let Some(first) = mark.lines.first() else { return String::new() };
    let text: Vec<&str> = mark.lines.iter().map(|l| l.text.trim()).collect();
    let text: String = text.join(" ").chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect();
    let size = if first.size.is_finite() { first.size.clamp(1.0, MAX_SIDE) } else { 36.0 };
    let width: f64 = mark.lines.iter().map(length).sum();
    // The letters with their marks and tails; a longer line than a page keeps its proportions.
    let fit = (MAX_SIDE / width.max(1.0)).min(1.0);
    let (width, height) = (width * fit, size * 1.2 * fit);
    let turn = if first.rotation.is_finite() { (360.0 - first.rotation).rem_euclid(360.0) } else { 0.0 };
    let colour = crate::hex(first.color).unwrap_or_else(|| "000000".into());
    let opacity = if mark.opacity.is_finite() { mark.opacity.clamp(0.0, 1.0) } else { 1.0 };
    let font = if first.font.is_empty() { "Arial" } else { first.font.as_str() };
    let weight = if first.bold { ";font-weight:bold" } else { "" };
    let slant = if first.italic { ";font-style:italic" } else { "" };
    format!(
        "<w:r><w:pict><v:shapetype id=\"_x0000_t136\" coordsize=\"21600,21600\" o:spt=\"136\" path=\"m,l21600,m,21600l21600,21600e\"><v:path textpathok=\"t\"/><v:textpath on=\"t\" fitshape=\"t\"/></v:shapetype>\
<v:shape id=\"Watermark\" type=\"#_x0000_t136\" style=\"position:absolute;margin-left:0;margin-top:0;width:{width:.1}pt;height:{height:.1}pt;rotation:{turn:.1};z-index:-251658240;mso-position-horizontal:center;mso-position-horizontal-relative:page;mso-position-vertical:center;mso-position-vertical-relative:page\" fillcolor=\"#{colour}\" stroked=\"f\">\
<v:fill opacity=\"{opacity:.2}\"/><v:textpath style=\"font-family:&quot;{}&quot;;font-size:1pt{weight}{slant}\" string=\"{}\"/><w10:wrap anchorx=\"page\" anchory=\"page\"/></v:shape></w:pict></w:r>",
        esc(&font.replace(['"', ';'], "")),
        esc(&text).replace('"', "&quot;")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, rect: [f64; 4], rotation: f64) -> Block {
        Block {
            text: text.into(),
            rect,
            size: 40.0,
            bold: false,
            italic: false,
            color: [1.0, 0.0, 0.0],
            rotation,
            space_around: [false; 2],
            font: String::new(),
        }
    }

    fn number(shape: &str, name: &str) -> f64 {
        let after = shape.split(&format!(";{name}:")).nth(1).unwrap();
        after.split(|c: char| !(c.is_ascii_digit() || c == '.')).next().unwrap().parse().unwrap()
    }

    /// The line's own length whatever way it is turned, and text and fonts that would end the
    /// attribute they stand in don't.
    #[test]
    fn a_turned_line_keeps_its_length_and_its_text_stays_text() {
        // 300 long and 40 high, turned 45°: its box is (300 + 40) / √2 each way.
        let side = 340.0 / std::f64::consts::SQRT_2;
        for (rect, turn, want) in [([0.0, 0.0, 300.0, 40.0], 0.0, 0.0), ([0.0, 0.0, side, side], 45.0, 315.0), ([0.0, 0.0, 40.0, 300.0], 90.0, 270.0)]
        {
            let s = shape(&Watermark { lines: vec![line("MẬT", rect, turn)], opacity: 0.5 });
            assert!((number(&s, "width") - 300.0).abs() < 1.0 && (number(&s, "rotation") - want).abs() < 0.1, "{s}");
        }
        let mut odd = line("a\"b<c>&", [0.0, 0.0, f64::NAN, f64::INFINITY], f64::NAN);
        odd.font = "x\";color:red".into();
        let s = shape(&Watermark { lines: vec![odd], opacity: f64::NAN });
        assert!(s.contains("string=\"a&quot;b&lt;c&gt;&amp;\"") && !s.contains("NaN") && !s.contains("inf"), "{s}");
    }

    #[test]
    fn a_page_without_a_watermark_does_not_take_the_one_before() {
        let mark = Some(Watermark { lines: vec![line("MẬT", [0.0, 0.0, 300.0, 40.0], 0.0)], opacity: 0.5 });
        let h = Headers::new(&[mark.clone(), None, mark]);
        assert_eq!((h.reference(0), h.parts.len()), (h.reference(2), 2));
        assert!(h.reference(1) != h.reference(0) && !h.reference(1).is_empty());
        assert!(Headers::new(&[None, None]).reference(0).is_empty());
    }
}
