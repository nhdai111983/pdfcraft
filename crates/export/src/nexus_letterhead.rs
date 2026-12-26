//! NexusOffice: the head of a Vietnamese official letter, for the Word export. The agency, the
//! letter's number and its subject stand on the left, the country's name, its motto and the date on
//! the right, each line in the middle of its column, with no lines drawn between. One column after
//! the other they fill half a page; Word keeps them side by side in a table without borders.
//!
//! Only the country's name, its motto or the Party's name starts one: two columns of anything else
//! (a newspaper, a list beside a list) are left as they are.

use crate::layout::{Block, Cell, Page, Table};

/// The consonants ([`consonants`]) of "xã hội chủ nghĩa Việt Nam", "Độc lập Tự do Hạnh phúc" and
/// "Cộng sản Việt Nam".
const RIGHT: [&str; 3] = ["xhchnghvtnm", "clptdhnhphc", "cngsnvtnm"];
/// The longest line of the head, with its neighbour if the page joins them, in characters.
const MAX_CHARS: usize = 120;
/// The most lines of a head, both columns together.
const MAX_LINES: usize = 20;
/// How far under a line, in font sizes, the next line of the head can be.
const MAX_GAP: f64 = 2.8;
/// Room beside the widest line, so that Word doesn't wrap it, in points.
const ROOM: f64 = 8.0;

/// The ASCII consonants of `text` in small letters: what is left of a Vietnamese phrase however
/// its marks are encoded, or misread on a scan.
fn consonants(text: &str) -> String {
    text.chars().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_lowercase()).filter(|c| !"aeiouy".contains(*c)).collect()
}

fn height(b: &Block) -> f64 {
    b.rect[3] - b.rect[1]
}

/// Whether two blocks stand on one line.
fn beside(a: &Block, b: &Block) -> bool {
    a.rect[3].min(b.rect[3]) - a.rect[1].max(b.rect[1]) > 0.5 * height(a).min(height(b))
}

/// The lines found so far.
struct Head<'a> {
    /// Where the columns part.
    split: f64,
    /// Each line's place among the page's blocks, and whether it is on the right.
    lines: Vec<(usize, &'a Block, bool)>,
}

impl<'a> Head<'a> {
    /// The box around one column's lines.
    fn column(&self, right: bool) -> Option<[f64; 4]> {
        let of = self.lines.iter().filter(|l| l.2 == right).map(|l| l.1.rect);
        of.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    }

    /// Adds `block` when it is the head's next line, up or down; whether it was.
    fn take(&mut self, at: usize, block: &'a Block) -> bool {
        let right = block.rect[0] >= self.split;
        if self.lines.len() >= MAX_LINES || (!right && block.rect[2] > self.split) || block.text.chars().count() > MAX_CHARS {
            return false;
        }
        // The letter itself starts with whom it is to.
        if consonants(&block.text).starts_with("knhg") {
            return false;
        }
        let gap = |l: &Block| (l.rect[1] - block.rect[3]).max(block.rect[1] - l.rect[3]);
        let near = self.lines.iter().any(|l| gap(l.1) <= MAX_GAP * block.size.max(l.1.size));
        let centre = |r: [f64; 4]| (r[0] + r[2]) / 2.0;
        let centred = self.column(right).is_some_and(|c| (centre(c) - centre(block.rect)).abs() <= 2.0 * block.size);
        let paired = self.lines.iter().any(|l| l.2 != right && beside(l.1, block));
        let fits = near && (centred || paired);
        if fits {
            self.lines.push((at, block, right));
        }
        fits
    }
}

/// The lines of the head on `page`, both columns.
fn head(page: &Page) -> Option<Head<'_>> {
    let upright = |b: &Block| b.rotation.abs() < 0.5 && b.rect.iter().all(|v| v.is_finite()) && !b.text.trim().is_empty();
    // In the upper part of the page and right of its middle.
    let names_the_country = |b: &Block| {
        b.text.chars().count() <= MAX_CHARS
            && b.rect[1] >= 0.6 * page.height
            && b.rect[0] + b.rect[2] >= page.width
            && RIGHT.iter().any(|r| consonants(&b.text).contains(r))
    };
    let mut blocks: Vec<(usize, &Block)> = page.blocks.iter().enumerate().filter(|(_, b)| upright(b)).collect();
    blocks.sort_by(|a, b| b.1.rect[3].total_cmp(&a.1.rect[3]).then(a.1.rect[0].total_cmp(&b.1.rect[0])));
    let start = blocks.iter().position(|(_, b)| names_the_country(b))?;
    let (at, first) = *blocks.get(start)?;
    let left = blocks.iter().filter(|(_, b)| b.rect[2] < first.rect[0] && beside(b, first));
    let (agency_at, agency) = *left.max_by(|a, b| a.1.rect[2].total_cmp(&b.1.rect[2]))?;
    let mut head = Head { split: (agency.rect[2] + first.rect[0]) / 2.0, lines: vec![(at, first, true), (agency_at, agency, false)] };
    // Up and down, each time to the first block that is not of the head.
    let (above, below) = blocks.split_at_checked(start)?;
    for way in [above.iter().rev().collect::<Vec<_>>(), below.iter().collect()] {
        for (i, b) in way {
            if !head.lines.iter().any(|l| l.0 == *i) && !head.take(*i, b) {
                break;
            }
        }
    }
    Some(head)
}

/// The head as a table: lines that stand on one line are one row.
fn table(page: &Page, head: &Head) -> Option<Table> {
    let (left, right) = (head.column(false)?, head.column(true)?);
    let mut lines: Vec<(&Block, bool)> = head.lines.iter().map(|l| (l.1, l.2)).collect();
    lines.sort_by(|a, b| b.0.rect[3].total_cmp(&a.0.rect[3]).then(a.1.cmp(&b.1)));
    let mut rows: Vec<[Option<&Block>; 2]> = Vec::new();
    for (block, on_right) in lines {
        let side = usize::from(on_right);
        let pairs = |row: &[Option<&Block>; 2]| row[side].is_none() && row[1 - side].is_some_and(|b| beside(b, block));
        match rows.last_mut().filter(|r| pairs(r)) {
            Some(row) => row[side] = Some(block),
            None => rows.push(if on_right { [None, Some(block)] } else { [Some(block), None] }),
        }
    }
    let cell = |b: Option<&Block>| match b {
        Some(b) => Cell { text: b.text.trim().to_string(), size: b.size, bold: b.bold, italic: b.italic, color: b.color, span: 1 },
        None => Cell { text: String::new(), size: 11.0, bold: false, italic: false, color: [0.0; 3], span: 1 },
    };
    // From one edge of the page's text to the other, with the columns' lines in their middles.
    let text = crate::layout::text_column(page)?;
    let from = text[0].min(left[0] - ROOM);
    let split = head.split.max(left[2] + ROOM).min(right[0] - ROOM);
    let to = text[1].max(right[2] + ROOM);
    Some(Table {
        rect: [from, left[1].min(right[1]), to, left[3].max(right[3])],
        cols: vec![from, split],
        rows: rows.into_iter().map(|r| r.map(cell).into()).collect(),
        ruled: None,
        centred: true,
    })
}

/// `page` in three: what stands over the head of its letter, the head as a table, and the rest.
pub(crate) fn split_head(page: &Page) -> Option<(Page, Table, Page)> {
    let head = head(page)?;
    let table = table(page, &head)?;
    let (mut over, mut rest) = (page.clone(), page.clone());
    let [_, bottom, _, top] = table.rect;
    let is_over = |r: &[f64; 4]| r[1] + r[3] > top + bottom && r[1] >= top - 1.0;
    let mut at = 0;
    over.blocks.retain(|b| {
        at += 1;
        !head.lines.iter().any(|l| l.0 == at - 1) && is_over(&b.rect)
    });
    at = 0;
    rest.blocks.retain(|b| {
        at += 1;
        !head.lines.iter().any(|l| l.0 == at - 1) && !is_over(&b.rect)
    });
    over.images.retain(|i| is_over(&i.rect));
    rest.images.retain(|i| !is_over(&i.rect));
    Some((over, table, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page of 12-point lines: their text, the middle of each and its height on the page.
    fn page(lines: &[(&str, f64, f64)]) -> Page {
        let block = |(text, x, y): &(&str, f64, f64)| {
            let half = text.chars().count() as f64 * 3.2;
            Block {
                text: (*text).into(),
                rect: [x - half, *y, x + half, y + 13.0],
                size: 12.0,
                bold: false,
                italic: false,
                color: [0.0; 3],
                rotation: 0.0,
                space_around: [false; 2],
                font: String::new(),
            }
        };
        Page { width: 595.0, height: 842.0, blocks: lines.iter().map(block).collect(), ..Page::default() }
    }

    const LETTER: [(&str, f64, f64); 9] = [
        ("Mẫu số 01", 297.0, 815.0),
        ("BỘ TÀI CHÍNH", 150.0, 780.0),
        ("CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM", 410.0, 780.0),
        ("CỤC QUẢN LÝ GIÁ", 150.0, 764.0),
        ("Độc lập - Tự do - Hạnh phúc", 410.0, 764.0),
        ("Số: 25/CV-QLG", 150.0, 736.0),
        ("Hà Nội, ngày 26 tháng 12 năm 2026", 410.0, 736.0),
        ("V/v báo giá vật tư", 150.0, 720.0),
        ("Kính gửi: Sở Tài chính", 150.0, 690.0),
    ];

    fn texts(page: &Page) -> Vec<&str> {
        page.blocks.iter().map(|b| b.text.as_str()).collect()
    }

    #[test]
    fn a_letters_head_is_two_columns_side_by_side() {
        let p = page(&LETTER);
        let (over, table, rest) = split_head(&p).unwrap();
        let rows: Vec<Vec<&str>> = table.rows.iter().map(|r| r.iter().map(|c| c.text.as_str()).collect()).collect();
        assert_eq!(rows, [[LETTER[1].0, LETTER[2].0], [LETTER[3].0, LETTER[4].0], [LETTER[5].0, LETTER[6].0], [LETTER[7].0, ""]]);
        assert_eq!((texts(&over), texts(&rest)), (vec!["Mẫu số 01"], vec!["Kính gửi: Sở Tài chính"]));
        assert!(table.ruled.is_none() && table.cols[1] > p.blocks[1].rect[2] && table.cols[1] < p.blocks[2].rect[0]);
        // Marks a scan loses don't hide it.
        let mut scan = p.clone();
        scan.blocks[2].text = "CONG HOA XA HOI CHU NGHIA VIET NAM".into();
        scan.blocks[4].text = "Dộc lap Tự do Hanh phúc".into();
        assert_eq!(split_head(&scan).unwrap().1.rows.len(), 4);
    }

    #[test]
    fn other_columns_and_a_head_of_one_are_left_alone() {
        let without = |skip: &[usize]| page(&LETTER.iter().enumerate().filter(|(i, _)| !skip.contains(i)).map(|(_, l)| *l).collect::<Vec<_>>());
        assert!(split_head(&without(&[2, 4])).is_none(), "nothing names the country");
        assert!(split_head(&without(&[1, 3, 5, 7, 8])).is_none(), "nothing on the left");
        // Low on the page, or in the middle of it.
        let mut low = page(&LETTER);
        low.blocks.iter_mut().for_each(|b| (b.rect[1], b.rect[3]) = (b.rect[1] - 400.0, b.rect[3] - 400.0));
        assert!(split_head(&low).is_none());
        assert!(split_head(&page(&[("1.", 60.0, 780.0), ("Cộng hòa xã hội chủ nghĩa Việt Nam", 200.0, 780.0)])).is_none());
        // Two columns of news, and body text that runs across under the head.
        let news: Vec<(&str, f64, f64)> =
            (0..10).flat_map(|i| [150.0, 440.0].map(|x| ("Tin trong nước và quốc tế hôm nay", x, 780.0 - 15.0 * f64::from(i)))).collect();
        assert!(split_head(&page(&news)).is_none());
        let mut body = LETTER[..7].to_vec();
        body.push(("Thực hiện kế hoạch công tác năm 2027, Cục Quản lý giá đề nghị các đơn vị", 300.0, 716.0));
        body.push(("Trân trọng", 150.0, 700.0));
        assert_eq!(texts(&split_head(&page(&body)).unwrap().2).len(), 2, "what is under the body is not of the head");
    }
}
