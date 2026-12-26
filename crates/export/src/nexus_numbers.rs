//! NexusOffice: numbers as Vietnamese writes them, for the Excel export. Points group thousands and a
//! comma starts the decimals ("1.234.567", "12,5"), so "1.500" is fifteen hundred, which in an
//! English document is one and a half.
//!
//! Only a page written in Vietnamese is read this way, and what its table says comes before what
//! the language says: a column with "12.5" in it does not group with points. Phone and tax numbers,
//! accounts, codes, dates and whatever could be read two ways stay text, as they were.

use crate::layout::{Page, Table};

/// A spreadsheet keeps this many digits of a number.
const MAX_DIGITS: usize = 15;
/// Digits in a row that nobody groups: an identity card, a tax number or an account, not a count.
const IDENTIFIER_DIGITS: usize = 9;
/// Rows a table's header can have.
const HEADER_ROWS: usize = 3;

/// Column names (without marks, see [`plain`]) of what is written in digits but is no number.
const IDENTIFIERS: [&str; 24] = [
    "ma",
    "ms",
    "mst",
    "ma so",
    "so thue",
    "đien thoai",
    "đt",
    "sđt",
    "hotline",
    "fax",
    "tai khoan",
    "so tk",
    "stk",
    "cccd",
    "cmnd",
    "can cuoc",
    "ho chieu",
    "so hieu",
    "ky hieu",
    "hoa đon",
    "so hđ",
    "chung tu",
    "so ct",
    "van ban",
];
/// Column names of amounts, which win over [`IDENTIFIERS`] ("Tiền hóa đơn").
const AMOUNTS: [&str; 4] = ["tien", "gia", "so du", "phi"];
/// Column names of a row's place in the list: "1.10" is an outline's tenth item.
const PLACES: [&str; 4] = ["stt", "tt", "so tt", "muc"];
/// Column names of dates ("25.12"), but for a count of days.
const DATES: [&str; 2] = ["ngay", "thang"];
const COUNTS: [&str; 2] = ["so ngay", "so thang"];
/// The ways the currency is written, beside "đ" with a point after it.
const CURRENCY: [&str; 8] = ["đ", "₫", "vnd", "vnđ", "đồng", "đ.", "vnd.", MISREAD];
/// How a scan's "đ" is often read; only a grouped number has it.
const MISREAD: &str = "d";

/// What a cell of a Vietnamese page is in the workbook.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    /// Text, whatever it looks like.
    Text,
    /// What it is on any page: a number when it reads only one way.
    Usual,
    /// A number (as SpreadsheetML writes it) and the format that shows it as on the page.
    Number(String, String),
}

/// Which of `pages` are written in Vietnamese. The words decide, as a document often names another
/// language than its own; `language` (its own or the one its scans were read in) does where there
/// are too few of them.
pub(crate) fn vietnamese(pages: &[Page], language: Option<&str>) -> Vec<bool> {
    let counts: Vec<[usize; 2]> = pages.iter().map(letters).collect();
    let all = counts.iter().fold([0, 0], |a, c| [a[0] + c[0], a[1] + c[1]]);
    let named = language.is_some_and(|l| l.split(['-', '_', '+']).next().is_some_and(|l| l.eq_ignore_ascii_case("vi")));
    let whole = says(all).unwrap_or(named);
    counts.into_iter().map(|c| says(c).unwrap_or(whole)).collect()
}

/// The letters of a page, and those of them that only Vietnamese has.
fn letters(page: &Page) -> [usize; 2] {
    let own = |c: char| matches!(c, '\u{1EA0}'..='\u{1EF9}' | 'ơ' | 'Ơ' | 'ư' | 'Ư' | 'đ' | 'Đ' | '\u{31B}' | '\u{323}' | '\u{309}');
    page.blocks.iter().flat_map(|b| b.text.chars()).fold([0, 0], |[all, vi], c| [all + usize::from(c.is_alphabetic()), vi + usize::from(own(c))])
}

/// Whether so many letters are Vietnamese; `None` when there are too few to say.
fn says([all, own]: [usize; 2]) -> Option<bool> {
    // About one letter in six is, in running text; one in twenty leaves room for names and codes.
    if own >= 3 && own * 20 >= all { Some(true) } else { (all >= 120).then_some(false) }
}

/// A number as it is written.
#[derive(Clone, Debug, Default, PartialEq)]
struct Written {
    negative: bool,
    /// Negative by parentheses, as accounts are.
    parentheses: bool,
    whole: String,
    /// How many groups follow the first one.
    groups: usize,
    decimals: String,
    before: String,
    after: String,
    percent: bool,
    currency: bool,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `text` without its sign, currency and percent sign, and what these were.
fn bare(text: &str) -> (&str, Written) {
    let mut w = Written::default();
    let mut t = text.trim();
    if let Some(inside) = t.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        (t, w.negative, w.parentheses) = (inside.trim(), true, true);
    }
    let sign = |t: &mut &str, w: &mut Written| {
        if let Some(rest) = t.strip_prefix(['-', '−']).filter(|_| !w.negative) {
            (*t, w.negative) = (rest, true);
        }
    };
    sign(&mut t, &mut w);
    let spaces = |s: &str| s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect::<String>();
    let is_currency = |s: &str| CURRENCY.contains(&s.trim().to_lowercase().as_str());
    let end = t.rfind(|c: char| c.is_ascii_digit()).map_or(0, |i| i + 1);
    let (number, after) = t.split_at_checked(end).unwrap_or((t, ""));
    if !after.is_empty() && (after.trim() == "%" || is_currency(after)) {
        (t, w.percent, w.currency, w.after) = (number, after.trim() == "%", after.trim() != "%", spaces(after));
    } else {
        let start = t.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
        let (before, number) = t.split_at_checked(start).unwrap_or(("", t));
        if is_currency(before) {
            (t, w.currency, w.before) = (number, true, spaces(before));
        }
    }
    (t, w)
}

/// `text` as a number whose points group and whose comma starts the decimals; `None` for anything
/// else, a leading zero included.
fn written(text: &str) -> Option<Written> {
    let (t, mut w) = bare(text);
    let (whole, decimals) = t.split_once(',').map_or((t, None), |(a, b)| (a, Some(b)));
    if decimals.is_some_and(|d| !digits(d)) {
        return None;
    }
    let mut groups = whole.split('.');
    let first = groups.next().filter(|g| digits(g) && (g.len() == 1 || !g.starts_with('0')))?;
    w.whole.push_str(first);
    for g in groups {
        if first.len() > 3 || first == "0" || g.len() != 3 || !digits(g) {
            return None;
        }
        w.whole.push_str(g);
        w.groups += 1;
    }
    w.decimals.push_str(decimals.unwrap_or_default());
    // "(1)" is a note's mark.
    let sure = w.groups > 0 || !(w.parentheses || w.after.trim() == MISREAD || w.before.trim() == MISREAD);
    (sure && w.whole.len() + w.decimals.len() <= MAX_DIGITS).then_some(w)
}

/// Whether `text` is a number whose point starts the decimals or whose commas group.
fn point_is_decimal(text: &str) -> bool {
    let t = bare(text).0;
    let (whole, decimals) = t.split_once('.').map_or((t, None), |(a, b)| (a, Some(b)));
    let groups = whole.split(',').count() - 1;
    let grouped = whole.split(',').all(digits) && whole.split(',').skip(1).all(|g| g.len() == 3);
    grouped
        && match decimals {
            Some(d) => digits(d) && (d.len() != 3 || groups > 0),
            None => groups > 1,
        }
}

/// Whether `text` is a mobile number written from the country code, "84.912.345.678": the
/// groups of a sum, but a phone in any column that is not one of amounts.
fn international_mobile(text: &str) -> bool {
    written(text).is_some_and(|w| {
        w.groups == 3
            && !w.negative
            && !w.currency
            && !w.percent
            && w.decimals.is_empty()
            && w.whole.strip_prefix("84").is_some_and(|rest| rest.starts_with(['3', '5', '7', '8', '9']))
    })
}

/// Whether `text` is a month and a year, "12.2026".
fn month_and_year(text: &str) -> bool {
    text.trim().split_once('.').is_some_and(|(month, year)| {
        year.len() == 4
            && digits(year)
            && (year.starts_with("19") || year.starts_with("20"))
            && month.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
    })
}

impl Written {
    /// Whether the comma can only start decimals.
    fn decimal_for_sure(&self) -> bool {
        !self.decimals.is_empty() && (self.decimals.len() != 3 || self.groups > 0 || self.whole == "0")
    }

    /// Whether it reads one way whatever is around it. The đồng has no thousandths.
    fn sure(&self) -> bool {
        self.groups > 1 || (self.groups == 1 && (self.currency || !self.decimals.is_empty()))
    }

    fn value(&self) -> Value {
        let (mut whole, mut decimals) = (self.whole.clone(), self.decimals.clone());
        if self.percent {
            // A hundredth: the point moves two digits, so nothing is rounded.
            let all = format!("00{whole}");
            let (a, b) = all.split_at_checked(all.len() - 2).unwrap_or((&all, ""));
            decimals = format!("{b}{decimals}");
            whole = a.trim_start_matches('0').to_string();
            if whole.is_empty() {
                whole.push('0');
            }
        }
        let sign = if self.negative { "-" } else { "" };
        let decimals = decimals.trim_end_matches('0');
        let number = if decimals.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{decimals}") };

        let mut format = String::from(if self.groups > 0 { "#,##0" } else { "0" });
        if !self.decimals.is_empty() {
            format.push('.');
            format.extend(self.decimals.chars().map(|_| '0'));
        }
        if self.percent {
            format.push_str(&self.after);
        } else {
            let quoted = |s: &str| if s.is_empty() { String::new() } else { format!("\"{s}\"") };
            format = format!("{}{format}{}", quoted(&self.before), quoted(&self.after));
        }
        if self.parentheses {
            format = format!("{format};({format})");
        }
        Value::Number(number, format)
    }
}

/// `text` in small letters without marks (đ stays), its words a space apart, with one at both ends.
fn plain(text: &str) -> String {
    const MARKED: [(&str, char); 6] =
        [("àáảãạăằắẳẵặâầấẩẫậ", 'a'), ("èéẻẽẹêềếểễệ", 'e'), ("ìíỉĩị", 'i'), ("òóỏõọôồốổỗộơờớởỡợ", 'o'), ("ùúủũụưừứửữự", 'u'), ("ỳýỷỹỵ", 'y')];
    let mut out = String::from(" ");
    for c in text.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36F}').contains(c)) {
        let c = MARKED.iter().find(|(marked, _)| marked.contains(c)).map_or(c, |m| m.1);
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

fn names(header: &str, words: &[&str]) -> bool {
    words.iter().any(|w| header.contains(&format!(" {w} ")))
}

/// What a table's column is called and what the numbers in it show.
#[derive(Default)]
struct Column {
    header: String,
    /// A number was met: what follows is not the header.
    begun: bool,
    /// "12.5" or "1,234,567" is in it.
    point_decimal: bool,
    /// "1.234.567" or "12,5" is.
    comma_decimal: bool,
    /// "12,5" is, so "1,250" is one and a quarter.
    decimals: bool,
}

impl Column {
    fn is_place(&self) -> bool {
        names(&self.header, &PLACES)
    }
    fn is_date(&self) -> bool {
        names(&self.header, &DATES) && !names(&self.header, &COUNTS) && !names(&self.header, &AMOUNTS)
    }
    fn is_identifier(&self) -> bool {
        names(&self.header, &IDENTIFIERS) && !names(&self.header, &AMOUNTS)
    }
}

/// What each cell of `table`, on a Vietnamese page, is.
pub(crate) fn table_values(table: &Table) -> Vec<Vec<Value>> {
    let mut columns: Vec<Column> = Vec::new();
    columns.resize_with(table.cols.len().max(1), Column::default);
    for (r, row) in table.rows.iter().enumerate() {
        let mut at = 0;
        for cell in row {
            let from = at;
            at += cell.span.max(1);
            let starts_number = bare(&cell.text).0.starts_with(|c: char| c.is_ascii_digit());
            let number = written(&cell.text);
            for column in columns.iter_mut().take(at).skip(from) {
                if starts_number {
                    column.begun = true;
                } else if r < HEADER_ROWS && !column.begun {
                    column.header.push_str(&plain(&cell.text));
                }
                if cell.span > 1 {
                    continue;
                }
                column.point_decimal |= point_is_decimal(&cell.text);
                let decimal = number.as_ref().is_some_and(Written::decimal_for_sure);
                column.decimals |= decimal;
                column.comma_decimal |= decimal || number.as_ref().is_some_and(Written::sure);
            }
        }
    }
    let table_points = columns.iter().any(|c| c.point_decimal && !c.is_place());
    let one = |at: usize, left: Option<&str>, text: &str| {
        let Some(column) = columns.get(at) else { return Value::Usual };
        // In a form without a header the name stands to the left.
        let form = column.header.trim().is_empty() && left.is_some_and(|l| names(&plain(l), &IDENTIFIERS) && !names(&plain(l), &AMOUNTS));
        let phone = international_mobile(text) && !names(&column.header, &AMOUNTS);
        if column.is_identifier() || form || phone || ((column.is_place() || column.is_date()) && text.contains(['.', ','])) {
            return Value::Text;
        }
        let points = column.point_decimal || (table_points && !column.comma_decimal);
        value(text, points, column.decimals)
    };
    let row_values = |row: &Vec<crate::layout::Cell>| {
        let mut at = 0;
        let mut left: Option<&str> = None;
        row.iter()
            .map(|cell| {
                let v = one(at, left, &cell.text);
                at += cell.span.max(1);
                left = Some(&cell.text);
                v
            })
            .collect()
    };
    table.rows.iter().map(row_values).collect()
}

/// What a paragraph on a Vietnamese page is: there is nothing around it to say what "1.500" means.
pub(crate) fn paragraph_value(text: &str) -> Value {
    if international_mobile(text) { Value::Text } else { value(text, true, false) }
}

/// What `text` is. `points`: a point may start decimals here; `decimals`: a comma does.
fn value(text: &str, points: bool, decimals: bool) -> Value {
    let Some(w) = written(text) else { return if month_and_year(text) { Value::Text } else { Value::Usual } };
    if w.sure() {
        return w.value();
    }
    let undecorated = !w.percent && !w.currency;
    if w.groups == 0 && w.decimals.is_empty() {
        return match undecorated {
            true if w.whole.len() >= IDENTIFIER_DIGITS => Value::Text,
            true => Value::Usual,
            false => w.value(),
        };
    }
    // "1.500" where points may be decimal, and "1,500" where nothing shows that commas are.
    if points || !(w.groups > 0 || w.decimal_for_sure() || decimals) { Value::Usual } else { w.value() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Block, Cell};

    fn table(rows: &[&[&str]]) -> Table {
        let cell = |t: &&str| Cell { text: (*t).into(), size: 11.0, bold: false, italic: false, color: [0.0; 3], span: 1 };
        Table {
            rect: [0.0, 0.0, 100.0, 100.0],
            cols: (0..rows[0].len()).map(|i| i as f64 * 20.0).collect(),
            rows: rows.iter().map(|r| r.iter().map(cell).collect()).collect(),
            ruled: None,
            centred: false,
        }
    }

    fn number(value: &str, format: &str) -> Value {
        Value::Number(value.into(), format.into())
    }

    /// The values of the one column of a table with the header `name`.
    fn column(name: &str, cells: &[&str]) -> Vec<Value> {
        let rows: Vec<[&str; 1]> = std::iter::once([name]).chain(cells.iter().map(|c| [*c])).collect();
        let rows: Vec<&[&str]> = rows.iter().map(|r| &r[..]).collect();
        table_values(&table(&rows)).into_iter().skip(1).flatten().collect()
    }

    #[test]
    fn points_group_and_a_comma_starts_the_decimals() {
        let got = column("Thành tiền", &["68.500", "1.234.567", "12,5", "-1.234,50", "(2.500.000)", "0,125", "350"]);
        let want = [
            number("68500", "#,##0"),
            number("1234567", "#,##0"),
            number("12.5", "0.0"),
            number("-1234.5", "#,##0.00"),
            number("-2500000", "#,##0;(#,##0)"),
            number("0.125", "0.000"),
            Value::Usual,
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn currency_and_percent_stay_in_the_format() {
        let got = column(
            "Giá",
            &["68.500 đ", "1.500.000₫", "VND 2.000", "500 đồng", "12,5%", "8 %", "0,05%", "120%", "3 triệu đồng", "5.000 đ/kg", "2.500 d", "25 d"],
        );
        let want = [
            number("68500", "#,##0\" đ\""),
            number("1500000", "#,##0\"₫\""),
            number("2000", "\"VND \"#,##0"),
            number("500", "0\" đồng\""),
            number("0.125", "0.0%"),
            number("0.08", "0 %"),
            number("0.0005", "0.00%"),
            number("1.2", "0%"),
            Value::Usual,
            Value::Usual,
            number("2500", "#,##0\" d\""),
            Value::Usual,
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn what_the_column_shows_comes_before_the_language() {
        // Points start decimals: what could be either stays text, what can't be is a number.
        assert_eq!(column("Khối lượng", &["12.5", "1.500"]), [Value::Usual, Value::Usual]);
        assert_eq!(column("Khối lượng", &["12.5", "1.500.000", "1.500 đ"])[1..], [number("1500000", "#,##0"), number("1500", "#,##0\" đ\"")]);
        // "1,500" is fifteen hundred to some: a number only beside decimals.
        assert_eq!(column("Khối lượng", &["1,500"]), [Value::Usual]);
        assert_eq!(column("Khối lượng", &["1,500", "2,75"]), [number("1.5", "0.000"), number("2.75", "0.00")]);
        // Another column's points count when a column shows nothing itself; the list's own don't.
        let two = |rows: &[&[&str]]| table_values(&table(rows)).pop().unwrap().pop().unwrap();
        assert_eq!(two(&[&["Dài", "Nặng"], &["12.5", "1.500"]]), Value::Usual);
        assert_eq!(two(&[&["Dài", "Nặng"], &["12.5", "2,5"]]), number("2.5", "0.0"));
        assert_eq!(two(&[&["TT", "Tiền"], &["1.1", "1.500"]]), number("1500", "#,##0"));
    }

    #[test]
    fn codes_phones_accounts_and_dates_stay_text() {
        for (name, code) in [
            ("Mã hàng", "1234"),
            ("Điện thoại", "84.912.345.678"),
            ("SĐT", "912345678"),
            ("Mã số thuế", "3600123456"),
            ("Số tài khoản", "19.001.234.567"),
            ("Số hóa đơn", "1.234"),
            ("Ghi chú", "3600123456"),
            ("STT", "1.10"),
            ("Ngày giao", "25.12"),
            ("Kỳ", "12.2026"),
        ] {
            assert_eq!(column(name, &[code]), [Value::Text], "{name}: {code}");
        }
        for text in ["0912.345.678", "0912345678", "007", "25/CV-KT", "26/12/2026", "26.12.2026", "1.234.567.890.123.456", "(1)", "1.23.456"] {
            let got = column("Ghi chú", &[text]);
            assert!(got == [Value::Usual] && crate::as_xlsx::plain_number(text).is_none(), "{text}: {got:?}");
        }
        // A mobile number from the country code, where no header says what it is.
        assert_eq!(column("Ghi chú", &["84.912.345.678"]), [Value::Text]);
        assert_eq!(column("", &["84.912.345.678"]), [Value::Text]);
        assert_eq!(paragraph_value("84.912.345.678"), Value::Text);
        assert_eq!(column("Số tiền", &["84.912.345.678"]), [number("84912345678", "#,##0")]);
        assert_eq!(column("Ghi chú", &["84.112.345.678"]), [number("84112345678", "#,##0")]);
        assert_eq!(column("Số ngày", &["1.250"]), [number("1250", "#,##0")]);
        assert_eq!(column("Tiền hóa đơn", &["1.234"]), [number("1234", "#,##0")]);
        // A form: the name is to the left. A list of costs has a header.
        let last = |rows: &[&[&str]]| table_values(&table(rows)).pop().unwrap().pop().unwrap();
        assert_eq!(last(&[&["Số tài khoản", "1.234.567"]]), Value::Text);
        assert_eq!(last(&[&["Khoản", "Số tiền"], &["Điện thoại", "1.234.567"]]), number("1234567", "#,##0"));
    }

    #[test]
    fn the_words_of_a_page_say_whether_it_is_vietnamese() {
        let page = |text: &str| Page {
            blocks: vec![Block {
                text: text.into(),
                rect: [0.0; 4],
                size: 11.0,
                bold: false,
                italic: false,
                color: [0.0; 3],
                rotation: 0.0,
                space_around: [false; 2],
                font: String::new(),
            }],
            ..Page::default()
        };
        let vi = page("Đơn hàng được giao trong vòng ba ngày làm việc kể từ khi nhận được xác nhận.");
        let en = page(&"The goods are delivered within three working days of the order. ".repeat(3));
        let bare = page("Total 1.500");
        assert_eq!(vietnamese(&[vi.clone(), en.clone(), bare.clone()], Some("en-US")), [true, false, true], "a page of few words goes by the rest");
        assert_eq!(vietnamese(&[en], Some("vi+en")), [false], "read with both, written in one");
        assert_eq!((vietnamese(std::slice::from_ref(&bare), Some("vi-VN")), vietnamese(&[bare], None)), (vec![true], vec![false]));
    }
}
