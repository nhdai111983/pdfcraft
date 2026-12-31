//! NexusOffice: error text in the interface language.
//!
//! The engine, the operating system and the libraries below the interface report problems in
//! English (`EditError`, `OpenError`, `std::io::Error` and the like), and upstream shows that
//! text as it is (`PdfCraftApp::notify_error`), so a Vietnamese interface showed "Điền Số tiền
//! thất bại: The value entered does not match the format of the field [ Số tiền ]". [`say_error`]
//! says such a reason in Vietnamese while the interface is in Vietnamese:
//!
//! 1. a whole sentence the catalogs or [`EXACT`] know;
//! 2. a sentence built around values ([`PATTERNS`]): the engine's wording with holes, where a
//!    reason inside it (`{e}`, `{why}`, `{reason}`) is said again the same way, a `{what}` is one
//!    of [`NOUNS`], a `{label}` is an interface label, a `{detail}` stays as written behind
//!    "chi tiết" and anything else (a file or field name, a number) is kept;
//! 3. an operating-system error by its code (`… (os error 32)`);
//! 4. text already in Vietnamese is kept;
//! 5. anything else: a Vietnamese sentence, with the English kept as a trailing detail for
//!    support, and logged so the table can grow.
//!
//! In any other interface language the text comes back as it is: the command line, scripts and
//! MCP never see this (they don't go through the interface's notices). The tests check every
//! pattern against the engine source it was written from, so a reworded engine message fails a
//! test instead of going back to English silently.

/// The interface language this module translates into.
const VI: &str = "vi";

/// How deep a reason inside a reason is said again (each level is a hole of a pattern).
const MAX_DEPTH: usize = 6;

/// Longer text is not matched against the patterns (it is said as an unknown error).
const MAX_LEN: usize = 4096;

/// A reason in the interface language, to go inside a sentence ("Không thể lưu {name}: {e}").
/// Starts as the engine's does (lower case); see [`say_error_sentence`] for one shown on its own.
pub fn say_error(raw: &str) -> String {
    if crate::i18n::current().code() != VI {
        return raw.to_owned();
    }
    say(raw.trim(), 0)
}

/// [`say_error`] for a reason that may have been said already: that one stays as it is.
pub(crate) fn say_once(raw: &str) -> String {
    if raw.starts_with(UNKNOWN) { raw.to_owned() } else { say_error(raw) }
}

/// How an error nothing matches begins.
const UNKNOWN: &str = "đã xảy ra lỗi";

/// [`say_error`] for a reason shown on its own (a notice): in Vietnamese its first letter
/// capitalised; in any other language the text as it is.
pub fn say_error_sentence(raw: &str) -> String {
    if crate::i18n::current().code() != VI {
        return raw.to_owned();
    }
    let said = say_error(raw);
    let mut chars = said.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => first.to_uppercase().chain(chars).collect(),
        _ => said,
    }
}

/// A reason shown on its own in a dialog or bar, where upstream looked the text up as an
/// interface string (`tl!(e)`): [`say_error_sentence`] in Vietnamese, that lookup otherwise.
pub fn say_shown(raw: &str) -> String {
    if crate::i18n::current().code() == VI { say_error_sentence(raw) } else { crate::i18n::t(raw).to_owned() }
}

fn say(raw: &str, depth: usize) -> String {
    // What is said of a refusal has the folder in it already.
    let raw = raw.strip_suffix(FOLDER_REFUSES).unwrap_or(raw);
    if raw.is_empty() {
        return String::new();
    }
    if let Some(vi) = exact(raw) {
        return vi;
    }
    if depth < MAX_DEPTH
        && raw.len() <= MAX_LEN
        && let Some(vi) = PATTERNS.iter().find_map(|p| p.say(raw, depth))
    {
        return vi;
    }
    if let Some(vi) = os_error(raw, depth) {
        return vi;
    }
    if looks_vietnamese(raw) {
        return raw.to_owned();
    }
    log_miss(raw);
    format!("{UNKNOWN} (chi tiết: {raw})")
}

/// Log an error text without Vietnamese once (labels say it again every frame), for the first
/// few distinct ones.
fn log_miss(raw: &str) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else { return };
    if seen.len() >= 64 || seen.iter().any(|s| s == raw) {
        return;
    }
    seen.push(raw.to_owned());
    log::info!("NexusOffice: no Vietnamese for the error {raw:?}");
}

/// A whole sentence: [`EXACT`], then the interface catalogs (the Nexus rows and craft-i18n's,
/// which already hold some engine sentences such as "the password is incorrect").
fn exact(raw: &str) -> Option<String> {
    if let Some((_, vi)) = EXACT.iter().find(|(en, _)| *en == raw) {
        return Some((*vi).to_owned());
    }
    let lang = crate::i18n::current();
    crate::i18n::has(lang, raw).then(|| crate::i18n::tr(lang, raw).to_owned())
}

/// A text in Vietnamese already (a translated notice passed on as an error): at least two words
/// in five carry a Vietnamese letter. An English sentence that only quotes a Vietnamese file name
/// stays below that.
fn looks_vietnamese(s: &str) -> bool {
    const LETTERS: &str = "àáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ";
    let words: Vec<&str> = s.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).collect();
    let marked = words.iter().filter(|w| w.chars().flat_map(char::to_lowercase).any(|c| LETTERS.contains(c))).count();
    !words.is_empty() && marked * 5 >= words.len() * 2
}

/// One sentence of the engine with holes, and how Vietnamese says it.
pub struct Pattern {
    /// The English as the engine writes it, `{name}` where a value goes.
    pub en: &'static str,
    /// The Vietnamese, with the same holes.
    pub vi: &'static str,
    /// The engine source the wording comes from (`SOURCES` in the tests), when it is in this
    /// repository.
    pub src: Option<&'static str>,
    /// The part of the wording that is one literal in that source, when the engine builds the
    /// sentence from pieces; `None`: the whole wording.
    pub anchor: Option<&'static str>,
}

const fn p(en: &'static str, vi: &'static str, src: &'static str) -> Pattern {
    Pattern { en, vi, src: Some(src), anchor: None }
}

const fn pa(en: &'static str, vi: &'static str, src: &'static str, anchor: &'static str) -> Pattern {
    Pattern { en, vi, src: Some(src), anchor: Some(anchor) }
}

/// A pattern whose wording comes from outside this repository (craft-libs).
const fn px(en: &'static str, vi: &'static str) -> Pattern {
    Pattern { en, vi, src: None, anchor: None }
}

/// One piece of a pattern's wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece<'a> {
    Text(&'a str),
    Hole(&'a str),
}

fn pieces(template: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else { break };
        if !before.is_empty() {
            out.push(Piece::Text(before));
        }
        out.push(Piece::Hole(name));
        rest = tail;
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest));
    }
    out
}

/// The values of `pattern`'s holes in `text`, if the text has that wording. A hole takes at least
/// one character; where a hole's end is ambiguous every place is tried, the first that lets the
/// rest match wins.
fn holes<'t>(pattern: &[Piece<'_>], text: &'t str) -> Option<Vec<(String, &'t str)>> {
    match pattern.split_first() {
        None => text.is_empty().then(Vec::new),
        Some((Piece::Text(t), rest)) => holes(rest, text.strip_prefix(t)?),
        Some((Piece::Hole(name), rest)) => match rest.first() {
            None => (!text.is_empty()).then(|| vec![((*name).to_owned(), text)]),
            Some(Piece::Text(next)) => {
                let mut from = text.chars().next().map_or(1, char::len_utf8);
                while let Some(at) = text.get(from..).and_then(|t| t.find(next)).map(|i| i + from) {
                    if let (Some(value), Some(tail)) = (text.get(..at), text.get(at..))
                        && let Some(mut found) = holes(rest, tail)
                    {
                        found.insert(0, ((*name).to_owned(), value));
                        return Some(found);
                    }
                    from = at + next.len().max(1);
                }
                None
            }
            // Two holes side by side can't be told apart: no pattern has them.
            Some(Piece::Hole(_)) => None,
        },
    }
}

impl Pattern {
    fn say(&self, text: &str, depth: usize) -> Option<String> {
        let found = holes(&pieces(self.en), text)?;
        let values: Vec<(String, String)> = found.into_iter().map(|(name, value)| (name.clone(), hole_value(&name, value, depth))).collect();
        let args: Vec<(&str, &str)> = values.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        Some(crate::i18n::fmt(self.vi, &args))
    }
}

/// What goes into a hole: a reason said again, a noun of [`NOUNS`], an interface label, or the
/// value as it is (names, numbers, and `{detail}`, which the Vietnamese shows as a detail).
fn hole_value(name: &str, value: &str, depth: usize) -> String {
    match name {
        "e" | "why" | "reason" => say(value.trim(), depth + 1),
        // A noun the table doesn't have yet: the refusal still reads, the noun as a detail.
        "what" => NOUNS.iter().find(|(en, _)| *en == value).map_or_else(|| format!("thao tác này (chi tiết: {value})"), |(_, vi)| (*vi).to_owned()),
        "label" => {
            let lang = crate::i18n::current();
            if crate::i18n::has(lang, value) { crate::i18n::tr(lang, value).to_owned() } else { value.to_owned() }
        }
        _ => value.to_owned(),
    }
}

/// An operating-system error (`std::io::Error` prints "… (os error N)"): what it means, by its
/// code, with any file name in front of it kept. The text of the system message is the system's
/// own (on Windows in its display language), so only the code is read.
fn os_error(raw: &str, depth: usize) -> Option<String> {
    let start = raw.rfind("(os error ")?;
    let code: i32 = raw.get(start + "(os error ".len()..)?.strip_suffix(')')?.trim().parse().ok()?;
    // "C:\a.pfx: Access is denied. (os error 5)", "couldn't start the worker: … (os error 11)".
    let before = raw.get(..start).unwrap_or_default();
    let cut = before.rfind(": ");
    let system = cut.and_then(|c| before.get(c + 2..)).unwrap_or(before).trim();
    let meaning = match os_meaning(code, cfg!(windows)) {
        Some(m) => format!("{m} (mã lỗi {code})"),
        // A code without a meaning here: the system's own words, as a detail.
        None if system.is_empty() => format!("lỗi hệ thống mã {code}"),
        None => format!("lỗi hệ thống mã {code} (chi tiết: {system})"),
    };
    let head = cut.and_then(|c| before.get(..c)).unwrap_or_default().trim();
    if head.is_empty() {
        return Some(meaning);
    }
    let path_like = head.contains(['/', '\\']) || std::path::Path::new(head).extension().is_some();
    let head = if path_like { head.to_owned() } else { say(head, depth + 1) };
    Some(format!("{head}: {meaning}"))
}

/// What an operating-system error code means, for the codes a person can do something about.
fn os_meaning(code: i32, windows: bool) -> Option<&'static str> {
    let not_found = "không tìm thấy tệp hoặc thư mục";
    let denied = "không có quyền truy cập tệp hoặc thư mục này";
    let full = "ổ đĩa đã đầy";
    let exists = "tệp đã tồn tại";
    let too_long = "tên hoặc đường dẫn tệp quá dài";
    if windows {
        Some(match code {
            2 | 3 => not_found,
            5 => denied,
            32 => "tệp đang được một chương trình khác mở; hãy đóng chương trình đó rồi thử lại",
            33 => "một phần tệp đang bị chương trình khác khóa; hãy đóng chương trình đó rồi thử lại",
            19 => "ổ đĩa đang chống ghi",
            39 | 112 => full,
            80 | 183 => exists,
            206 => too_long,
            1224 => "tệp đang được mở ở nơi khác nên không ghi đè được",
            _ => return None,
        })
    } else {
        Some(match code {
            2 => not_found,
            1 | 13 => denied,
            5 => "lỗi đọc ghi ổ đĩa",
            16 => "tệp hoặc thiết bị đang bận",
            17 => exists,
            20 => "một phần của đường dẫn không phải thư mục",
            21 => "đây là thư mục, không phải tệp",
            28 => full,
            30 => "ổ đĩa chỉ đọc",
            36 => too_long,
            _ => return None,
        })
    }
}

/// What the security settings refuse (`EditError::NotPermitted`), as said after "không cho phép".
const NOUNS: &[(&str, &str)] = &[
    ("page changes", "thay đổi trang"),
    ("copying text and images", "sao chép chữ và hình ảnh"),
    ("comments", "thêm hoặc sửa nhận xét"),
    ("filling in form fields", "điền biểu mẫu"),
    ("changing security", "thay đổi thiết lập bảo mật"),
    ("removing the encryption, which PDF/A forbids", "gỡ mã hóa (PDF/A không cho phép)"),
    ("changes to the document", "thay đổi tài liệu"),
    ("printing", "in"),
    ("extracting pages", "trích xuất trang"),
    ("splitting the document", "tách tài liệu"),
];

/// Whole engine sentences without values. Interface text lives in the catalogs instead
/// (`nexus_catalog.rs`, craft-i18n); these are the layers' own words.
pub const EXACT: &[(&str, &str)] = &[
    // pages, forms, comments and links (organize, engine, forms, annot): QC từng tính năng 23/12
    ("reversing needs at least two pages", "cần ít nhất hai trang để đảo thứ tự"),
    ("rotation must be a multiple of 90 degrees", "góc xoay phải là bội số của 90 độ"),
    ("the attachment needs a file name", "tệp đính kèm cần có tên"),
    ("a custom property needs a name", "thuộc tính tùy chỉnh cần có tên"),
    ("the document's page tree lists no pages: the file is damaged", "tài liệu không có trang nào: tệp bị hỏng"),
    (
        "an attached file is encrypted and the document was opened without its password: open it with the password to copy it",
        "một tệp đính kèm bị khóa bằng mật khẩu: hãy mở tài liệu bằng mật khẩu để sao chép",
    ),
    ("there is nothing to find", "chưa nhập nội dung cần tìm"),
    ("the straightened page could not be cleaned up", "không làm sạch được trang đã nắn thẳng"),
    (
        "the document changed while its scans were being cleaned up; nothing was changed, try again",
        "tài liệu đã thay đổi trong lúc làm sạch ảnh quét; chưa sửa gì, hãy thử lại",
    ),
    ("a selected paragraph no longer exists; select the objects again", "đoạn đã chọn không còn nữa; hãy chọn lại"),
    ("the copied objects' resources could not be copied", "không sao chép được dữ liệu của đối tượng đã chép"),
    ("invalid crop", "vùng cắt không hợp lệ"),
    ("invalid position", "vị trí không hợp lệ"),
    ("choose a text style for at least one bookmark level", "hãy chọn kiểu chữ cho ít nhất một cấp dấu trang"),
    ("no text is set in the chosen styles", "không có chữ nào dùng các kiểu đã chọn"),
    ("the clipboard holds no comments", "bảng tạm không có nhận xét nào"),
    ("no hairlines found on those pages", "không tìm thấy nét mảnh nào trên các trang đó"),
    ("nothing on those pages needed converting", "không có gì trên các trang đó cần chuyển đổi"),
    ("the selected image field is no longer available", "trường ảnh đã chọn không còn nữa"),
    ("there is nothing to remove", "không có gì để gỡ bỏ"),
    ("that item is not an image", "mục đó không phải là ảnh"),
    ("this document has no tagged headings to make bookmarks from", "tài liệu này không có tiêu đề nào được gắn thẻ để tạo dấu trang"),
    ("the document has no text objects to tag", "tài liệu không có chữ nào để gắn thẻ"),
    ("the document already has a structure tree; review its existing tags instead", "tài liệu đã có cây cấu trúc; hãy xem lại các thẻ hiện có"),
    ("there are no links to remove", "không có liên kết nào để gỡ bỏ"),
    ("no web addresses were found", "không tìm thấy địa chỉ web nào"),
    ("this document is not an XFA form", "tài liệu này không phải biểu mẫu XFA"),
    (
        "XDP holds XFA form data; this document is not an XFA form (use .xml, .csv or .txt)",
        "tệp XDP chỉ dùng cho biểu mẫu XFA; tài liệu này không phải loại đó (hãy dùng .xml, .csv hoặc .txt)",
    ),
    ("the document is not open", "tài liệu chưa được mở"),
    ("icons require a push button", "chỉ nút bấm mới có biểu tượng"),
    ("a reply to it is locked", "một trả lời của nhận xét này đang bị khóa"),
    ("the comment is locked", "nhận xét đang bị khóa"),
    ("invalid rectangle (too small)", "khung quá nhỏ"),
    ("the text box can't be read", "không đọc được hộp văn bản"),
    ("this comment has no line endings to change", "nhận xét này không có đầu mũi tên để đổi"),
    ("only text boxes, typewriter text and callouts have a border colour", "chỉ hộp văn bản, chữ gõ và chú thích có đường dẫn mới có màu viền"),
    ("only text boxes, typewriter text and callouts have a font size", "chỉ hộp văn bản, chữ gõ và chú thích có đường dẫn mới có cỡ chữ"),
    ("only rectangles, ovals, polygons and text boxes can be filled", "chỉ tô màu được hình chữ nhật, hình bầu dục, đa giác và hộp văn bản"),
    ("only text boxes, typewriter text and callouts have text of their own", "chỉ hộp văn bản, chữ gõ và chú thích có đường dẫn mới có chữ riêng"),
    ("select the text to replace first", "hãy chọn phần chữ cần thay trước"),
    ("only drawings can be erased", "chỉ tẩy được nét vẽ"),
    ("the drawing is too large to erase at this eraser size", "nét vẽ quá lớn so với cỡ tẩy này"),
    ("invalid polygon (it needs three points)", "đa giác cần ít nhất ba điểm"),
    ("the attached file needs a name", "tệp đính kèm cần có tên"),
    ("only a picture stamp can be oriented", "chỉ xoay được con dấu bằng ảnh"),
    ("only sticky notes have an icon", "chỉ ghi chú dán mới có biểu tượng"),
    ("web address too long", "địa chỉ web quá dài"),
    ("type the web address first", "hãy nhập địa chỉ web trước"),
    ("the link area is too small or too large", "vùng liên kết quá nhỏ hoặc quá lớn"),
    ("choose a page or a web address", "hãy chọn một trang hoặc một địa chỉ web"),
    ("that annotation isn't a link", "mục đó không phải là liên kết"),
    // engine (`EditError`, `SourceProblem`)
    ("cancelled", "đã hủy"),
    ("it is password-protected", "tệp có mật khẩu"),
    ("the password is wrong", "mật khẩu không đúng"),
    ("its security settings don't allow copying pages", "thiết lập bảo mật của tệp không cho phép chép trang"),
    // opening (`OpenError`, the engine's open)
    ("the document has no pages", "tài liệu không có trang nào"),
    ("no readable page tree or cross-reference data was found", "không tìm thấy cây trang hoặc bảng tham chiếu chéo đọc được"),
    ("the document structure could not be read for editing", "không đọc được cấu trúc tài liệu để chỉnh sửa"),
    // the PDF object layer (craft-pdf `CosError`)
    ("not a PDF file (no %PDF- header)", "không phải tệp PDF (thiếu phần đầu %PDF-)"),
    (
        "this document was opened read-only with a decode limit and cannot be saved",
        "tài liệu được mở chỉ đọc vì vượt giới hạn giải mã nên không lưu được",
    ),
    // the renderer's notices about a repaired file
    (
        "This file's last update has no link (/Prev) to its earlier revisions; its pages were found by rebuilding the cross-reference data.",
        "Lần cập nhật cuối của tệp không nối (/Prev) với các bản trước; các trang được tìm lại bằng cách dựng lại bảng tham chiếu chéo.",
    ),
    // saving (`pdfcraft_platform::staging`)
    ("the file is read-only; save a copy with Save As", "tệp chỉ đọc; hãy lưu bản sao bằng Lưu thành…"),
    ("every temporary file name tried is taken", "không tạo được tệp tạm để lưu"),
    ("the file name is not a single name", "tên tệp không hợp lệ"),
    // Edit text (`pdfcraft_edit`)
    (
        "text used as a clipping path cannot be edited: its glyphs mask the artwork behind them",
        "không sửa được chữ dùng làm đường cắt: nét chữ đang che phần hình phía sau",
    ),
    (
        "formatting part of turned text, or choosing a document font for it, isn't supported yet",
        "chưa hỗ trợ định dạng một phần chữ xoay, hay chọn phông của tài liệu cho phần đó",
    ),
    ("the space around turned or moved text can't be set", "không đặt được khoảng cách quanh chữ xoay hoặc vừa di chuyển"),
    (
        "there is no room for it: it would cover what stands below, or run off the page",
        "không đủ chỗ: chữ sẽ đè lên nội dung bên dưới hoặc chạy ra ngoài trang",
    ),
    ("the text below the paragraph can't be moved", "không di chuyển được chữ bên dưới đoạn văn"),
    ("the paragraph can't be told from the text around it", "không tách được đoạn văn khỏi chữ xung quanh"),
    ("the page's content changed", "nội dung trang đã thay đổi"),
    ("the paragraph is drawn in a space it cannot be edited in", "đoạn văn được vẽ trong hệ tọa độ không cho phép sửa"),
    ("the paragraph is drawn in a space it can't be moved in", "đoạn văn được vẽ trong hệ tọa độ không cho phép di chuyển"),
    ("the paragraph can't be moved that far", "không di chuyển đoạn văn xa đến vậy được"),
    ("replacement text is empty", "văn bản thay thế đang trống"),
    ("too many unique characters for one font", "quá nhiều ký tự khác nhau cho một phông chữ"),
    ("replacement text has too many unique characters", "văn bản thay thế có quá nhiều ký tự khác nhau"),
    ("vertical text cannot be moved in a group", "không di chuyển được chữ dọc cùng nhóm"),
    ("text used as a clipping path cannot be moved in a group", "không di chuyển được chữ dùng làm đường cắt cùng nhóm"),
    // printing (`pdfcraft_print`)
    ("the selected area is empty or not on one page", "vùng đã chọn trống hoặc không nằm trọn trên một trang"),
    ("the scale must be more than 0%", "tỷ lệ phải lớn hơn 0%"),
    ("invalid paper size", "khổ giấy không hợp lệ"),
    ("invalid number of pages per sheet", "số trang trên mỗi tờ không hợp lệ"),
    ("the page grid does not fit on the paper", "lưới trang không vừa khổ giấy"),
    ("the overlap is larger than the tile", "phần chồng mép lớn hơn mảnh in"),
    ("the poster would need more than 1024 sheets", "áp phích sẽ cần hơn 1024 tờ"),
    // signing with a USB token (`pdfcraft_nexus_token`)
    (
        "the token's driver couldn't be loaded: it isn't a PKCS #11 driver, or it is a 32-bit one (the 64-bit one is needed)",
        "không nạp được trình điều khiển của token: tệp không phải trình điều khiển PKCS #11, hoặc là bản 32-bit (cần bản 64-bit)",
    ),
    ("no token is connected. Plug it in and try again", "chưa cắm token nào. Cắm token rồi thử lại"),
    ("the token with this digital ID isn't connected", "chưa cắm token chứa chứng thư số này"),
    ("type the token's PIN", "nhập mã PIN của token"),
    ("the PIN is wrong. A few wrong PINs lock the token", "sai mã PIN. Nhập sai vài lần thì token bị khóa"),
    (
        "the token is locked after too many wrong PINs; its issuer can unlock it",
        "token đã bị khóa vì nhập sai mã PIN quá nhiều lần; nhà cung cấp token mở khóa được",
    ),
    ("the PIN has expired: change it with the token's own program", "mã PIN đã hết hạn: đổi mã PIN bằng phần mềm của token"),
    ("the PIN has the wrong length or characters", "mã PIN sai độ dài hoặc có ký tự không hợp lệ"),
    ("the token isn't connected", "chưa cắm token"),
    ("it was cancelled on the token", "đã hủy trên token"),
    ("the token doesn't hold the private key of this certificate", "token không có khóa riêng của chứng thư này"),
    ("the token doesn't say which of its keys belongs to this certificate", "token không cho biết khóa nào thuộc về chứng thư này"),
    ("the token can't sign with this hash", "token không ký được với kiểu băm này"),
    // timestamp servers (`pdfcraft_nexus_token`)
    ("the timestamp server's address must start with http:// or https://", "địa chỉ máy chủ dấu thời gian phải bắt đầu bằng http:// hoặc https://"),
    ("this address isn't a timestamp server", "địa chỉ này không phải máy chủ dấu thời gian"),
    // signing with the Windows certificate store (`pdfcraft_sign::windows`)
    ("it has no private key in the store", "chứng thư không có khóa riêng trong kho"),
    (
        "the key is missing from its key store (deleted, or imported under another Windows account)",
        "khóa không còn trong kho khóa (đã bị xóa, hoặc được nhập dưới tài khoản Windows khác)",
    ),
    ("access to the key was denied", "bị từ chối truy cập khóa"),
    (
        "its key provider isn't available to CNG (a legacy CryptoAPI-only provider, or its driver isn't installed)",
        "trình cung cấp khóa không dùng được với CNG (trình cung cấp kiểu CryptoAPI cũ, hoặc chưa cài trình điều khiển)",
    ),
    (
        "its key provider's software failed to load (a smart card or token driver that is missing or broken, or a 32-bit-only provider)",
        "không tải được phần mềm của trình cung cấp khóa (trình điều khiển USB token hoặc thẻ thông minh bị thiếu hay hỏng, hoặc trình cung cấp chỉ có bản 32-bit)",
    ),
    (
        "its key provider can't find the key (the smart card or token holding it isn't connected, or its driver doesn't see the key)",
        "trình cung cấp khóa không tìm thấy khóa (USB token hoặc thẻ chứa khóa chưa được cắm, hoặc trình điều khiển không thấy khóa)",
    ),
    ("its key provider doesn't support the operation", "trình cung cấp khóa không hỗ trợ thao tác này"),
    ("the smart card or token isn't available", "không thấy USB token hoặc thẻ thông minh"),
    ("the request was cancelled", "yêu cầu đã bị hủy"),
    ("the key needs a prompt to open", "khóa cần hỏi mã PIN hoặc xác nhận để mở"),
    ("the certificate has no private key", "chứng thư không có khóa riêng"),
    ("the smart card isn't available", "không thấy thẻ thông minh"),
];

/// Engine sentences built around values. Order matters where one wording starts another's:
/// the longer comes first.
pub const PATTERNS: &[Pattern] = &[
    // Form fields: Keystroke and Validate refusals, AFNumber/AFDate/AFRange (`pdfcraft_forms`).
    pa(
        "The value entered does not match the format of the field [ {field} ]",
        "Giá trị vừa nhập không đúng định dạng của trường [ {field} ]",
        "forms/src/af/format.rs",
        "The value entered does not match the format of the field",
    ),
    pa(
        "The value entered is not valid for the field [ {field} ]",
        "Giá trị vừa nhập không hợp lệ cho trường [ {field} ]",
        "forms/src/scripting.rs",
        "The value entered is not valid for the field",
    ),
    p(
        "Invalid date/time: please ensure that the date/time exists. Field [ {field} ] should match format {format}",
        "Ngày/giờ không hợp lệ: hãy kiểm tra ngày/giờ có thật. Trường [ {field} ] cần theo định dạng {format}",
        "forms/src/af/format.rs",
    ),
    p(
        "Invalid value: must be greater than or equal to {min} and less than or equal to {max}.",
        "Giá trị không hợp lệ: phải lớn hơn hoặc bằng {min} và nhỏ hơn hoặc bằng {max}.",
        "forms/src/af/format.rs",
    ),
    p("Invalid value: must be greater than or equal to {min}.", "Giá trị không hợp lệ: phải lớn hơn hoặc bằng {min}.", "forms/src/af/format.rs"),
    p("Invalid value: must be less than or equal to {max}.", "Giá trị không hợp lệ: phải nhỏ hơn hoặc bằng {max}.", "forms/src/af/format.rs"),
    p("there is no field named \"{field}\"", "không có trường nào tên \"{field}\"", "forms/src/lib.rs"),
    p("\"{field}\" is read-only", "trường \"{field}\" chỉ đọc", "forms/src/lib.rs"),
    // Editing (`pdfcraft_engine::EditError`).
    p("this document can't be edited: {e}", "tài liệu này không sửa được: {e}", "engine/src/error.rs"),
    p(
        "the document's security settings don't allow {what}; open it with the owner password to make this change",
        "thiết lập bảo mật của tài liệu không cho phép {what}; hãy mở tài liệu bằng mật khẩu chủ sở hữu để thực hiện thay đổi này",
        "engine/src/error.rs",
    ),
    p("the edited document could not be written: {e}", "không ghi được tài liệu đã sửa: {e}", "engine/src/error.rs"),
    p("the edited document could not be reopened: {e}", "không mở lại được tài liệu đã sửa: {e}", "engine/src/error.rs"),
    pa("couldn't use {name}: {e}", "không dùng được {name}: {e}", "engine/src/error.rs", "couldn't use {0}"),
    p("couldn't use {name}", "không dùng được {name}", "engine/src/error.rs"),
    p(
        "{label} isn't possible in a signed document: it would rewrite the file and invalidate the signatures",
        "{label}: không thực hiện được trong tài liệu đã ký vì thao tác này ghi lại tệp và làm mất hiệu lực các chữ ký",
        "engine/src/error.rs",
    ),
    p("page {page} does not exist", "không có trang {page}", "organize/src/lib.rs"),
    // Opening (`pdfcraft_render::OpenError` and how it is built).
    p("the file is not a readable PDF: {e}", "tệp không phải PDF đọc được: {e}", "render/src/lib.rs"),
    p("the parser crashed: {detail}", "trình đọc PDF gặp lỗi bất ngờ (chi tiết: {detail})", "render/src/inspect/core.rs"),
    p("the page tree could not be read: {detail}", "không đọc được cây trang (chi tiết: {detail})", "render/src/inspect/core.rs"),
    p("encryption not supported: {detail}", "tệp dùng kiểu mã hóa mà Nexus PDF chưa hỗ trợ (chi tiết: {detail})", "render/src/inspect/core.rs"),
    p("reading it failed unexpectedly ({detail})", "việc đọc tệp gặp lỗi bất ngờ (chi tiết: {detail})", "engine/src/open.rs"),
    p(
        "Some document structure (bookmarks, comments, fields) could not be read: {e}",
        "Không đọc được một phần cấu trúc tài liệu (dấu trang, nhận xét, trường biểu mẫu): {e}",
        "render/src/inspect/core.rs",
    ),
    p(
        "Document structure inspection crashed and was skipped: {detail}",
        "Việc đọc cấu trúc tài liệu gặp lỗi nên đã được bỏ qua (chi tiết: {detail})",
        "render/src/inspect/core.rs",
    ),
    p(
        "Page labels were skipped: {reason}; using physical page numbers.",
        "Đã bỏ qua nhãn trang: {reason}; dùng số trang thực.",
        "render/src/inspect/core.rs",
    ),
    p("couldn't start the document-open worker: {e}", "không khởi động được tiến trình mở tài liệu: {e}", "ui-egui/src/app/files.rs"),
    // The PDF object layer (craft-pdf `CosError`, outside this repository).
    px("syntax error at byte {offset}: {detail}", "lỗi cú pháp ở byte {offset} (chi tiết: {detail})"),
    px("object {object} is missing", "thiếu đối tượng {object}"),
    px("object {object} is not a dictionary", "đối tượng {object} không phải từ điển"),
    px("stream data could not be decoded: {detail}", "không giải mã được dữ liệu luồng (chi tiết: {detail})"),
    px("unsupported security: {detail}", "kiểu bảo mật chưa được hỗ trợ (chi tiết: {detail})"),
    // Saving (`pdfcraft_platform::staging`).
    p(
        "could not preserve the file's extended attributes; save a copy with Save As: {e}",
        "không giữ được thuộc tính mở rộng của tệp; hãy lưu bản sao bằng Lưu thành…: {e}",
        "platform/src/staging.rs",
    ),
    // Signing with a USB token (`pdfcraft_nexus_token`).
    p("the token's driver isn't there: {path}", "không thấy trình điều khiển của token: {path}", "nexus-token/src/pkcs11.rs"),
    p("the token's driver doesn't work: {e}", "trình điều khiển của token không chạy được: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token's driver couldn't be started: {e}", "không khởi động được trình điều khiển của token: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token couldn't be read: {e}", "không đọc được token: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token couldn't be looked for: {e}", "không dò tìm được token: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token couldn't be opened: {e}", "không mở được token: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token didn't open: {e}", "chưa mở được token: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token's key couldn't be found: {e}", "không tìm được khóa trên token: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token didn't sign: {e}", "token không ký: {e}", "nexus-token/src/pkcs11.rs"),
    p("the token answered {detail}", "token báo lỗi (chi tiết: {detail})", "nexus-token/src/pkcs11.rs"),
    // Timestamp servers.
    p(
        "the timestamp server didn't answer: {e}",
        "máy chủ dấu thời gian không trả lời; kiểm tra mạng, hoặc bỏ chọn dấu thời gian (chi tiết: {e})",
        "nexus-token/src/timestamp.rs",
    ),
    p("the timestamp server refused with code {status}", "máy chủ dấu thời gian từ chối, mã {status}", "nexus-token/src/timestamp.rs"),
    p("the timestamp server's answer broke off: {e}", "máy chủ dấu thời gian trả lời dở dang (chi tiết: {e})", "nexus-token/src/timestamp.rs"),
    // Signing with the Windows certificate store (`pdfcraft_sign::windows`) and its errors.
    p(
        "the Windows certificate store key couldn't be opened for signing (is the smart card or token connected?): {e}",
        "không mở được khóa trong kho chứng thư Windows để ký (USB token hoặc thẻ thông minh đã cắm chưa?): {e}",
        "sign/src/windows.rs",
    ),
    p(
        "the Windows certificate store didn't sign (key use may have been cancelled): {e}",
        "kho chứng thư Windows không ký (có thể việc dùng khóa đã bị hủy, ví dụ hủy nhập mã PIN): {e}",
        "sign/src/windows.rs",
    ),
    p("no Windows certificate store identity {name}", "không có chứng thư số {name} trong kho chứng thư Windows", "sign/src/windows.rs"),
    p(
        "the Windows Current User Personal store couldn't be opened: {e}",
        "không mở được kho chứng thư cá nhân (Personal) của người dùng Windows: {e}",
        "sign/src/windows.rs",
    ),
    p("the Windows certificate store couldn't be searched: {e}", "không tìm được trong kho chứng thư Windows: {e}", "sign/src/windows.rs"),
    p("the certificate can't be read: {e}", "không đọc được chứng thư: {e}", "sign/src/windows.rs"),
    p(
        "its {kind} key can't sign through Nexus PDF yet (RSA, P-256 and P-384 only)",
        "khóa {kind} của chứng thư này chưa ký được bằng Nexus PDF (chỉ hỗ trợ RSA, P-256 và P-384)",
        "sign/src/windows.rs",
    ),
    p("its private key can't be opened: {e}", "không mở được khóa riêng: {e}", "sign/src/windows.rs"),
    p("{e} (Windows error 0x{code})", "{e} (mã lỗi Windows 0x{code})", "sign/src/windows.rs"),
    p("Windows error 0x{code}", "lỗi Windows 0x{code}", "sign/src/windows.rs"),
    p("malformed data: {e}", "dữ liệu bị lỗi: {e}", "sign/src/lib.rs"),
    p("not supported: {e}", "chưa được hỗ trợ: {e}", "sign/src/lib.rs"),
    // Printing (`pdfcraft_print`).
    p(
        "printing needs {dll}, which this Windows installation lacks; use Save as PDF instead",
        "máy in cần {dll} nhưng bản Windows này không có; hãy dùng Lưu dưới dạng PDF",
        "print/src/spool.rs",
    ),
    // Text recognition (`pdfcraft_ocr`).
    p("text recognition failed: {e}", "nhận dạng chữ thất bại: {e}", "ocr/src/lib.rs"),
    p("the tesseract program is not available: {e}", "không dùng được chương trình tesseract: {e}", "ocr/src/lib.rs"),
    p("tesseract did not finish within {n} seconds", "tesseract chưa xong sau {n} giây", "ocr/src/lib.rs"),
    p("tesseract produced more than {n} bytes of output", "tesseract trả về hơn {n} byte dữ liệu", "ocr/src/lib.rs"),
    p("tesseract failed: {e}", "tesseract gặp lỗi: {e}", "ocr/src/lib.rs"),
    // Opening Office files with LibreOffice (`pdfcraft_create::office`; each is "{name}: …").
    pa(
        "{name}: opening Word, Excel and PowerPoint files needs LibreOffice, which isn't installed (get it free from libreoffice.org)",
        "{name}: cần LibreOffice để mở tệp DOCX, XLSX và PPTX nhưng máy chưa cài (tải miễn phí tại libreoffice.org)",
        "create/src/office.rs",
        "{name}: opening Word, Excel and PowerPoint files needs LibreOffice, which isn't installed (get it free from libreoffice.org)",
    ),
    p(
        "{name}: Office documents open only in the desktop app, which converts them with LibreOffice",
        "{name}: tệp văn phòng chỉ mở được trong ứng dụng máy tính, nơi LibreOffice chuyển đổi chúng",
        "create/src/office.rs",
    ),
    pa(
        "{name}: LibreOffice took longer than {n} seconds and was stopped",
        "{name}: LibreOffice chạy quá {n} giây nên đã bị dừng",
        "create/src/office.rs",
        "LibreOffice took longer than {} seconds and was stopped",
    ),
    pa(
        "{name}: couldn't start LibreOffice ({program}): {e}",
        "{name}: không khởi động được LibreOffice ({program}): {e}",
        "create/src/office.rs",
        "couldn't start LibreOffice ({}): {e}",
    ),
    pa(
        "{name}: LibreOffice couldn't convert it ({status})",
        "{name}: LibreOffice không chuyển đổi được tệp ({status})",
        "create/src/office.rs",
        "LibreOffice couldn't convert it ({status})",
    ),
    pa(
        "{name}: LibreOffice didn't produce a PDF; the file may be damaged or password-protected",
        "{name}: LibreOffice không tạo ra PDF; tệp có thể bị hỏng hoặc có mật khẩu",
        "create/src/office.rs",
        "LibreOffice didn't produce a PDF; the file may be damaged or password-protected",
    ),
    pa(
        "{name}: LibreOffice's output isn't a PDF",
        "{name}: kết quả của LibreOffice không phải PDF",
        "create/src/office.rs",
        "LibreOffice's output isn't a PDF",
    ),
    pa(
        "{name}: this isn't a Word, Excel or PowerPoint file",
        "{name}: đây không phải tệp DOCX, XLSX hay PPTX",
        "create/src/office.rs",
        "this isn't a Word, Excel or PowerPoint file",
    ),
    // Edit text with a font that can't lay the text out (`pdfcraft_edit`).
    p(
        "{family} cannot shape this text with its own layout; choose a font that covers it",
        "phông {family} không dàn được đoạn chữ này; hãy chọn phông có đủ các ký tự",
        "edit/src/text_regions/styled.rs",
    ),
];

/// What the writer adds to an "access denied" from Windows when it is the folder that refuses.
const FOLDER_REFUSES: &str = ". This folder doesn't let the app create files in it";

/// `e`, the failure to write the file `path`, saying that it is the folder that refuses when there
/// is no such file yet: on Windows "access denied" (5) is also what a file open in another program
/// gives.
pub(crate) fn of_the_folder(e: std::io::Error, path: &std::path::Path, windows: bool) -> std::io::Error {
    if windows && e.raw_os_error() == Some(5) && std::fs::symlink_metadata(path).is_err() {
        return std::io::Error::new(e.kind(), format!("{e}{FOLDER_REFUSES}"));
    }
    e
}

/// Why a save can't be made, when the person can do something about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaveTrouble {
    NoFolder,
    Full,
    Denied,
    Busy,
    /// Windows says "access denied" for a file another program has open, and for a folder that
    /// lets nothing be replaced.
    BusyOrDenied,
}

impl SaveTrouble {
    /// What the system's error `code` means for a save: other numbers on Windows than elsewhere.
    /// `folder`: the new file could not even be made beside the old one.
    fn of(code: i64, windows: bool, folder: bool) -> Option<Self> {
        Some(match (windows, code) {
            // The folder, the drive or the network place it is on is gone.
            (true, 2 | 3 | 15 | 20 | 21 | 53 | 55 | 59 | 64 | 67 | 121 | 1167 | 1222 | 1231 | 1232) | (false, 2 | 6 | 19) => Self::NoFolder,
            (true, 39 | 112) | (false, 28) => Self::Full,
            (true, 5) if !folder => Self::BusyOrDenied,
            (true, 5 | 19) | (false, 1 | 13 | 30) => Self::Denied,
            (true, 32 | 33 | 1224) | (false, 16 | 26) => Self::Busy,
            _ => return None,
        })
    }

    /// Why, and what to do. The commands are named as this app's menus name them.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::NoFolder => {
                ("không thấy thư mục chứa tệp. Có thể USB đã rút hoặc mất kết nối mạng", "cắm lại rồi bấm Lưu, hoặc dùng Lưu thành để lưu chỗ khác")
            }
            Self::Full => ("ổ đĩa đã đầy", "xóa bớt tệp rồi bấm Lưu, hoặc dùng Lưu thành để lưu sang ổ khác"),
            Self::Denied => ("không được phép ghi vào thư mục này", "dùng Lưu thành để lưu chỗ khác"),
            Self::Busy => ("tệp đang mở ở chương trình khác", "đóng tệp ở đó rồi bấm Lưu, hoặc dùng Lưu thành để lưu chỗ khác"),
            Self::BusyOrDenied => (
                "tệp có thể đang mở ở chương trình khác, hoặc thư mục không cho ghi",
                "đóng tệp ở chương trình kia rồi bấm Lưu, hoặc dùng Lưu thành để lưu chỗ khác",
            ),
        }
    }
}

/// What a save of the file `name` that failed with `error` says in Vietnamese: that it isn't
/// saved, why, that the document is still there, and what to do. `None` for an error the person
/// can't act on, which is said as any other. Without a `name` the file is the one `error` starts
/// with (`{path}: {the system's words} (os error N)`).
pub fn save_failed(name: Option<&str>, error: &str) -> Option<String> {
    if crate::i18n::current().code() != VI {
        return None;
    }
    said_of_save(name, error, cfg!(windows))
}

fn said_of_save(name: Option<&str>, error: &str, windows: bool) -> Option<String> {
    let at = error.rfind("(os error ")?;
    let (before, rest) = (error.get(..at)?, error.get(at + "(os error ".len()..)?);
    let (code, after) = rest.split_once(')')?;
    let folder = after == FOLDER_REFUSES;
    if !(folder || after.trim_matches(['.', ' ']).is_empty()) {
        return None;
    }
    let (why, what_now) = SaveTrouble::of(code.trim().parse().ok()?, windows, folder)?.words();
    log::warn!("a save failed: {error}");
    let path = name.or_else(|| before.rfind(": ").and_then(|end| before.get(..end))).unwrap_or_default();
    // Either separator: a Windows path is written with `\` whatever system reads the message.
    let file = path.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let file = if file.is_empty() { String::new() } else { format!(" “{file}”") };
    Some(format!("Chưa lưu được{file}: {why}. Tài liệu vẫn đang mở: {what_now}."))
}

/// What the person can do when the redaction marks can't be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RedactNext {
    /// A document made of pictures of the pages has nothing hidden that could repeat what is
    /// removed: the marks clear its pixels.
    Pictures,
    /// The comment or stamp that shares the picture is in the way.
    ThatComment,
    /// One of the comments may be in the way; it can't be told which.
    SomeComment,
}

impl RedactNext {
    /// The tab is named as both layouts of the window name it.
    fn words(self) -> &'static str {
        match self {
            Self::Pictures => "Cách khác: vào Chuyển đổi để xuất các trang ra ảnh, tạo một PDF mới từ các ảnh đó rồi che trên tệp mới",
            Self::ThatComment => "Hãy xóa nhận xét hoặc con dấu đó rồi che lại",
            Self::SomeComment => "Hãy xóa các nhận xét và con dấu không cần giữ rồi che lại",
        }
    }
}

/// How `RedactError::Refused` words its reason (`redact/src/lib.rs`).
const REDACT_REFUSED: (&str, &str) = ("the document can't be redacted safely: ", "; the operation was refused");

/// Why a redaction is refused when it can't be shown that the removed content leaves the file
/// (`redact/src/shown.rs`), and what to do.
const REDACT_REASONS: &[(&str, &str, RedactNext)] = &[
    (
        "cleanup cannot establish effective paint use of selected resources; nothing was applied",
        "không biết chắc ảnh thu nhỏ của trang cần che có còn hiện ở trang khác không",
        RedactNext::Pictures,
    ),
    (
        "the thumbnail of a redacted page is also used as something other than a picture",
        "ảnh thu nhỏ của trang cần che còn được dùng vào việc khác trong tệp nên không xóa hẳn được",
        RedactNext::Pictures,
    ),
    (
        "cleanup cannot establish complete surviving appearance paint use; nothing was applied",
        "không biết chắc ảnh cần xóa có còn hiện trong một nhận xét hoặc con dấu không",
        RedactNext::SomeComment,
    ),
    (
        "an image or form being removed is also used by a surviving annotation appearance; nothing was applied",
        "ảnh cần xóa còn được dùng trong một nhận xét hoặc con dấu",
        RedactNext::ThatComment,
    ),
    (
        "a picture is named through more references than can be followed",
        "tệp lưu ảnh theo cách quá vòng vèo nên không kiểm tra hết được",
        RedactNext::Pictures,
    ),
    (
        "forms, patterns, masks or glyphs are nested deeper than can be followed",
        "hình trong tệp lồng nhau quá nhiều lớp nên không kiểm tra hết được",
        RedactNext::Pictures,
    ),
    (
        "a form draws something its resources don't list",
        "một hình trong tệp bị thiếu dữ liệu nên không biết chắc nội dung cần che có còn hiện ở chỗ khác không",
        RedactNext::Pictures,
    ),
    (
        "content has bytes that can't be read, so whether it shows a removed thumbnail can't be told",
        "một phần tệp bị hỏng nên không biết chắc nội dung cần che có còn hiện ở chỗ khác không",
        RedactNext::Pictures,
    ),
    (
        "a Type 3 font is written inside a resource dictionary, not as an object of its own",
        "một phông chữ trong tệp được lưu theo kiểu không kiểm tra được",
        RedactNext::Pictures,
    ),
];

/// What applying the redaction marks says in Vietnamese when `error` stopped it: that nothing is
/// redacted and the document is as it was (`pdfcraft_redact::apply` works on a copy), why, and
/// what to do when there is something to do. `None` in any other interface language.
pub fn redaction_refused(error: &str) -> Option<String> {
    if crate::i18n::current().code() != VI {
        return None;
    }
    log::warn!("applying the redaction marks failed: {error}");
    let reason = error.strip_prefix(REDACT_REFUSED.0).and_then(|e| e.strip_suffix(REDACT_REFUSED.1)).unwrap_or(error);
    let known = REDACT_REASONS.iter().find(|(en, ..)| *en == reason).map(|(_, why, next)| ((*why).to_owned(), Some(*next)));
    // What the pages draw is read to the end only now, so a damaged part of the file stops it.
    let (why, next) = known.unwrap_or_else(|| {
        if reason.starts_with("stream data could not be decoded: ") {
            ("một phần tệp bị hỏng hoặc nén theo kiểu chưa đọc được".to_owned(), Some(RedactNext::Pictures))
        } else {
            (say(reason, 0), None)
        }
    });
    let next = next.map(|n| format!(" {}.", n.words())).unwrap_or_default();
    Some(format!("Chưa che được gì, tài liệu vẫn như cũ: {why}.{next}"))
}

/// How many seconds a notice stays: 3.5 as upstream's do, and longer for one that takes longer to
/// read (about three words a second).
pub(crate) fn seconds_shown(notice: &str) -> f64 {
    let words = u32::try_from(notice.split_whitespace().count()).unwrap_or(u32::MAX);
    (f64::from(words) * 0.35).clamp(3.5, 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, current, set_current};

    /// Save on a drive that is gone: the notice says what to do.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_save_where_the_folder_is_gone_says_what_to_do() {
        in_vietnamese(|| {
            let pdf = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
            let mut app = crate::PdfCraftApp::new();
            app.open_bytes("a.pdf", None, pdf.to_vec()).unwrap();
            let gone = std::env::temp_dir().join(format!("nexus-no-such-{}", std::process::id())).join("Hợp đồng.pdf");
            app.save_override = Some(gone.to_string_lossy().into_owned());
            assert!(!app.save_view(0, crate::SaveTarget::As));
            let said = app.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
            assert!(said.starts_with("Chưa lưu được “Hợp đồng.pdf”: không thấy thư mục"), "{said}");
            let save_as = crate::i18n::tr(current(), "Save as…");
            assert_eq!(save_as.trim_end_matches('…'), "Lưu thành", "the command is named as in the menus");
        });
    }

    /// Whoever pressed Save is told that it isn't saved, why, that the work is still there, and
    /// what to do, whichever system says so in whatever language.
    #[test]
    fn a_failed_save_says_why_and_what_to_do() {
        let says = |code: i64, windows: bool| said_of_save(None, &format!("C:\\Sổ sách\\Sổ quỹ.pdf: Lỗi. (os error {code})"), windows);
        for (codes, windows, why, what_now) in [
            (&[2, 3, 15, 21, 53, 55, 64, 67, 1167, 1222][..], true, "không thấy thư mục", "cắm lại"),
            (&[2], false, "không thấy thư mục", "cắm lại"),
            (&[39, 112], true, "đã đầy", "xóa bớt"),
            (&[28], false, "đã đầy", "xóa bớt"),
            (&[19], true, "không được phép ghi", "Lưu thành"),
            (&[5], true, "có thể đang mở ở chương trình khác, hoặc thư mục không cho ghi", "đóng tệp"),
            (&[1, 13, 30], false, "không được phép ghi", "Lưu thành"),
            (&[32, 33], true, "chương trình khác", "đóng tệp"),
        ] {
            for &code in codes {
                let said = says(code, windows).unwrap_or_else(|| panic!("{code} says nothing"));
                assert!(said.starts_with("Chưa lưu được “Sổ quỹ.pdf”: "), "{said}");
                assert!(said.contains("Tài liệu vẫn đang mở") && said.contains("Lưu thành"), "{said}");
                assert!(said.contains(why) && said.contains(what_now), "{code}: {said}");
            }
        }
        assert_eq!(says(9999, true), None, "said as any other error");
        assert_eq!(says(5, false), None, "elsewhere 5 is a failing drive");
        // The folder refuses the new file itself: nothing is open anywhere.
        let refused = said_of_save(None, &format!("C:\\Sổ sách\\a.x: Từ chối. (os error 5){FOLDER_REFUSES}"), true).unwrap_or_default();
        assert!(refused.contains("không được phép ghi vào thư mục") && !refused.contains("chương trình khác"), "{refused}");
        // It says so when there was no file to replace.
        let denied = || std::io::Error::from_raw_os_error(5);
        let (here, new) = (std::env::current_exe().unwrap(), std::path::Path::new("/no/such/a.pdf"));
        assert!(of_the_folder(denied(), new, true).to_string().ends_with(FOLDER_REFUSES));
        in_vietnamese(|| assert_eq!(say_error(&of_the_folder(denied(), new, true).to_string()), say_error(&denied().to_string())));
        assert_eq!(of_the_folder(denied(), &here, true).raw_os_error(), Some(5), "a file to replace");
        assert_eq!(of_the_folder(denied(), new, false).raw_os_error(), Some(5), "another system");
        assert_eq!(said_of_save(None, "Sorting isn't allowed", false), None);
        assert!(said_of_save(Some("/a/b.pdf"), "No such file (os error 2)", false).is_some_and(|said| said.contains("“b.pdf”")));
    }

    /// A one-page file whose marked picture (or thumbnail) can't be shown to leave with the mark.
    /// `page` goes into the page, `extra` are the objects from 6 on: 5 is the picture `/Im`.
    #[cfg(not(target_arch = "wasm32"))]
    fn marked_pdf(page: &str, content: &str, extra: &[(&str, &str)]) -> Vec<u8> {
        let stream = |entries: &str, data: &str| format!("<< {entries} /Length {} >>\nstream\n{data}\nendstream", data.len());
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".to_owned(),
            format!("<< /Type /Page /Parent 2 0 R /Contents 4 0 R {page} >>"),
            stream("", content),
            stream("/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", "x"),
        ];
        objects.extend(extra.iter().map(|(entries, data)| if data.is_empty() { (*entries).to_owned() } else { stream(entries, data) }));
        let body: String = objects.iter().zip(1..).map(|(o, n)| format!("{n} 0 obj\n{o}\nendobj\n")).collect();
        format!("%PDF-1.7\n{body}trailer\n<< /Root 1 0 R >>\n%%EOF\n").into_bytes()
    }

    /// The marks of a file that can't be redacted safely are applied through the app: the notice
    /// says that nothing was redacted, why, and what to do, and the marks are still there.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_refused_redaction_says_that_nothing_changed_and_what_to_do() {
        const MARK: &str = "<< /Type /Annot /Subtype /Redact /Rect [0 0 100 100] /QuadPoints [0 100 100 100 0 0 100 0] >>";
        const FORM: &str = "/Type /XObject /Subtype /Form /BBox [0 0 100 100]";
        const SHOWN: &str = "q 100 0 0 100 0 0 cm /Im Do Q";
        let stamp = "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [120 200 180 260] /AP << /N 8 0 R >> >>";
        let stamped = "/Resources << /XObject << /Im 5 0 R >> >> /Annots [6 0 R 7 0 R]";
        let own = format!("{FORM} /Resources << /XObject << /Im 5 0 R >> >>");
        let thumb = "/Thumb 5 0 R /Resources << /XObject << /Im 5 0 R /Fm 7 0 R >> >> /Annots [6 0 R]";
        let unknown_filter = format!("{FORM} /Filter /NoSuchFilter");
        in_vietnamese(|| {
            for (pdf, why, next) in [
                (marked_pdf(stamped, SHOWN, &[(MARK, ""), (stamp, ""), (&own, SHOWN)]), "nhận xét hoặc con dấu", RedactNext::ThatComment),
                (marked_pdf(thumb, "q 1 0 0 1 120 200 cm /Fm Do Q", &[(MARK, ""), (FORM, "0 0 m ) > 0 0 l")]), "bị hỏng", RedactNext::Pictures),
                (marked_pdf(thumb, "q 1 0 0 1 120 200 cm /Fm Do Q", &[(MARK, ""), (&unknown_filter, "?")]), "bị hỏng hoặc nén", RedactNext::Pictures),
            ] {
                let mut app = crate::PdfCraftApp::new();
                app.open_bytes("a.pdf", None, pdf).unwrap();
                assert!(!app.apply_edit(pdfcraft_engine::Edit::ApplyRedactions { pages: None }), "{why}");
                let said = app.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
                assert!(said.starts_with("Chưa che được gì, tài liệu vẫn như cũ: ") && said.contains(why), "{said}");
                assert!(said.ends_with(&format!(" {}.", next.words())), "{said}");
                assert!(english_left(&said).is_empty() && !said.contains("chi tiết"), "{said}");
                let (_, id) = app.active_ids().unwrap();
                assert_eq!(app.session.get(id).unwrap().redaction_marks(), 1, "the mark is still there: {said}");
            }
        });
    }

    /// Every reason the redaction gives for refusing a document has its Vietnamese, worded as the
    /// redaction words it now, and the tab it names is there.
    #[test]
    fn every_refused_redaction_is_said_in_vietnamese() {
        let shown = include_str!("../../redact/src/shown.rs");
        let reasons: Vec<&str> = shown.split("refused(\"").skip(1).filter_map(|after| after.split('"').next()).collect();
        assert!(reasons.len() >= REDACT_REASONS.len(), "{reasons:?}");
        for (en, ..) in REDACT_REASONS {
            assert!(reasons.contains(en), "{en:?} is no longer a reason in redact/src/shown.rs: update REDACT_REASONS");
        }
        let written = format!("{}{{0}}{}", REDACT_REFUSED.0, REDACT_REFUSED.1);
        assert!(include_str!("../../redact/src/lib.rs").contains(&written), "RedactError::Refused is worded otherwise: update REDACT_REFUSED");
        in_vietnamese(|| {
            for reason in reasons {
                let said = redaction_refused(&written.replace("{0}", reason)).unwrap_or_default();
                assert!(vietnamese(&said) && english_left(&said).is_empty() && !said.contains("chi tiết"), "{reason}: {said}");
            }
            assert!(RedactNext::Pictures.words().contains(crate::nexus_wps::tx("Convert")), "the tab is named as it is shown");
        });
    }

    /// A long notice stays long enough to be read; a short one goes as soon as it did.
    #[test]
    fn a_long_notice_stays_longer() {
        assert!(seconds_shown("Đã lưu") < seconds_shown(&"từ ".repeat(40)));
        assert!(seconds_shown(&"từ ".repeat(40)) < 30.0);
    }

    /// Runs `f` with the interface in Vietnamese (skipped without the embedded catalogs).
    fn in_vietnamese(f: impl FnOnce()) {
        if !crate::i18n::needs_catalogs() {
            return;
        }
        let Some(vi) = Lang::from_code("vi") else { panic!("the Vietnamese catalog is embedded") };
        let before = current();
        set_current(vi);
        f();
        set_current(before);
    }

    /// English words a Vietnamese sentence never has: one of them outside a "(chi tiết: …)"
    /// detail means English was left in.
    fn english_left(s: &str) -> Vec<String> {
        const ENGLISH: [&str; 24] = [
            "the", "is", "was", "not", "and", "of", "to", "be", "can't", "couldn't", "value", "entered", "field", "format", "match", "document",
            "file", "process", "because", "another", "allow", "password", "wrong", "error",
        ];
        let outside = match s.find("(chi tiết:") {
            Some(at) => s.get(..at).unwrap_or_default(),
            None => s,
        };
        outside.split(|c: char| !(c.is_alphanumeric() || c == '\'')).map(str::to_lowercase).filter(|w| ENGLISH.contains(&w.as_str())).collect()
    }

    fn vietnamese(s: &str) -> bool {
        looks_vietnamese(s.split("(chi tiết:").next().unwrap_or(s))
    }

    #[test]
    fn a_form_format_refusal_is_said_in_vietnamese_with_the_field_name_kept() {
        in_vietnamese(|| {
            let raw = "The value entered does not match the format of the field [ Số tiền ]";
            let said = say_error(raw);
            assert!(vietnamese(&said) && english_left(&said).is_empty(), "{said}");
            assert!(said.contains("[ Số tiền ]"), "the field's name stays: {said}");
            let range = say_error("Invalid value: must be greater than or equal to 1 and less than or equal to 12.");
            assert!(vietnamese(&range) && english_left(&range).is_empty() && range.contains('1') && range.contains("12"), "{range}");
        });
    }

    #[test]
    fn a_security_refusal_names_what_was_refused_in_vietnamese() {
        in_vietnamese(|| {
            for (noun, _) in NOUNS {
                let raw = pdfcraft_engine::EditError::NotPermitted(noun).to_string();
                let said = say_error(&raw);
                assert!(vietnamese(&said) && english_left(&said).is_empty() && !said.contains(noun), "{raw} → {said}");
            }
        });
    }

    #[test]
    fn a_save_refused_because_the_file_is_in_use_is_said_by_its_code() {
        in_vietnamese(|| {
            let raw = "The process cannot access the file because it is being used by another process. (os error 32)";
            let said = say_error(raw);
            assert!(vietnamese(&said) && english_left(&said).is_empty() && said.contains("32"), "{said}");
            // On Windows, 32 is a sharing violation: the advice names the other program.
            assert!(os_meaning(32, true).is_some_and(|m| m.contains("chương trình khác")));
            // A file name in front of the system's text stays, and the meaning follows it.
            let named = say_error("C:\\Chữ ký\\a.pfx: Access is denied. (os error 5)");
            assert!(named.starts_with("C:\\Chữ ký\\a.pfx: ") && english_left(&named).is_empty(), "{named}");
            let unknown_code = say_error("Something odd happened (os error 9999)");
            assert!(vietnamese(&unknown_code) && english_left(&unknown_code).is_empty() && unknown_code.contains("9999"), "{unknown_code}");
            assert!(unknown_code.contains("(chi tiết: Something odd happened)"), "the system's words stay as a detail: {unknown_code}");
        });
    }

    #[test]
    fn a_wrong_source_password_is_said_in_vietnamese() {
        in_vietnamese(|| {
            for raw in [pdfcraft_engine::SourceProblem::WrongPassword.to_string(), "the password is wrong".to_owned()] {
                let said = say_error(&raw);
                assert!(vietnamese(&said) && english_left(&said).is_empty(), "{said}");
            }
            // Inside a reason the engine wraps around it, too.
            let wrapped = say_error(&pdfcraft_engine::EditError::Source(format!("a.pdf: {}", pdfcraft_engine::SourceProblem::Password)).to_string());
            assert!(vietnamese(&wrapped) && english_left(&wrapped).is_empty() && wrapped.contains("a.pdf"), "{wrapped}");
        });
    }

    #[test]
    fn an_unknown_error_is_a_vietnamese_sentence_with_the_english_as_a_detail() {
        in_vietnamese(|| {
            let raw = "the frobnicator refused the widget";
            let said = say_error(raw);
            assert!(vietnamese(&said), "{said}");
            assert!(english_left(&said).is_empty(), "the English only inside the detail: {said}");
            assert!(said.contains(&format!("(chi tiết: {raw})")), "the English is kept for support: {said}");
            // Nested: the known part is Vietnamese, the unknown one a detail inside it.
            let nested = say_error(&format!("this document can't be edited: {raw}"));
            assert!(english_left(&nested).is_empty() && nested.contains(raw), "{nested}");
        });
    }

    #[test]
    fn vietnamese_text_and_other_languages_are_left_as_they_are() {
        in_vietnamese(|| {
            let already = "Thiết lập bảo mật của tài liệu không cho phép thay đổi này";
            assert_eq!(say_error(already), already);
        });
        let before = current();
        set_current(Lang::EN);
        let raw = "the password is wrong";
        assert_eq!(say_error(raw), raw, "English keeps the engine's words");
        set_current(before);
    }

    #[test]
    fn a_notice_on_its_own_starts_with_a_capital() {
        in_vietnamese(|| {
            let said = say_error_sentence("the password is wrong");
            assert!(said.chars().next().is_some_and(char::is_uppercase), "{said}");
        });
    }

    #[test]
    fn every_typed_engine_error_the_tables_name_is_translated() {
        in_vietnamese(|| {
            use pdfcraft_engine::{EditError, SourceProblem};
            let raws = [
                EditError::ReadOnly("the document structure could not be read for editing".into()).to_string(),
                EditError::Write("the file is read-only; save a copy with Save As".into()).to_string(),
                EditError::Reopen("the document has no pages".into()).to_string(),
                EditError::SignedRewrite("Rotate pages".into()).to_string(),
                EditError::Cancelled.to_string(),
                SourceProblem::NotPermitted.to_string(),
                pdfcraft_render::OpenError::Invalid("no readable page tree or cross-reference data was found".into()).to_string(),
                pdfcraft_ocr::OcrError::Timeout(30).to_string(),
                pdfcraft_ocr::OcrError::Recognize("the image is empty".into()).to_string(),
            ];
            for raw in raws {
                let said = say_error(&raw);
                assert!(!said.contains("chi tiết") && english_left(&said).is_empty(), "{raw} → {said}");
            }
        });
    }

    /// The engine sources the patterns were written from, by the `src` they name.
    const SOURCES: &[(&str, &str)] = &[
        ("forms/src/af/format.rs", include_str!("../../forms/src/af/format.rs")),
        ("forms/src/scripting.rs", include_str!("../../forms/src/scripting.rs")),
        ("forms/src/lib.rs", include_str!("../../forms/src/lib.rs")),
        ("engine/src/error.rs", include_str!("../../engine/src/error.rs")),
        ("engine/src/open.rs", include_str!("../../engine/src/open.rs")),
        ("organize/src/lib.rs", include_str!("../../organize/src/lib.rs")),
        ("organize/src/outline.rs", include_str!("../../organize/src/outline.rs")),
        ("a11y/src/autotag.rs", include_str!("../../a11y/src/autotag.rs")),
        ("render/src/lib.rs", include_str!("../../render/src/lib.rs")),
        ("render/src/inspect/core.rs", include_str!("../../render/src/inspect/core.rs")),
        ("ui-egui/src/app/files.rs", include_str!("app/files.rs")),
        ("platform/src/staging.rs", include_str!("../../platform/src/staging.rs")),
        ("sign/src/windows.rs", include_str!("../../sign/src/windows.rs")),
        ("nexus-token/src/pkcs11.rs", include_str!("../../nexus-token/src/pkcs11.rs")),
        ("nexus-token/src/timestamp.rs", include_str!("../../nexus-token/src/timestamp.rs")),
        ("sign/src/lib.rs", include_str!("../../sign/src/lib.rs")),
        ("print/src/spool.rs", include_str!("../../print/src/spool.rs")),
        ("print/src/sheets.rs", include_str!("../../print/src/sheets.rs")),
        ("ocr/src/lib.rs", include_str!("../../ocr/src/lib.rs")),
        ("create/src/office.rs", include_str!("../../create/src/office.rs")),
        ("edit/src/nexus_paragraph.rs", include_str!("../../edit/src/nexus_paragraph.rs")),
        ("edit/src/text/rewrite.rs", include_str!("../../edit/src/text/rewrite.rs")),
        ("edit/src/text/fallback.rs", include_str!("../../edit/src/text/fallback.rs")),
        ("edit/src/text_regions/styled.rs", include_str!("../../edit/src/text_regions/styled.rs")),
        ("engine/src/edit/run.rs", include_str!("../../engine/src/edit/run.rs")),
        ("engine/src/session/files.rs", include_str!("../../engine/src/session/files.rs")),
        ("annot/src/create.rs", include_str!("../../annot/src/create.rs")),
        ("annot/src/info.rs", include_str!("../../annot/src/info.rs")),
        ("annot/src/links.rs", include_str!("../../annot/src/links.rs")),
        ("annot/src/modify.rs", include_str!("../../annot/src/modify.rs")),
        ("engine/src/camera.rs", include_str!("../../engine/src/camera.rs")),
        ("engine/src/find_replace.rs", include_str!("../../engine/src/find_replace.rs")),
        ("engine/src/object_clip.rs", include_str!("../../engine/src/object_clip.rs")),
        ("engine/src/scan_clean.rs", include_str!("../../engine/src/scan_clean.rs")),
        ("engine/src/session/save.rs", include_str!("../../engine/src/session/save.rs")),
        ("organize/src/attachments.rs", include_str!("../../organize/src/attachments.rs")),
        ("organize/src/import/copy.rs", include_str!("../../organize/src/import/copy.rs")),
    ];

    /// `s` with every `{…}` written as `{}`, a quoted hole (`"{}"`, what `{:?}` prints) as a
    /// hole, and Rust's `\"` as `"`, so a wording and its `format!` source compare.
    fn normalized(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some((before, after)) = rest.split_once('{') {
            out.push_str(before);
            match after.split_once('}') {
                Some((_, tail)) => {
                    out.push_str("{}");
                    rest = tail;
                }
                None => {
                    out.push('{');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out.replace("\\\"", "\"").replace("\"{}\"", "{}")
    }

    fn source(key: &str) -> &'static str {
        SOURCES.iter().find(|(k, _)| *k == key).map(|(_, s)| *s).unwrap_or_else(|| panic!("no source {key} in SOURCES"))
    }

    /// Every pattern's wording (or its anchor, a literal of the wording) is still written in the
    /// engine source it names: a reworded engine message fails here instead of reaching the
    /// interface in English.
    #[test]
    fn every_pattern_is_still_the_engines_wording() {
        for pattern in PATTERNS {
            let Some(src) = pattern.src else { continue };
            let anchor = normalized(pattern.anchor.unwrap_or(pattern.en));
            assert!(normalized(pattern.en).contains(&anchor), "{:?}: its anchor is part of the wording", pattern.en);
            // The source is searched as written, not normalized: a whole file's code blocks
            // (`fn f() {` … `{field}`) would swallow text. An anchor is a literal; a wording is
            // found when each of its literal pieces between holes is.
            let written = source(src).replace("\\\"", "\"");
            let found = match pattern.anchor {
                Some(a) => written.contains(a),
                None => anchor.split("{}").map(str::trim).filter(|p| !p.is_empty()).all(|p| written.contains(p)),
            };
            assert!(found, "{:?} is no longer in {src}: update nexus_errors.rs", pattern.en);
        }
    }

    /// The whole sentences of [`EXACT`] and [`NOUNS`] the repository writes are still written so.
    #[test]
    fn every_exact_sentence_and_noun_is_still_the_engines_wording() {
        let all: String = SOURCES.iter().map(|(_, s)| *s).collect::<Vec<_>>().join("\n");
        // craft-pdf's `CosError` (outside this repository).
        let elsewhere = ["not a PDF file (no %PDF- header)", "this document was opened read-only with a decode limit and cannot be saved"];
        for (en, _) in EXACT.iter().filter(|(en, _)| !elsewhere.contains(en)) {
            assert!(all.contains(&format!("\"{en}\"")), "{en:?} is no longer written by the engine: update nexus_errors.rs");
        }
        for (en, _) in NOUNS {
            assert!(all.contains(&format!("NotPermitted(\"{en}\")")), "{en:?} is no longer a NotPermitted noun: update NOUNS");
        }
    }

    /// The Vietnamese keeps each pattern's holes, so no value is lost or left as `{name}`.
    #[test]
    fn every_pattern_keeps_its_holes() {
        let holes = |s: &str| {
            let mut v: Vec<String> = pieces(s).into_iter().filter_map(|p| if let Piece::Hole(h) = p { Some(h.to_owned()) } else { None }).collect();
            v.sort();
            v
        };
        for pattern in PATTERNS {
            assert_eq!(holes(pattern.en), holes(pattern.vi), "{:?}", pattern.en);
        }
    }

    /// A hole takes the shortest value that lets the rest of the wording match, and a value with
    /// the wording's own separator in it still matches.
    #[test]
    fn holes_match_values_with_separators_in_them() {
        let found = holes(&pieces("couldn't use {name}: {e}"), "couldn't use a.pdf: the file is not a readable PDF: x");
        assert_eq!(found, Some(vec![("name".to_owned(), "a.pdf"), ("e".to_owned(), "the file is not a readable PDF: x")]));
        assert_eq!(holes(&pieces("page {page} does not exist"), "page  does not exist"), None, "a hole is never empty");
        assert_eq!(holes(&pieces("tesseract failed: {e}"), "tesseract failed: "), None);
    }
}
