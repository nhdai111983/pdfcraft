//! NexusOffice: Edit text ▸ Format text: any line spacing, and the space before and after the
//! paragraph being edited, measured from the page when it opens and after each change.

use egui::vec2;
use pdfcraft_engine::lists::{self, ListKind};
use pdfcraft_engine::{BlockStyle, ParagraphSpacing, TextAlign};

use crate::edit_text_ui::{Extras, LineEditor};
use crate::format_text_ui::{Paragraphs, boxed, preset_arrow, row};
use crate::theme::Tokens;

/// The spaces the lists offer, in points; any other can be typed.
const SPACES: [f64; 7] = [0.0, 3.0, 6.0, 12.0, 18.0, 24.0, 36.0];
const MULTIPLES: std::ops::RangeInclusive<f64> = 0.5..=5.0;
/// What a line that wraps gets when nothing was chosen (`pdfcraft_edit`).
const USUAL: f64 = 1.2;
const LIST: f32 = 22.0;

/// The panel's values for a paragraph that stands so on its page.
pub(crate) fn extras(at: &ParagraphSpacing) -> Extras {
    Extras {
        line_spacing: at.lines.filter(|m| MULTIPLES.contains(m)).unwrap_or(0.0),
        space_before: at.before.unwrap_or(0.0),
        space_after: at.after.unwrap_or(0.0),
        ..Default::default()
    }
}

/// The paragraph an editor holds, as it stands on its page now.
pub(crate) fn measure(ed: &mut LineEditor, at: &ParagraphSpacing) {
    let measured = extras(at);
    // A single line has none: what was chosen for it stays.
    let line_spacing = if at.lines.is_some() { measured.line_spacing } else { ed.extras.line_spacing };
    ed.extras = Extras { line_spacing, space_before: measured.space_before, space_after: measured.space_after, ..ed.extras };
    if at.justified && ed.look.align == TextAlign::Left {
        ed.look.align = TextAlign::Justify;
    }
}

/// Completes the `style` of an edit of `ed`'s paragraph: the space around it when it was changed,
/// what stands below it out of the way, and a justified paragraph's rows filled after typing.
pub(crate) fn complete(ed: &LineEditor, was: &Extras, style: &mut BlockStyle, invisible: bool) {
    let changed = |now: f64, was: f64| (now != was).then_some(now);
    style.space_before = changed(ed.extras.space_before, was.space_before);
    style.space_after = changed(ed.extras.space_after, was.space_after);
    let typed = ed.has_unsaved_text();
    // Nothing on the page says that its rows fill the width: each rewrite does.
    if (typed || *style != BlockStyle::default()) && ed.look.align == TextAlign::Justify {
        style.align = Some(TextAlign::Justify);
    }
    // A list's items hang; so do those of one that was, which are to stand at the edge again.
    let list = |text: &str| text.split('\n').any(lists::is_item);
    style.hanging = !invisible && (typed || *style != BlockStyle::default()) && (list(&ed.text) || list(ed.on_page()));
    // Scanned words' own text stays over its picture.
    style.push = !invisible && (typed || *style != BlockStyle::default());
}

/// A number typed whole, one change when it is entered, with a list of common ones.
fn field(ui: &mut egui::Ui, value: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str, presets: &[f64], width: f32, label: &str) {
    boxed(ui, |ui| {
        let number = egui::DragValue::new(value).range(range).speed(0.0).max_decimals(2).suffix(suffix).update_while_editing(false);
        let resp = ui.add_sized([(width - LIST - 2.0).max(30.0), 26.0], crate::nexus_vi::drag(number));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, ui.is_enabled(), label));
        resp.on_hover_text(label);
        if presets.is_empty() {
            return;
        }
        let list = preset_arrow(ui, label);
        egui::Popup::menu(&list).show(|ui| {
            for v in presets {
                if ui.selectable_label(*value == *v, crate::nexus_vi::number(*v, 0..=2)).clicked() {
                    *value = *v;
                    ui.close();
                }
            }
        });
    });
}

/// Beside the line spacing list: any multiple of the font size, `width` wide.
pub(crate) fn line_spacing(ui: &mut egui::Ui, e: &mut Extras, width: f32) {
    let mut multiple = if e.line_spacing > 0.0 { e.line_spacing } else { USUAL };
    let shown = multiple;
    field(ui, &mut multiple, MULTIPLES, " ×", &[], width + LIST, tl!("Line spacing, × font size"));
    if multiple != shown {
        e.line_spacing = multiple;
    }
}

/// The row for the space before and after the paragraph, two columns in the panel's `width`.
pub(crate) fn spaces(ui: &mut egui::Ui, t: &Tokens, e: &mut Extras, width: f32) {
    ui.label(egui::RichText::new(tl!("Paragraph spacing")).small().color(t.text_muted));
    row(ui, |ui| {
        let gap = ui.spacing().item_spacing.x;
        let half = (width - gap) / 2.0;
        let sides = [(tl!("Before"), tl!("Space before"), &mut e.space_before), (tl!("After"), tl!("Space after"), &mut e.space_after)];
        for (short, label, value) in sides {
            ui.allocate_ui_with_layout(vec2(half, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let named = ui.label(egui::RichText::new(short).color(t.text_muted));
                field(ui, value, 0.0..=500.0, " pt", &SPACES, (half - named.rect.width() - 4.0).max(54.0), label);
            });
        }
    });
}

/// Bulleted and numbered list, lit when the chosen paragraphs are one. Returns the one clicked.
pub(crate) fn list_buttons(ui: &mut egui::Ui, p: &Paragraphs) -> Option<ListKind> {
    let which = lists::touched(p.text, &p.wraps, p.selection.as_ref().filter(|s| !s.is_empty()));
    let now = lists::kind_of(p.text, &p.wraps, which);
    let mut clicked = None;
    for (kind, icon, label) in [(ListKind::Bullet, "list", tl!("Bulleted list")), (ListKind::Number, "list-ordered", tl!("Numbered list"))] {
        if crate::icons::button(ui, icon, 30.0, now == Some(kind), label).clicked() {
            clicked = Some(kind);
        }
    }
    clicked
}

/// Makes the paragraphs the selection touches (all, with none) a list of `kind`, or none when they
/// are one already.
pub(crate) fn toggle_list(ed: &mut LineEditor, kind: ListKind) {
    let wraps = ed.wraps();
    let which = lists::touched(&ed.text, &wraps, ed.selection.as_ref().filter(|s| !s.is_empty()));
    let on = lists::kind_of(&ed.text, &wraps, which.clone()) == Some(kind);
    ed.text = lists::set(&ed.text, &wraps, which, (!on).then_some(kind));
    ed.selection = None;
}

/// The page text box `id` went from `before` to its text now: when that was Enter in a list, the
/// next item starts, or an empty one ends the list.
pub(crate) fn entered(ctx: &egui::Context, id: egui::Id, ed: &mut LineEditor, before: &str) {
    if ed.text.len() != before.len() + 1 {
        return;
    }
    let Some(mut state) = egui::TextEdit::load_state(ctx, id) else { return };
    let Some(caret) = state.cursor.char_range().map(|r| usize::from(r.primary.index)) else { return };
    let Some(at) = caret.checked_sub(1).and_then(|c| ed.text.char_indices().nth(c)).filter(|(_, c)| *c == '\n').map(|(at, _)| at) else { return };
    if ed.text.get(..at) != before.get(..at) || ed.text.get(at + 1..) != before.get(at..) {
        return;
    }
    let wraps: Vec<usize> = ed.wraps().into_iter().filter(|w| *w != at).collect();
    let Some((text, caret)) = lists::entered(&ed.text, &wraps, at) else { return };
    let to = egui::text::CCursor::new(text.get(..caret).unwrap_or(&text).chars().count());
    ed.text = text;
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(to)));
    egui::TextEdit::store_state(ctx, id, state);
}

/// What is said when typing made a paragraph cover what is below it.
pub(crate) fn covers_message(page: usize) -> String {
    crate::i18n::fmt(
        tl!("The text on page {page} now covers what stands below it or runs off the page. Undo, shorten it or make it smaller."),
        &[("page", &page.saturating_add(1).to_string())],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two paragraphs of a letter, the first of two lines.
    fn app() -> crate::PdfCraftApp {
        let mut app = crate::PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let text = format!("{}\n\nThe second paragraph.", "Some words that make a line and then another one below it. ".repeat(3).trim());
        let bytes = app.session.create_from_text("Letter", &text).unwrap();
        app.open_bytes("letter.pdf", None, bytes.as_ref().clone()).unwrap();
        app
    }

    fn open(app: &mut crate::PdfCraftApp) -> LineEditor {
        let doc = app.session.get(app.views[0].id).unwrap();
        let blocks = doc.text_blocks(0);
        assert!(blocks.len() == 2 && blocks[0].rows.len() > 1, "{blocks:?}");
        LineEditor::on(doc, 0, 0).unwrap()
    }

    #[test]
    fn a_space_set_in_the_panel_moves_the_page_in_one_step_and_reads_back() {
        let mut app = app();
        let mut ed = open(&mut app);
        let top =
            |app: &crate::PdfCraftApp| app.session.get(app.views[0].id).unwrap().text_blocks(0).iter().map(|b| b.rect[3]).fold(f64::MAX, f64::min);
        let was = (top(&app), ed.extras.space_after);
        ed.extras.space_after += 18.0;
        app.apply_line_format(0, ed, None);
        assert!((was.0 - top(&app) - 18.0).abs() < 0.5, "the paragraph below moves: {} from {}", top(&app), was.0);
        let ed = app.views[0].line_editor.clone().expect("the paragraph stays open");
        assert!((ed.extras.space_after - was.1 - 18.0).abs() < 0.2, "{:?}", ed.extras);
        assert!(!ed.has_changes(), "what the page has is where the next change starts");
        assert!(app.session.undo(app.views[0].id).is_ok());
        assert!((top(&app) - was.0).abs() < 0.01, "one Undo");
    }

    #[test]
    fn a_list_is_put_on_the_page_hangs_and_stays_one_paragraph() {
        let mut app = app();
        let mut ed = open(&mut app);
        toggle_list(&mut ed, ListKind::Number);
        app.apply_line_format(0, ed, None);
        let doc = app.session.get(app.views[0].id).unwrap();
        let (blocks, lines) = (doc.text_blocks(0), doc.text_lines(0));
        assert!(blocks[0].text.starts_with("1. Some words"), "{blocks:?}");
        let left = |row: usize| lines[blocks[0].rows[row][0]].rect[0];
        assert!(left(1) > left(0) + 5.0, "the rows it wraps onto start under its text: {} and {}", left(0), left(1));
        // Another item, as Enter and typing make it, and the numbers taken off again.
        let mut ed = app.views[0].line_editor.clone().unwrap();
        ed.text.push_str("\n2. The next one.");
        app.apply_line_format(0, ed, None);
        let mut ed = app.views[0].line_editor.clone().unwrap();
        assert!(ed.text.contains("\n2. The next one."), "one paragraph, open with both items: {:?}", ed.text);
        toggle_list(&mut ed, ListKind::Number);
        app.apply_line_format(0, ed, None);
        let doc = app.session.get(app.views[0].id).unwrap();
        let (blocks, lines) = (doc.text_blocks(0), doc.text_lines(0));
        assert!(!blocks[0].text.contains("1. ") && blocks[0].text.contains("The next one."), "{blocks:?}");
        let lefts: Vec<f64> = blocks[0].rows.iter().map(|r| lines[r[0]].rect[0]).collect();
        assert!(lefts.iter().all(|x| (x - lefts[0]).abs() < 0.5), "back at the edge: {lefts:?}");
    }

    #[test]
    fn a_justified_paragraph_stays_so_at_another_line_spacing() {
        let mut app = app();
        let mut ed = open(&mut app);
        ed.look.align = TextAlign::Justify;
        app.apply_line_format(0, ed, None);
        let mut ed = app.views[0].line_editor.clone().unwrap();
        assert_eq!(ed.look.align, TextAlign::Justify);
        ed.extras.line_spacing = 2.0;
        app.apply_line_format(0, ed, None);
        let doc = app.session.get(app.views[0].id).unwrap();
        let (blocks, lines) = (doc.text_blocks(0), doc.text_lines(0));
        let right = |row: &Vec<usize>| row.iter().map(|i| lines[*i].rect[2]).fold(f64::MIN, f64::max);
        let (_, filled) = blocks[0].rows.split_last().unwrap();
        assert!(filled.iter().all(|r| (right(r) - blocks[0].rect[2]).abs() < 1.5), "{:?}", blocks[0].rows.iter().map(right).collect::<Vec<_>>());
        assert_eq!(app.views[0].line_editor.as_ref().unwrap().extras.line_spacing, 2.0);
    }
}
