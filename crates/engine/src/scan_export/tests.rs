use std::sync::atomic::{AtomicUsize, Ordering};

use pdfcraft_testkit::Pdf;

use super::*;

/// The page, in points; its picture has two pixels to the point.
const W: usize = 300;
const H: usize = 400;

/// What a fake engine reads: lines of words with their boxes in points from the page's top left.
type Words = Vec<Vec<(&'static str, [f32; 4])>>;

/// Reads `pages` one after the other, whatever the pictures show; a page of `None` is an error.
struct Fake {
    pages: Vec<Option<Words>>,
    /// What it reads in one cell, as a line and then twice as a number; `None`: it can't.
    cell: Option<[(&'static str, f32); 3]>,
    calls: AtomicUsize,
}

impl Recognizer for Fake {
    fn id(&self) -> &'static str {
        "fake"
    }
    fn available(&self) -> bool {
        true
    }
    fn languages(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn reads_numbers(&self) -> bool {
        self.cell.is_some()
    }
    fn recognize(&self, image: &OcrImage, options: &RecognizeOptions) -> Result<Vec<Line>, OcrError> {
        if let (Some(cell), true) = (self.cell, options.shows != Shows::Page) {
            let (text, sure) = cell[self.calls.fetch_add(1, Ordering::SeqCst) % 3];
            return Ok(vec![Line { words: vec![Word::new(text, [0.0, 0.0, 9.0, 9.0], "fake").with_confidence(sure)] }]);
        }
        let page = self.pages.get(self.calls.fetch_add(1, Ordering::SeqCst)).cloned().flatten();
        let scale = image.width() as f32 / W as f32;
        let lines = page.ok_or_else(|| OcrError::Recognize("unreadable".into()))?;
        let word = |(text, r): &(&str, [f32; 4])| Word::new(*text, r.map(|v| v * scale), "fake");
        Ok(lines.iter().map(|l| Line { words: l.iter().map(word).collect() }).collect())
    }
}

fn fake(pages: Vec<Option<Words>>) -> (Arc<Fake>, Recognizers) {
    let fake = Arc::new(Fake { pages, cell: None, calls: AtomicUsize::new(0) });
    (fake.clone(), Recognizers { primary: fake, secondary: None })
}

/// A line of 10-point words from `x` along `y` (points from the top), each as wide as its letters.
fn line(x: f32, y: f32, text: &'static str) -> Vec<(&'static str, [f32; 4])> {
    let mut at = x;
    text.split(' ')
        .map(|w| {
            let r = [at, y, at + 5.0 * w.chars().count() as f32, y + 10.0 * ink_height(w) as f32];
            at = r[2] + 3.0;
            (w, r)
        })
        .collect()
}

/// White paper with black bars (points from the top left) two pixels to the point.
fn paper(bars: &[[usize; 4]]) -> Vec<u8> {
    let mut px = vec![255u8; W * 2 * H * 2];
    for [x0, y0, x1, y1] in bars {
        for y in y0 * 2..y1 * 2 {
            px[y * W * 2 + x0 * 2..y * W * 2 + x1 * 2].fill(0);
        }
    }
    px
}

/// Page 1 a scan of `bars` with whatever `over` draws on it (`/Logo` is a small picture), page 2
/// typed over a picture that fills it, page 3 a scan of blank paper.
fn document(bars: &[[usize; 4]], over: &str) -> (Session, DocId) {
    let image = format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8", W * 2, H * 2);
    let resources = |scan: usize| format!("/Resources << /XObject << /Im0 {scan} 0 R /Logo 9 0 R >> /Font << /F1 10 0 R >> >>");
    let page = |scan, contents| format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] {} /Contents {contents} 0 R >>", resources(scan));
    let draw = format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q");
    let bytes = Pdf::new()
        .obj("<< /Type /Catalog /Pages 2 0 R >>")
        .obj("<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>")
        .obj(page(6, 7))
        .obj(page(11, 8))
        .obj(page(11, 12))
        .stream(&image, paper(bars))
        .stream("", format!("{draw} {over}"))
        .stream("", format!("{draw} BT /F1 12 Tf 20 380 Td (Typed words) Tj ET"))
        .stream("/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8", vec![0, 90, 180, 255])
        .obj("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
        .stream(&image, paper(&[]))
        .stream("", draw)
        .build();
    let mut s = Session::new();
    let id = s.open("scan.pdf", None, Arc::new(bytes), None).unwrap();
    (s, id)
}

fn export(s: &Session, id: DocId, format: OfficeFormat, r: &Recognizers) -> (OfficeExport, String) {
    let out = s.office_job(id, format, OcrSettings::default()).unwrap().run(r, |_, _| true).unwrap().unwrap();
    let text = String::from_utf8_lossy(&out.bytes).into_owned();
    (out, text)
}

/// A table of two columns and two rows from (40, 200) to (260, 260), its lines a point thick.
const GRID: [[usize; 4]; 6] =
    [[40, 200, 261, 201], [40, 230, 261, 231], [40, 260, 261, 261], [40, 200, 41, 261], [150, 200, 151, 261], [260, 200, 261, 261]];

fn letter() -> Words {
    vec![
        line(60.0, 30.0, "CỘNG HÒA XÃ HỘI CHỦ NGHĨA"),
        line(50.0, 60.0, "Kính gửi quý khách hàng thân mến của công ty"),
        line(30.0, 74.0, "chúng tôi xin gửi tới quý vị báo giá mới nhất và"),
        line(30.0, 88.0, "mong nhận được hồi âm sớm."),
        line(50.0, 102.0, "Trân trọng cảm ơn và kính chào."),
        // The engine reads across the cells, and the printed line between them as a letter.
        [line(45.0, 208.0, "Mặt hàng"), vec![("|", [149.0, 206.0, 152.0, 218.0])], line(155.0, 208.0, "Đơn giá")].concat(),
        [line(45.0, 238.0, "Giấy in"), line(155.0, 238.0, "120.000")].concat(),
    ]
}

#[test]
fn scanned_pages_are_read_into_paragraphs_and_tables_and_the_document_stays_as_it_was() {
    let (s, id) = document(&GRID, "");
    let bytes = s.get(id).unwrap().bytes.clone();
    let (engine, r) = fake(vec![Some(letter()), None]);
    let (out, text) = export(&s, id, OfficeFormat::Markdown, &r);
    assert_eq!((out.recognized_pages.as_slice(), out.scanned_pages.as_slice()), (&[0][..], &[2][..]));
    assert!(matches!(out.unread_pages.as_slice(), [(2, why)] if why.contains("unreadable")), "{:?}", out.unread_pages);
    assert_eq!(engine.calls.load(Ordering::SeqCst), 2, "the page with words of its own is not read");
    assert!(text.contains("công ty chúng tôi xin gửi tới quý vị báo giá mới nhất và mong nhận được hồi âm sớm."), "one paragraph: {text}");
    assert!(!text.contains("sớm. Trân"), "a first line set in starts another: {text}");
    assert!(text.contains("| Mặt hàng | Đơn giá |") && text.contains("| Giấy in | 120.000 |"), "a table: {text}");
    assert!(!text.contains("# "), "capitals with marks are no larger than the text: {text}");
    assert!(text.contains("Typed words"));
    assert!(out.tables_as_text.is_empty());

    // The picture goes where its words came, and stays where none did.
    let (_, r) = fake(vec![Some(letter()), None]);
    let (_, html) = export(&s, id, OfficeFormat::Html, &r);
    assert_eq!(html.matches("<img").count(), 2, "the typed page's and the unread scan's");

    let doc = s.get(id).unwrap();
    assert!(Arc::ptr_eq(&bytes, &doc.bytes) && !doc.dirty && doc.undo_label().is_none());
    assert_eq!(doc.export_office_checked(OfficeFormat::Markdown).scanned_pages, [0, 2], "asked for without it, nothing is read");
}

#[test]
fn stopping_makes_no_file() {
    let (s, id) = document(&[], "");
    for stop_at in 0..=2 {
        let (_, r) = fake(vec![Some(letter()), Some(letter())]);
        let mut asked = Vec::new();
        let job = s.office_job(id, OfficeFormat::Docx, OcrSettings::default()).unwrap();
        let out = job.run(&r, |done, total| {
            asked.push((done, total));
            done < stop_at
        });
        assert!(matches!(out, Ok(None)), "stopped at {stop_at}");
        assert_eq!(asked.last(), Some(&(stop_at, 2)));
    }
}

#[test]
fn a_picture_placed_on_the_scan_stays_and_its_words_go() {
    let (s, id) = document(&[], "q 60 0 0 60 30 310 cm /Logo Do Q");
    let words = || Some(vec![line(35.0, 50.0, "LOGO"), line(30.0, 150.0, "Nội dung công văn")]);
    let (_, r) = fake(vec![words(), None]);
    let (_, html) = export(&s, id, OfficeFormat::Html, &r);
    assert_eq!(html.matches("<img").count(), 3, "the picture on the scan, not the scan");
    assert!(html.contains("Nội dung công văn") && !html.contains("LOGO"));
}

#[test]
fn a_table_that_can_not_be_told_apart_is_said() {
    // No line on the right, so not a closed grid, and cells that start at no common edge.
    let open: Vec<[usize; 4]> = GRID.iter().filter(|b| b[0] != 260).copied().collect();
    let (s, id) = document(&open, "");
    let rows = vec![line(45.0, 208.0, "Mặt hàng"), line(155.0, 208.0, "Đơn giá"), line(70.0, 238.0, "Giấy in"), line(190.0, 238.0, "120.000")];
    let (_, r) = fake(vec![Some(rows), None]);
    let (out, text) = export(&s, id, OfficeFormat::Markdown, &r);
    assert_eq!(out.tables_as_text, [0]);
    assert!(text.contains("Đơn giá") && !text.contains("| --- |"), "{text}");
}

/// The engine sees a table's words without its lines, and every stroke that crosses one.
#[test]
fn a_tables_lines_are_painted_over_and_the_letters_across_them_stay() {
    // A letter's stem through the middle line.
    let mut bars = GRID.to_vec();
    bars.push([100, 222, 102, 240]);
    let rgba: Vec<u8> = paper(&bars).iter().flat_map(|v| [*v, *v, *v, 255]).collect();
    let image = OcrImage::new(W as u32 * 2, H as u32 * 2, rgba).unwrap();
    let clear = without_lines(&image, &ruled_lines(&image, 2.0), 2.0).unwrap();
    let dark = |x: i64, y: i64| clear.gray(x, y).unwrap() < 128;
    for x in (80..520).filter(|x| !(196..208).contains(x)) {
        assert!((398..524).all(|y| !dark(x, y)), "column {x} still has a line");
    }
    assert!((446..478).all(|y| dark(201, y)), "the stem is whole");
    let frame = [GRID[0], GRID[2], GRID[3], GRID[5]];
    let rgba: Vec<u8> = paper(&frame).iter().flat_map(|v| [*v, *v, *v, 255]).collect();
    let image = OcrImage::new(W as u32 * 2, H as u32 * 2, rgba).unwrap();
    assert!(without_lines(&image, &ruled_lines(&image, 2.0), 2.0).is_none(), "a frame is no table");
}

/// Boxes no page has, and more words than one makes paragraphs of, end in an answer.
#[test]
fn hostile_readings_stay_bounded() {
    let (s, id) = document(&GRID, "");
    let far = vec![
        vec![("a", [f32::NAN, 0.0, 1.0, 1.0]), ("b", [0.0, 0.0, f32::INFINITY, 5.0]), ("c", [9.0, 9.0, 1.0, 1.0])],
        vec![("d", [-1e30, -1e30, 1e30, 1e30]), ("", [1.0, 1.0, 9.0, 9.0])],
    ];
    let many = (0..MAX_ROWS + 10).map(|i| line(30.0, (i % 390) as f32, "một hai")).collect();
    let (_, r) = fake(vec![Some(far), Some(many)]);
    let (out, _) = export(&s, id, OfficeFormat::Docx, &r);
    assert_eq!(out.recognized_pages.len() + out.unread_pages.len(), 2);
}

/// A photo of a sheet made into a page by its pixels, one to the point, is read, and its words are
/// laid out on a sheet of paper, not on one two metres high.
#[test]
fn a_page_as_large_as_its_pictures_pixels_is_read_onto_a_sheet() {
    let mut s = Session::new();
    let (w, h) = (1800u32, 2400u32);
    let photo = crate::export::encode_png(w, h, &vec![255; (w * h * 4) as usize]).unwrap();
    let bytes = s.create_from_images(&[("photo.png".into(), photo)]).unwrap();
    let id = s.open("photo.pdf", None, bytes, None).unwrap();
    let (_, r) = fake(vec![Some(letter())]);
    let job = s.office_job(id, OfficeFormat::Markdown, OcrSettings::default()).unwrap();
    let (page, words) = {
        let mut s = Session::new();
        let id = s.open("photo.pdf", None, job.bytes.clone(), None).unwrap();
        let mut steps = s.ocr_job(id, &[0], job.settings.clone()).unwrap().steps();
        let shot = steps.next_page().unwrap().unwrap_or_else(|p| panic!("{:?}", p.skipped));
        scanned_page(&shot, &r).unwrap()
    };
    assert!(words > 0 && page.height <= LARGEST && page.width < page.height, "{} x {}", page.width, page.height);
    assert!(page.blocks.iter().all(|b| b.rect[2] <= page.width && b.rect[1] >= 0.0 && b.size < page.height / 20.0), "{:?}", page.blocks);
}

/// A digit or two alone in a cell are read again when they came out as letters in a column of
/// numbers; the new reading counts only when the engine is sure of it twice and never of another.
#[test]
fn letters_in_a_column_of_numbers_are_read_again_and_kept_unless_the_engine_is_sure() {
    // Four rows, 20 points each, and something printed in the third one's second cell.
    let mut bars: Vec<[usize; 4]> =
        (0..5).map(|i| [40, 200 + 20 * i, 261, 201 + 20 * i]).chain([40, 150, 260].map(|x| [x, 200, x + 1, 281])).collect();
    bars.push([157, 247, 162, 252]);
    let cells = |quantity: &'static str, name: &'static str| -> Words {
        [("Hàng", "SL"), ("Giấy", "120"), (name, quantity), ("Kẹp", "18")]
            .iter()
            .enumerate()
            .map(|(i, (a, b))| [line(45.0, 205.0 + 20.0 * i as f32, a), line(155.0, 205.0 + 20.0 * i as f32, b)].concat())
            .collect()
    };
    let read = |cell, quantity, name| {
        let (s, id) = document(&bars, "");
        let engine = Fake { pages: vec![Some(cells(quantity, name)), None], cell: Some(cell), calls: AtomicUsize::new(0) };
        let r = Recognizers { primary: Arc::new(engine), secondary: None };
        export(&s, id, OfficeFormat::Markdown, &r).1
    };
    // The page takes call 0, so the cell's readings are the fake's second, third and first.
    let sure = read([("35", 95.0), ("35", 97.0), ("", 0.0)], "oo", "Bút");
    assert!(sure.contains("| Bút | 35 |") && sure.contains("| Hàng | SL |"), "{sure}");
    for doubt in [[("35", 95.0), ("30", 97.0), ("", 0.0)], [("35", 60.0), ("35", 70.0), ("35", 80.0)], [("35", 95.0), ("35", 95.0), ("85", 85.0)]] {
        let kept = read(doubt, "oo", "Bút");
        assert!(kept.contains("| Bút | oo |"), "{kept}");
    }
    let words = read([("35", 95.0), ("35", 97.0), ("35", 97.0)], "60", "oo");
    assert!(words.contains("| oo | 60 |"), "a column of words is left alone: {words}");
}
