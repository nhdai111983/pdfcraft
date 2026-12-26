//! Export a PDF ▸ Excel workbook (.xlsx, SpreadsheetML).
//!
//! Each page becomes a worksheet named by its page number. Its paragraphs and tables come in
//! reading order: a paragraph is one cell in column A, a detected table keeps its grid (a header
//! cell that spans sub-columns is merged across them, a ruled table gets cell borders) and each
//! column is sized from the table's column widths. A cell that is a plain number (`1234`,
//! `-5.25`) is written as a number so it can be summed; anything that could be read two ways
//! (`1.234`, `1,5`, `007`) stays text, except that `1.234` is a number in a table whose other
//! cells show that points group thousands (`15.750.000`), and on a Vietnamese page, whose numbers
//! [`crate::nexus_numbers`] reads. Pictures are not carried into the workbook.

use super::layout::{Item, MAX_COLS, Page, Table, items};
use crate::as_docx::core_properties_xml;
use crate::nexus_numbers::{Value, paragraph_value, table_values, vietnamese};
use craft_opc::{PackageOut, RelsOut};
use craft_xml::esc;
use std::fmt::Write as _;

/// SpreadsheetML's last row.
const MAX_ROWS: usize = 1_048_576;
/// A cell holds at most this many characters.
const MAX_CELL_CHARS: usize = 32_767;
/// Pages past this many go on the last worksheet, so a huge document stays one workbook.
const MAX_SHEETS: usize = 1_000;
/// Width of a character of Excel's default font, in points: column widths are in characters.
const CHAR_PT: f64 = 5.25;

const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The number formats of a workbook, beside the general one; a cell's style names one by its place.
#[derive(Default)]
struct Formats(Vec<String>);

impl Formats {
    /// What to add to a [`style`] for `format`.
    fn style(&mut self, format: String) -> usize {
        let at = self.0.iter().position(|f| *f == format).unwrap_or_else(|| {
            self.0.push(format);
            self.0.len() - 1
        });
        (at + 1) * STYLES
    }
}

/// A worksheet being filled: its rows of XML, merged ranges and column widths (in characters).
#[derive(Default)]
struct Sheet {
    rows: String,
    merges: Vec<String>,
    widths: Vec<Option<f64>>,
    next_row: usize,
}

impl Sheet {
    /// The next free row's number (1-based), or `None` when the sheet is full.
    fn take_row(&mut self) -> Option<usize> {
        if self.next_row >= MAX_ROWS {
            return None;
        }
        self.next_row += 1;
        Some(self.next_row)
    }

    fn paragraph(&mut self, text: &str, bold: bool, italic: bool, value: Value, formats: &mut Formats) {
        if text.trim().is_empty() {
            return;
        }
        let Some(r) = self.take_row() else { return };
        let mut row = String::new();
        value_cell(&mut row, 0, r, text, style(bold, italic, false), value, formats);
        let _ = write!(self.rows, "<row r=\"{r}\">{row}</row>");
    }

    /// `values`: what [`table_values`] says the cells are, on a Vietnamese page.
    fn table(&mut self, table: &Table, values: Option<Vec<Vec<Value>>>, formats: &mut Formats) {
        let ncols = table.cols.len().min(MAX_COLS);
        for c in 0..ncols {
            let left = table.cols.get(c).copied().unwrap_or(table.rect[0]);
            let right = table.cols.get(c + 1).copied().unwrap_or(table.rect[2]);
            let chars = ((right - left) / CHAR_PT).clamp(4.0, 60.0);
            if !chars.is_finite() {
                continue;
            }
            if self.widths.len() <= c {
                self.widths.resize(c + 1, None);
            }
            if let Some(w) = self.widths.get_mut(c) {
                *w = Some(w.map_or(chars, |w| w.max(chars)));
            }
        }
        let ruled = table.ruled.is_some();
        let grouped = values.is_none() && points_group(table);
        let mut values = values.unwrap_or_default().into_iter();
        for cells in &table.rows {
            let mut values = values.next().unwrap_or_default().into_iter();
            let Some(r) = self.take_row() else { return };
            let mut row = String::new();
            let mut col = 0usize;
            for c in cells {
                let value = values.next().unwrap_or(Value::Usual);
                if col >= MAX_COLS {
                    break;
                }
                let span = c.span.max(1).min(MAX_COLS - col);
                match grouped.then(|| point_grouped(&c.text)).flatten() {
                    Some(n) => number_cell(&mut row, col, r, &n, style(c.bold, c.italic, ruled)),
                    None => value_cell(&mut row, col, r, &c.text, style(c.bold, c.italic, ruled), value, formats),
                }
                if span > 1 {
                    // The covered cells carry the border too, so the merged cell's edge is drawn.
                    if ruled {
                        for k in col + 1..col + span {
                            let _ = write!(row, "<c r=\"{}{r}\" s=\"{}\"/>", column_name(k), style(false, false, true));
                        }
                    }
                    self.merges.push(format!("{}{r}:{}{r}", column_name(col), column_name(col + span - 1)));
                }
                col += span;
            }
            let _ = write!(self.rows, "<row r=\"{r}\">{row}</row>");
        }
    }

    /// A blank row between a table and what follows, as a reader would leave one.
    fn gap(&mut self) {
        let _ = self.take_row();
    }

    fn xml(&self) -> Vec<u8> {
        let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"{MAIN_NS}\" xmlns:r=\"{REL_NS}\">");
        if self.widths.iter().any(Option::is_some) {
            out.push_str("<cols>");
            for (i, w) in self.widths.iter().enumerate() {
                if let Some(w) = w {
                    let n = i + 1;
                    let _ = write!(out, "<col min=\"{n}\" max=\"{n}\" width=\"{w:.2}\" customWidth=\"1\"/>");
                }
            }
            out.push_str("</cols>");
        }
        if self.rows.is_empty() {
            out.push_str("<sheetData/>");
        } else {
            let _ = write!(out, "<sheetData>{}</sheetData>", self.rows);
        }
        if !self.merges.is_empty() {
            let _ = write!(out, "<mergeCells count=\"{}\">", self.merges.len());
            for m in &self.merges {
                let _ = write!(out, "<mergeCell ref=\"{m}\"/>");
            }
            out.push_str("</mergeCells>");
        }
        out.push_str("</worksheet>");
        out.into_bytes()
    }
}

/// How many cell formats [`style`] makes.
const STYLES: usize = 8;

/// The cell format index: bold and italic pick the font, `border` the ruled variant.
fn style(bold: bool, italic: bool, border: bool) -> usize {
    usize::from(bold) + 2 * usize::from(italic) + 4 * usize::from(border)
}

/// Column `i` (0-based) as Excel names it: A … Z, AA, AB …
fn column_name(mut i: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

/// `text` as a number when it can be read only one way: an optional minus, digits without a
/// leading zero (unless the whole part is `0`), and at most one decimal point with digits on both
/// sides, 15 significant digits at most so Excel keeps it exactly. Grouping separators and decimal
/// commas are left as text, since `1.234` is a thousand in some places and a fraction in others.
pub(crate) fn plain_number(text: &str) -> Option<&str> {
    let t = text.trim();
    let digits = t.strip_prefix('-').unwrap_or(t);
    let (whole, frac) = match digits.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (digits, None),
    };
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || frac.is_some_and(|f| !all_digits(f)) {
        return None;
    }
    if whole.len() > 1 && whole.starts_with('0') {
        return None;
    }
    // A thousands-grouped number written with points has exactly three digits after each one.
    if frac.is_some_and(|f| f.len() == 3) && whole != "0" {
        return None;
    }
    if whole.len() + frac.map_or(0, str::len) > 15 {
        return None;
    }
    Some(t)
}

/// `text` as a whole number when it is digits grouped in threes by points (`1.200`,
/// `-15.750.000`): the digits alone, 15 at most. `groups` is how many groups follow the first.
fn point_groups(text: &str) -> Option<(String, usize)> {
    let t = text.trim();
    let (sign, digits) = t.strip_prefix('-').map_or(("", t), |d| ("-", d));
    let mut parts = digits.split('.');
    let first = parts.next().filter(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()) && !p.starts_with('0'))?;
    let mut number = format!("{sign}{first}");
    let mut groups = 0;
    for part in parts {
        if part.len() != 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        number.push_str(part);
        groups += 1;
    }
    (groups > 0 && number.len() - sign.len() <= 15).then_some((number, groups))
}

/// [`point_groups`] of a cell in a table where points group ([`points_group`]).
fn point_grouped(text: &str) -> Option<String> {
    point_groups(text).map(|(number, _)| number)
}

/// Whether the points in `table`'s numbers group thousands, so `1.200` is twelve hundred: a cell
/// has two or more groups (`15.750.000` reads no other way), and none has a point followed by
/// other than three digits (`1.5`, a decimal point).
fn points_group(table: &Table) -> bool {
    let texts = || table.rows.iter().flatten().map(|c| c.text.trim());
    let decimal_point = |t: &str| {
        let digits = t.strip_prefix('-').unwrap_or(t);
        digits.split_once('.').is_some_and(|(w, f)| {
            let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            all_digits(w) && all_digits(f) && f.len() != 3
        })
    };
    texts().any(|t| point_groups(t).is_some_and(|(_, groups)| groups >= 2)) && !texts().any(decimal_point)
}

/// Appends cell (`col`, `row`) holding the number `n` in format `s`.
fn number_cell(out: &mut String, col: usize, row: usize, n: &str, s: usize) {
    let _ = write!(out, "<c r=\"{}{row}\" s=\"{s}\"><v>{n}</v></c>", column_name(col));
}

/// Appends cell (`col`, `row`) holding `text` in format `s`.
fn cell(out: &mut String, col: usize, row: usize, text: &str, s: usize) {
    if let Some(n) = plain_number(text) {
        number_cell(out, col, row, n, s);
        return;
    }
    text_cell(out, col, row, text, s);
}

/// Appends cell (`col`, `row`) holding `text`, which is `value`, in format `s`.
fn value_cell(out: &mut String, col: usize, row: usize, text: &str, s: usize, value: Value, formats: &mut Formats) {
    match value {
        Value::Number(n, format) => number_cell(out, col, row, &n, s + formats.style(format)),
        Value::Text => text_cell(out, col, row, text, s),
        Value::Usual => cell(out, col, row, text, s),
    }
}

/// Appends cell (`col`, `row`) holding `text` as text in format `s`.
fn text_cell(out: &mut String, col: usize, row: usize, text: &str, s: usize) {
    let name = column_name(col);
    let text: String = text.chars().take(MAX_CELL_CHARS).collect();
    if text.is_empty() {
        let _ = write!(out, "<c r=\"{name}{row}\" s=\"{s}\"/>");
        return;
    }
    let _ = write!(out, "<c r=\"{name}{row}\" s=\"{s}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", esc(&text));
}

fn styles_xml(formats: &Formats) -> Vec<u8> {
    /// The first number a workbook's own formats can have.
    const OWN: usize = 164;
    let font = |b: bool, i: bool| {
        format!("<font>{}{}<sz val=\"11\"/><name val=\"Calibri\"/></font>", if b { "<b/>" } else { "" }, if i { "<i/>" } else { "" })
    };
    let fonts: String = [(false, false), (true, false), (false, true), (true, true)].iter().map(|&(b, i)| font(b, i)).collect();
    let thin = "<left style=\"thin\"/><right style=\"thin\"/><top style=\"thin\"/><bottom style=\"thin\"/>";
    let mut xfs = String::new();
    let ids = std::iter::once(0).chain((0..formats.0.len()).map(|i| OWN + i));
    for (id, border, f) in ids.flat_map(|id| (0..STYLES).map(move |s| (id, s / 4, s % 4))) {
        let _ = write!(
            xfs,
            "<xf numFmtId=\"{id}\" fontId=\"{f}\" fillId=\"0\" borderId=\"{border}\" xfId=\"0\" applyFont=\"1\"{}{}/>",
            if border == 1 { " applyBorder=\"1\"" } else { "" },
            if id > 0 { " applyNumberFormat=\"1\"" } else { "" }
        );
    }
    let mut own = String::new();
    if !formats.0.is_empty() {
        let _ = write!(own, "<numFmts count=\"{}\">", formats.0.len());
        for (i, f) in formats.0.iter().enumerate() {
            let _ = write!(own, "<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>", OWN + i, esc(f).replace('"', "&quot;"));
        }
        own.push_str("</numFmts>");
    }
    let count = STYLES * (formats.0.len() + 1);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"{MAIN_NS}\">{own}\
<fonts count=\"4\">{fonts}</fonts>\
<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
<borders count=\"2\"><border><left/><right/><top/><bottom/><diagonal/></border><border>{thin}<diagonal/></border></borders>\
<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
<cellXfs count=\"{count}\">{xfs}</cellXfs>\
<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>\
</styleSheet>"
    )
    .into_bytes()
}

/// The pages as an Excel workbook: a worksheet per page, with its paragraphs and tables.
pub fn xlsx(pages: &[Page], title: &str) -> Vec<u8> {
    xlsx_with_language(pages, title, None)
}

/// [`xlsx`] for a document in `language` (a tag such as `vi-VN`), which says how its numbers are
/// written where its words are too few to tell.
pub fn xlsx_with_language(pages: &[Page], title: &str, language: Option<&str>) -> Vec<u8> {
    let mut formats = Formats::default();
    let mut vietnamese = vietnamese(pages, language).into_iter();
    let mut here = vietnamese.next().unwrap_or(false);
    let mut sheets = vec![Sheet::default()];
    let mut after_table = false;
    for item in items(pages) {
        match item {
            Item::PageBreak => {
                here = vietnamese.next().unwrap_or(false);
                if sheets.len() < MAX_SHEETS {
                    sheets.push(Sheet::default());
                    after_table = false;
                }
            }
            Item::Para(runs, level) => {
                let Some(sheet) = sheets.last_mut() else { continue };
                if std::mem::take(&mut after_table) {
                    sheet.gap();
                }
                let text: String = runs.iter().map(|r| r.text.as_str()).collect();
                let bold = level > 0 || runs.iter().all(|r| r.block.bold);
                let italic = runs.iter().all(|r| r.block.italic);
                let value = if here { paragraph_value(&text) } else { Value::Usual };
                sheet.paragraph(&text, bold, italic, value, &mut formats);
            }
            Item::Table(table) => {
                let Some(sheet) = sheets.last_mut() else { continue };
                if sheet.next_row > 0 {
                    sheet.gap();
                }
                sheet.table(&table, here.then(|| table_values(&table)), &mut formats);
                after_table = true;
            }
            Item::Img(_) => {}
        }
    }

    let mut pkg = PackageOut::default();
    let mut root_rels = RelsOut::default();
    root_rels.add("officeDocument", "xl/workbook.xml", false);
    root_rels.add("metadata/core-properties", "docProps/core.xml", false);
    pkg.rels("", &root_rels);

    let mut book_rels = RelsOut::default();
    let mut list = String::new();
    for (i, sheet) in sheets.iter().enumerate() {
        let n = i + 1;
        let id = book_rels.add("worksheet", &format!("worksheets/sheet{n}.xml"), false);
        let _ = write!(list, "<sheet name=\"{n}\" sheetId=\"{n}\" r:id=\"{id}\"/>");
        pkg.xml_part(
            &format!("xl/worksheets/sheet{n}.xml"),
            "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml",
            sheet.xml(),
        );
    }
    book_rels.add("styles", "styles.xml", false);
    pkg.rels("xl/workbook.xml", &book_rels);
    let book = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"{MAIN_NS}\" xmlns:r=\"{REL_NS}\"><sheets>{list}</sheets></workbook>"
    );
    pkg.xml_part("xl/workbook.xml", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml", book.into_bytes());
    pkg.xml_part("xl/styles.xml", "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml", styles_xml(&formats));
    pkg.xml_part("docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml", core_properties_xml(title));
    pkg.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{column_name, plain_number};

    #[test]
    fn only_numbers_that_read_one_way_become_numbers() {
        for n in ["0", "42", "-5.25", "0.125", "1234567"] {
            assert_eq!(plain_number(n), Some(n), "{n} is a number");
        }
        for t in ["007", "1.234", "1,5", "1 000", "12a", "", "-", "1.", ".5", "1234567890123456"] {
            assert_eq!(plain_number(t), None, "{t:?} stays text");
        }
    }

    #[test]
    fn columns_past_z_take_two_letters() {
        assert_eq!([column_name(0), column_name(25), column_name(26), column_name(27), column_name(701)], ["A", "Z", "AA", "AB", "ZZ"]);
    }
}
