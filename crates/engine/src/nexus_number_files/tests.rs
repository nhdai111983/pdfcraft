use super::*;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("nexus-number-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("out")).unwrap();
        Dir(dir)
    }

    /// A file of `n` pages.
    fn pdf(&self, name: &str, n: usize) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = vec!["page"; n].join("\u{c}");
        std::fs::write(&path, Session::new().create_from_text("t", &text).unwrap().as_ref()).unwrap();
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The text of each page of a file, and where the text `find` starts on the first as a fraction of
/// its width and height.
fn texts(path: &Path, find: &str) -> (Vec<String>, Option<(f32, f32)>) {
    use pdfcraft_render::{PageRenderer, RenderConfig, RenderRequest, RequestKind};
    let bytes = Arc::new(std::fs::read(path).unwrap());
    let info = inspect(bytes.clone(), None).unwrap();
    let mut renderer = PageRenderer::new(bytes, RenderConfig::default());
    let mut at = None;
    let texts = (0..info.pages.len()).map(|page| {
        let text = renderer.render(RenderRequest { page, kind: RequestKind::Text, tile: None, scale: 1.0, tag: 0, preview: false }).text.unwrap();
        if let Some(range) = text.find(find).first() {
            let [x0, y0, ..] = text.glyphs[range.start].rect;
            at.get_or_insert((x0 / info.pages[page].width, y0 / info.pages[page].height));
        }
        text.text_of(0..text.glyphs.len())
    });
    (texts.collect(), at)
}

fn listed(paths: &[PathBuf], start: u64) -> Vec<(PathBuf, Span)> {
    let counts: Vec<_> = paths.iter().map(|p| pages(p).ok()).collect();
    paths.iter().cloned().zip(spans(start, &counts)).filter_map(|(p, s)| Some((p, s?))).collect()
}

#[test]
fn the_numbers_run_on_from_file_to_file() {
    let dir = Dir::new("run-on");
    let files = [dir.pdf("b.pdf", 2), dir.pdf("a.pdf", 3), dir.pdf("c.pdf", 1)];
    let before: Vec<_> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    let numbering = Numbering { prefix: "HĐ-".into(), suffix: "/Đ".into(), start: 98, digits: 4, place: 5, ..Default::default() };
    assert_eq!(numbering.problem(), None);
    let plan = listed(&files, numbering.start);
    assert_eq!(plan.iter().map(|(_, s)| (s.first, s.last)).collect::<Vec<_>>(), [(98, 99), (100, 102), (103, 103)]);
    let mut out = Vec::new();
    assert!(run(&plan, &numbering, &dir.0.join("out"), &AtomicBool::new(false), &mut |i, r| out.push((i, r.unwrap()))));
    let mut said = Vec::new();
    for ((_, path), (_, span)) in out.iter().zip(&plan) {
        let (pages, at) = texts(path, &numbering.text(span.first));
        said.extend(pages);
        let (x, y) = at.expect("the number the list shows is on the first page");
        assert!(x > 0.5 && y > 0.9, "bottom right: {x} {y}");
    }
    for (text, n) in said.iter().zip(98..) {
        assert!(text.contains(&numbering.text(n)), "{n}: {text}");
    }
    assert_eq!(said.len(), 6);
    let after: Vec<_> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    assert!(before == after, "the files read are left as they were");
}

/// Whatever is typed is what is written, also what the numbers' own notation is made of.
#[test]
fn a_prefix_can_have_any_character() {
    let dir = Dir::new("odd");
    let files = [dir.pdf("a.pdf", 1)];
    for odd in ["HS#", "<<1>>", "100%23 #", "a>>b<<", "%"] {
        let numbering = Numbering { prefix: odd.into(), suffix: odd.into(), digits: 3, ..Default::default() };
        assert_eq!(numbering.problem(), None, "{odd}");
        let mut out = Vec::new();
        run(&listed(&files, 5), &numbering, &dir.0.join("out"), &AtomicBool::new(false), &mut |_, r| out.push(r.unwrap()));
        let want = format!("{odd}005{odd}");
        assert!(texts(&out[0], &want).1.is_some(), "{want}: {:?}", texts(&out[0], &want).0);
    }
}

#[test]
fn nothing_that_exists_is_replaced() {
    let dir = Dir::new("keep");
    let files = [dir.pdf("x.pdf", 1), dir.pdf("sub/x.pdf", 1)];
    let original = std::fs::read(&files[0]).unwrap();
    // Into the folder of the first file itself.
    let mut out = Vec::new();
    run(&listed(&files, 1), &Numbering::default(), &dir.0, &AtomicBool::new(false), &mut |_, r| out.push(r.unwrap()));
    assert_eq!(out, [dir.0.join("x (2).pdf"), dir.0.join("x (3).pdf")]);
    assert_eq!(std::fs::read(&files[0]).unwrap(), original);
}

#[test]
fn a_file_that_cannot_be_done_is_said_and_the_others_keep_their_numbers() {
    let dir = Dir::new("faults");
    let junk = dir.0.join("junk.pdf");
    std::fs::write(&junk, "junk").unwrap();
    assert!(matches!(pages(&junk), Err(Fault::Damaged(_))));
    assert!(matches!(pages(&dir.0.join("none.pdf")), Err(Fault::Unreadable(_))));
    assert_eq!(spans(5, &[Some(2), None, Some(1)]), [Some(Span { first: 5, last: 6 }), None, Some(Span { first: 7, last: 7 })]);
    assert_eq!(spans(u64::MAX, &[Some(2), Some(1)]), [None, None], "past the largest number");

    let files = [dir.pdf("a.pdf", 1), dir.pdf("b.pdf", 2), dir.pdf("c.pdf", 1)];
    let plan = listed(&files, 1);
    // Another version of the file came after the numbers were shown.
    dir.pdf("b.pdf", 3);
    let mut out = Vec::new();
    let all = run(&plan, &Numbering::default(), &dir.0.join("out"), &AtomicBool::new(false), &mut |_, r| out.push(r));
    assert!(all && out[0].is_ok() && out[1] == Err(Fault::Changed), "{out:?}");
    assert!(texts(out[2].as_ref().unwrap(), "000004").1.is_some());

    let gone = run(&plan[..1], &Numbering::default(), &dir.0.join("no-such-folder"), &AtomicBool::new(false), &mut |_, r| out.push(r));
    assert!(gone && matches!(out.last(), Some(Err(Fault::Unwritable(_)))));
}

#[test]
fn a_cancelled_run_keeps_what_is_done() {
    let dir = Dir::new("cancel");
    let files = [dir.pdf("a.pdf", 1), dir.pdf("b.pdf", 1)];
    let cancel = AtomicBool::new(false);
    let mut done = 0;
    let all = run(&listed(&files, 1), &Numbering::default(), &dir.0.join("out"), &cancel, &mut |_, _| {
        done += 1;
        cancel.store(true, Ordering::Relaxed);
    });
    assert_eq!((all, done, std::fs::read_dir(dir.0.join("out")).unwrap().count()), (false, 1, 1));
}

#[test]
fn settings_that_would_not_be_written_as_shown_are_refused() {
    let with = |prefix: &str| Numbering { prefix: prefix.into(), ..Default::default() }.problem();
    assert_eq!(with("a\nb"), Some(Unusable::ControlCharacter));
    assert_eq!(with(&"a".repeat(MAX_AFFIX + 1)), Some(Unusable::TooLong));
    assert_eq!(with("\u{10FFFD}"), Some(Unusable::Undrawable('\u{10FFFD}')));
    assert_eq!(with("Hồ sơ số "), None);
}
