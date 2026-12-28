//! NexusOffice: Insert pages from clipboard: the picture or the text on the clipboard becomes
//! pages after the selected ones, made as Insert pages from file makes them.

use crate::PdfCraftApp;
use crate::create_ui::{Clip, png_from_rgba};

impl PdfCraftApp {
    /// What the clipboard holds that can become pages.
    fn clip_for_pages(&self) -> Option<Clip> {
        if self.clipboard_override.is_some() {
            return self.clipboard_override.clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.system_clipboard {
            return crate::create_ui::read_clipboard();
        }
        None
    }

    pub(crate) fn insert_pages_from_clipboard(&mut self) {
        if self.active.is_none() {
            self.notify_tr("Open a document first");
            return;
        }
        let name = tl!("Clipboard");
        let file = match self.clip_for_pages() {
            Some(Clip::Image { width, height, rgba }) => png_from_rgba(width, height, &rgba).map(|png| (format!("{name}.png"), png)),
            Some(Clip::Text(t)) if !t.trim().is_empty() => Ok((format!("{name}.txt"), t.into_bytes())),
            _ => {
                self.notify_tr("The clipboard has no image or text");
                return;
            }
        };
        match file {
            Ok(file) => {
                // Not at a "+" of the page grid whose file dialog was closed.
                if let Some(view) = self.active.and_then(|i| self.views.get_mut(i)) {
                    view.insert_at = None;
                }
                self.insert_files(vec![file]);
            }
            Err(e) => self.notify_error(e),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn app(pages: usize) -> PdfCraftApp {
        let bytes = pdfcraft_engine::Session::new().create_blank(300.0, 400.0, pages).unwrap();
        let mut a = PdfCraftApp::new();
        a.system_clipboard = false;
        a.open_bytes("a.pdf", None, bytes.to_vec()).unwrap();
        a
    }

    fn text_of(a: &PdfCraftApp, page: usize) -> String {
        let doc = a.session.get(a.active_ids().unwrap().1).unwrap();
        doc.text_lines(page).into_iter().map(|l| l.text).collect::<Vec<_>>().join(" ")
    }

    fn count(a: &PdfCraftApp) -> usize {
        a.session.get(a.active_ids().unwrap().1).unwrap().info.pages.len()
    }

    #[test]
    fn text_and_a_picture_become_pages_after_the_selected_one_and_undo_takes_them_out() {
        let mut a = app(3);
        a.views[0].select_pages(&[1]);
        a.clipboard_override = Some(Clip::Text("Nguyễn Thị Ngọc Ánh".into()));
        a.run_command("page.insert_clipboard");
        assert_eq!(count(&a), 4);
        assert!(text_of(&a, 2).contains("Nguyễn Thị Ngọc Ánh"), "{:?}", text_of(&a, 2));
        assert_eq!(a.views[0].target_pages(), [2], "the new page is selected, so the next goes after it");
        a.clipboard_override = Some(Clip::Image { width: 200, height: 100, rgba: vec![255; 200 * 100 * 4] });
        a.run_command("page.insert_clipboard");
        assert_eq!(count(&a), 5);
        let p = &a.session.get(a.active_ids().unwrap().1).unwrap().info.pages[3];
        assert!(p.width > p.height, "a page of the picture's shape");
        a.run_command("edit.undo");
        a.run_command("edit.undo");
        assert_eq!(count(&a), 3);
    }

    #[test]
    fn an_empty_clipboard_changes_nothing_and_says_so() {
        let mut a = app(1);
        for clip in [None, Some(Clip::Text(" \n".into()))] {
            a.clipboard_override = clip;
            a.run_command("page.insert_clipboard");
            assert_eq!(count(&a), 1);
        }
    }
}
