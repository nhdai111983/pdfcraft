//! NexusOffice: Edit text ▸ Format text: any line spacing, and the space before and after the
//! paragraph being edited, measured from the page when it opens and after each change.

use egui::vec2;
use pdfcraft_engine::{BlockStyle, ParagraphSpacing, TextAlign};

use crate::edit_text_ui::{Extras, LineEditor};
use crate::format_text_ui::{boxed, preset_arrow, row};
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
