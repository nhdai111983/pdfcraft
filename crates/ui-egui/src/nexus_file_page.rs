//! NexusOffice: the pieces of the File page, one look in every Nexus app: the side column's rows,
//! a page's title, the heading above a group of tiles, and the tiles themselves, whose picture is
//! the first page of the template and is drawn away from the frame that asks for it.
//!
//! Everything here takes its colours and fonts from [`Look`], so each app keeps its own theme. This
//! file is the same, byte for byte, in the forks that use it.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, ColorImage, Context, FontId, Id, Layout, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo,
    pos2, vec2,
};

/// The side column.
pub const NAV_W: f32 = 200.0;
/// A row of the side column.
pub const ROW_H: f32 = 34.0;
/// The margins of a page: left (and right), top.
pub const PAGE_X: f32 = 40.0;
pub const PAGE_TOP: f32 = 28.0;
/// Space between two tiles, and the height of a tile's name.
pub const GAP: f32 = 18.0;
pub const NAME_H: f32 = 24.0;

/// An app's colours and fonts for its File page.
#[derive(Clone, Debug)]
pub struct Look {
    pub text: Color32,
    /// Text of a row that can't be used now.
    pub off: Color32,
    /// The open page's row, its text and its bar.
    pub selected: Color32,
    pub selected_text: Color32,
    pub bar: Color32,
    pub hover: Color32,
    /// The line between groups of rows, and around a tile.
    pub line: Color32,
    pub link: Color32,
    /// The app's regular and bold faces; the sizes are this file's.
    pub regular: fn(f32) -> FontId,
    pub bold: fn(f32) -> FontId,
    /// The interface runs from right to left.
    pub rtl: bool,
}

/// A row of the side column.
pub struct Row<'a> {
    pub label: &'a str,
    pub selected: bool,
    pub enabled: bool,
}

/// Draws a row of the side column; `icon` draws its picture in the square it is given.
pub fn nav_row(ui: &mut Ui, look: &Look, row: &Row, icon: impl FnOnce(&Ui, Rect, Color32)) -> Response {
    let sense = if row.enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(NAV_W), ROW_H), sense);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, row.enabled, row.selected, row.label));
    if resp.gained_focus() {
        resp.scroll_to_me(None);
    }
    let shape = rect.shrink2(vec2(8.0, 1.0));
    if row.selected {
        ui.painter().rect_filled(shape, 6.0, look.selected);
        let x = if look.rtl { shape.right() - 3.0 } else { shape.left() };
        ui.painter().rect_filled(Rect::from_min_size(pos2(x, shape.top() + 7.0), vec2(3.0, shape.height() - 14.0)), 1.5, look.bar);
    } else if row.enabled && resp.hovered() {
        ui.painter().rect_filled(shape, 6.0, look.hover);
    }
    focus_ring(ui.painter(), look, shape, &resp);
    let ink = match (row.enabled, row.selected) {
        (false, _) => look.off,
        (true, true) => look.selected_text,
        (true, false) => look.text,
    };
    let at = |x: f32| if look.rtl { rect.right() - x } else { rect.left() + x };
    icon(ui, Rect::from_center_size(pos2(at(30.0), rect.center().y), vec2(16.0, 16.0)), ink);
    let font = if row.selected { (look.bold)(13.5) } else { (look.regular)(13.5) };
    let room = rect.width() - 50.0 - 12.0;
    let name = one_line(ui.painter(), row.label, font, ink, room);
    let x = if look.rtl { at(50.0) - name.size().x } else { at(50.0) };
    ui.painter().galley(pos2(x, rect.center().y - name.size().y / 2.0), name, ink);
    resp
}

/// The row that goes back to the document, at the top of the side column.
pub fn back_row(ui: &mut Ui, look: &Look, label: &str) -> Response {
    let row = Row { label, selected: false, enabled: true };
    let rtl = look.rtl;
    nav_row(ui, look, &row, move |ui, r, ink| {
        let c = r.center();
        let dx = if rtl { -2.5 } else { 2.5 };
        let line = vec![pos2(c.x + dx, c.y - 5.0), pos2(c.x - dx, c.y), pos2(c.x + dx, c.y + 5.0)];
        ui.painter().add(egui::Shape::line(line, Stroke::new(1.6, ink)));
    })
}

/// The line between two groups of rows.
pub fn nav_line(ui: &mut Ui, look: &Look) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(NAV_W), 13.0), Sense::hover());
    ui.painter().hline((rect.left() + 20.0)..=(rect.right() - 20.0), rect.center().y, Stroke::new(1.0, look.line));
}

/// A page's name, at the top of the page.
pub fn title(ui: &mut Ui, look: &Look, text: &str) {
    ui.label(egui::RichText::new(text).font((look.bold)(24.0)).color(look.text));
    ui.add_space(16.0);
}

/// The heading of a group; with a `link`, that stands at the far end of the row. True when the link
/// was used.
pub fn section(ui: &mut Ui, look: &Look, text: &str, link: Option<&str>) -> bool {
    let mut used = false;
    let width = ui.available_width();
    let far = if look.rtl { Layout::left_to_right(Align::Center) } else { Layout::right_to_left(Align::Center) };
    let near = if look.rtl { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    ui.allocate_ui_with_layout(vec2(width, 24.0), near, |ui| {
        ui.label(egui::RichText::new(text).font((look.bold)(16.0)).color(look.text));
        if let Some(link) = link {
            ui.with_layout(far, |ui| {
                let label = egui::Label::new(egui::RichText::new(link).font((look.regular)(13.0)).color(look.link));
                let resp = ui.add(label.sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, link));
                focus_ring(ui.painter(), look, resp.rect.expand2(vec2(4.0, 2.0)), &resp);
                used = resp.clicked();
            });
        }
    });
    ui.add_space(8.0);
    used
}

/// How many tiles `width` wide fit in one row of `room`, at least one.
pub fn in_a_row(room: f32, width: f32) -> usize {
    let n = ((room + GAP) / (width + GAP)).floor();
    if n.is_finite() && n > 1.0 { n as usize } else { 1 }
}

/// A tile: a picture `size` big, or the plain `paper` until there is one, over the name in one line.
pub fn tile(ui: &mut Ui, look: &Look, size: egui::Vec2, name: &str, paper: Color32, picture: Option<&TextureHandle>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size + vec2(0.0, NAME_H), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if resp.gained_focus() {
        resp.scroll_to_me(None);
    }
    let sheet = Rect::from_min_size(rect.min, size);
    let p = ui.painter();
    p.rect_filled(sheet, 4.0, paper);
    if let Some(picture) = picture {
        // As wide as the tile, from the top: a taller page is cut at the foot, a shorter one leaves paper.
        let [w, h] = picture.size().map(|n| n as f32);
        let inside = sheet.shrink(1.0);
        let shown = (inside.width() * h / w.max(1.0)).min(inside.height());
        let used = (shown * w / (inside.width() * h).max(1.0)).min(1.0);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, used));
        p.image(picture.id(), Rect::from_min_size(inside.min, vec2(inside.width(), shown)), uv, Color32::WHITE);
    }
    let active = resp.hovered() || resp.has_focus();
    let edge = if active { Stroke::new(2.0, look.bar) } else { Stroke::new(1.0, look.line) };
    p.rect_stroke(sheet, 4.0, edge, StrokeKind::Inside);
    let name = one_line(p, name, (look.regular)(12.5), look.text, rect.width());
    let cut = name.elided;
    let x = if look.rtl { rect.right() - name.size().x } else { rect.left() };
    let whole = name.text().to_owned();
    p.galley(pos2(x, sheet.bottom() + 6.0), name, look.text);
    if cut { resp.on_hover_text(whole) } else { resp }
}

fn one_line(p: &Painter, text: &str, font: FontId, color: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    p.layout_job(job)
}

fn focus_ring(p: &Painter, look: &Look, rect: Rect, resp: &Response) {
    if resp.has_focus() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.5, look.bar), StrokeKind::Inside);
    }
}

/// Makes a tile's picture. It runs on a thread of its own (in the browser, which has none, between
/// two frames), so it takes everything it needs with it.
pub type Make = Box<dyn FnOnce() -> Option<ColorImage> + Send>;

/// The pictures of the tiles, made one at a time, the first time each is seen.
#[derive(Clone, Default)]
struct Pictures(Arc<Mutex<Work>>);

#[derive(Default)]
struct Work {
    /// `None` when it is still to come, or can't be made.
    shown: HashMap<String, Option<TextureHandle>>,
    waiting: VecDeque<(String, Make)>,
    busy: bool,
}

/// The picture `key`, once it is ready; the first call starts `make`.
pub fn picture(ctx: &Context, key: &str, make: impl FnOnce() -> Make) -> Option<TextureHandle> {
    let all = ctx.data_mut(|d| d.get_temp_mut_or_default::<Pictures>(Id::unique("nexus_file_page.pictures")).clone());
    let mut work = all.0.lock().unwrap_or_else(PoisonError::into_inner);
    let known = work.shown.get(key).cloned();
    if known.is_none() {
        work.shown.insert(key.to_owned(), None);
        work.waiting.push_back((key.to_owned(), make()));
    }
    #[cfg(target_arch = "wasm32")]
    {
        let wait = !work.waiting.is_empty();
        drop(work);
        if wait {
            all.step(ctx);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let start = !work.waiting.is_empty() && !std::mem::replace(&mut work.busy, true);
        drop(work);
        if start {
            all.run(ctx.clone());
        }
    }
    known.flatten()
}

impl Pictures {
    /// Makes one waiting picture; false when none is left.
    fn next(&self, ctx: &Context) -> bool {
        let Some((key, make)) = ({
            let mut work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            work.waiting.pop_front()
        }) else {
            return false;
        };
        let made = make().filter(|i| i.width() > 0 && i.height() > 0);
        let picture = made.map(|image| ctx.load_texture(&key, image, egui::TextureOptions::LINEAR));
        self.0.lock().unwrap_or_else(PoisonError::into_inner).shown.insert(key, picture);
        ctx.request_repaint();
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn run(self, ctx: Context) {
        let work = self.0.clone();
        let started = std::thread::Builder::new().name("nexus-file-page".into()).spawn(move || {
            // Whatever ends the thread, the next tile that asks starts another.
            struct Done(Arc<Mutex<Work>>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.lock().unwrap_or_else(PoisonError::into_inner).busy = false;
                }
            }
            let _done = Done(self.0.clone());
            while self.next(&ctx) {}
        });
        if started.is_err() {
            work.lock().unwrap_or_else(PoisonError::into_inner).busy = false;
        }
    }

    /// The browser has no threads: one picture a frame, so the page stays usable while they come.
    #[cfg(target_arch = "wasm32")]
    fn step(&self, ctx: &Context) {
        let last = Id::unique("nexus_file_page.last_pass");
        let pass = ctx.cumulative_pass_nr();
        if ctx.data(|d| d.get_temp::<u64>(last)) != Some(pass) {
            ctx.data_mut(|d| d.insert_temp(last, pass));
            self.next(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        let c = Color32::from_gray;
        Look {
            text: c(20),
            off: c(160),
            selected: c(220),
            selected_text: c(10),
            bar: Color32::RED,
            hover: c(230),
            line: c(200),
            link: Color32::BLUE,
            regular: FontId::proportional,
            bold: FontId::proportional,
            rtl: false,
        }
    }

    #[test]
    fn a_row_holds_the_tiles_that_fit_and_never_none() {
        for room in [0.0, 100.0, 500.0, 733.0, 1086.0, 1640.0] {
            let n = in_a_row(room, 150.0);
            let wide = |n: usize| n as f32 * 150.0 + (n as f32 - 1.0) * GAP;
            assert!(n == 1 || wide(n) <= room, "{n} tiles in {room}");
            assert!(wide(n + 1) > room, "one more than {n} fits in {room}");
        }
        assert_eq!(in_a_row(f32::NAN, 150.0), 1);
    }

    /// A tile is there before its picture, which comes once and is kept; one that can't be made
    /// isn't tried again.
    #[test]
    fn a_picture_comes_later_and_only_once() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let made = Arc::new(AtomicUsize::new(0));
        let count = made.clone();
        let mut h = egui_kittest::Harness::new_ui_state(
            move |ui, seen: &mut Vec<[bool; 2]>| {
                let ask = |key: &str, ok: bool| {
                    let count = count.clone();
                    picture(ui.ctx(), key, move || {
                        Box::new(move || {
                            count.fetch_add(1, Ordering::SeqCst);
                            ok.then(|| ColorImage::filled([4, 4], Color32::RED))
                        })
                    })
                };
                let got = [ask("good", true), ask("bad", false)];
                seen.push([got[0].is_some(), got[1].is_some()]);
                tile(ui, &look(), vec2(150.0, 100.0), "A name far too long for one line of this tile", Color32::WHITE, got[0].as_ref());
            },
            Vec::new(),
        );
        for _ in 0..500 {
            h.step();
            if h.state().last() == Some(&[true, false]) && made.load(Ordering::SeqCst) == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        h.run_steps(3);
        assert_eq!(h.state().first(), Some(&[false, false]), "the first frame doesn't wait");
        assert_eq!(h.state().last(), Some(&[true, false]));
        assert_eq!(made.load(Ordering::SeqCst), 2);
    }
}
