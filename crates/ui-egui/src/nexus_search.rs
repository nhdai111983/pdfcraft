//! NexusOffice: how Search Commands matches what is typed against a command's name. Names are
//! shown in the interface's language, so that is what people type, often without the marks
//! ("in dam" for “In đậm”) or with the words in another order.

/// `s` in lower case without Vietnamese marks, precomposed or combining: "Đậm" → "dam".
fn plain(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(base).collect()
}

fn base(c: char) -> char {
    match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        'đ' => 'd',
        _ => c,
    }
}

/// Other everyday Vietnamese words for a command, by its English name: what people say when the
/// name shown is another word for the same thing. Written as [`plain`] leaves them.
fn also(en: &str) -> &'static str {
    match en {
        "Bold" => "in dam chu dam to dam",
        "Italic" => "in nghieng chu nghieng",
        "Underline" => "gach chan gach duoi",
        "Strikethrough" => "gach ngang gach giua chu",
        "Wrap Text" => "ngat dong tu dong xuong dong",
        "Merge & Center" | "Merge Cells" => "tron o hop nhat o gop o",
        "Freeze Panes" => "dong bang co dinh dong cot",
        "Format Painter" => "choi dinh dang sao chep dinh dang",
        "Remove Duplicates" => "xoa trung lap loc trung",
        "Header & Footer" => "tieu de dau trang chan trang",
        "Font Color" => "mau chu",
        "Fill Color" | "Highlight" => "to mau nen to sang",
        "Save As" => "luu thanh luu ten khac",
        _ => "",
    }
}

/// How well a command answers `query`, best first (0), or `None` when it doesn't: `shown` is its
/// name on screen, `more` what else finds it (its English name, its id, its place). The name as
/// typed comes before the same letters with other marks, then the words in any order.
pub fn rank(query: &str, shown: &str, more: &[&str]) -> Option<u8> {
    let (q, name) = (query.trim().to_lowercase(), shown.to_lowercase());
    let (plain_q, plain_name) = (plain(&q), plain(&name));
    let words = |hay: &str| plain_q.split_whitespace().all(|w| hay.contains(w));
    Some(match () {
        () if name == q => 0,
        () if name.starts_with(&q) => 1,
        () if plain_name.starts_with(&plain_q) => 2,
        () if name.contains(&q) => 3,
        () if plain_name.contains(&plain_q) => 4,
        () if words(&plain_name) => 5,
        () if words(&more.iter().fold(plain_name, |all, m| all + " " + &plain(m) + " " + also(m))) => 6,
        () => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::rank;

    /// A name is found as it is shown, without its marks, typed with combining marks, with its
    /// words in another order and by its English name; the closer the name, the earlier it comes.
    #[test]
    fn a_name_is_found_however_it_is_typed() {
        let bold = |q: &str| rank(q, "In đậm", &["Bold", "home.bold"]);
        for q in ["In đậm", "in dam", "IN ĐẬM", "in đa\u{323}\u{302}m", "đậm in", "bold", " đậm ", "chữ đậm"] {
            assert!(bold(q).is_some(), "{q}");
        }
        assert_eq!(bold("in nghiêng"), None);
        assert!(bold("in đậm") < bold("in dam") && bold("in dam") < bold("dam") && bold("dam") < bold("bold"));
    }
}
