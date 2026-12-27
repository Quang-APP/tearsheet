//! Drawing from many pictures, each for a set time: the picture, a ring that empties, and nothing else.
use super::{icons, motion, theme::*, widgets::*};
use crate::{app::{App, FULL, Win}, board, i18n::tr, studio::Pace};
use egui::{Align2, Id, Key as K, Order, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::{hash::{BuildHasher, RandomState}, time::Instant};

pub struct Round { from: Vec<String>, list: Vec<(String, bool)>, at: usize, left: f32, pace: Pace, stopped: bool, over: bool, tick: Instant, came: Instant, before: Option<(String, bool)>, drawn: Vec<String>, spent: f32, flip: bool, grey: bool, grid: u8, start: Instant }
impl Round {
    pub fn new(from: Vec<String>, pace: Pace) -> Self {
        let mut pool = from.clone();
        let mut seed = RandomState::new().hash_one(Instant::now()) | 1;
        let mut dice = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n.max(1) as u64) as usize };
        // Only as many are drawn from the hat as are needed.
        let n = if pace.count == 0 { pool.len() } else { pool.len().min(pace.count as usize) };
        for i in 0..n { let j = i + dice(pool.len() - i); pool.swap(i, j); }
        let list = pool.into_iter().take(n).map(|i| (i, pace.turn && dice(2) == 1)).collect();
        let now = Instant::now();
        Self { from, list, at: 0, left: pace.secs as f32, pace, stopped: false, over: false, tick: now, came: now, before: None, drawn: vec![], spent: 0.0, flip: false, grey: pace.grey, grid: 0, start: now }
    }
    fn go(&mut self, by: i32) {
        let was = self.list[self.at].clone();
        // Counted once it was looked at for a while.
        if (self.pace.secs as f32 - self.left) > (self.pace.secs as f32 * 0.25).min(15.0) && !self.drawn.contains(&was.0) { self.drawn.push(was.0.clone()); }
        let to = self.at as i32 + by;
        if to >= self.list.len() as i32 { self.over = true; self.came = Instant::now(); return; }
        if to < 0 { return; }
        self.before = Some((was.0, was.1 != self.flip));
        self.at = to as usize;
        self.left = self.pace.secs as f32;
        self.flip = false;
        self.came = Instant::now();
    }
}
pub fn time(s: f32) -> String { let s = s.max(0.0).ceil() as u32; format!("{}:{:02}", s / 60, s % 60) }

/// What is set before it begins. True when it should.
pub fn setup(ui: &mut Ui, p: &mut Pace, from: &str, many: usize) -> bool {
    ui.spacing_mut().item_spacing.y = 8.0;
    title(ui, tr("Timed practice"));
    note(ui, &format!("{from}: {many}"));
    ui.label(egui::RichText::new(tr("Time for each picture")).font(font(12.5)));
    pick(ui, &mut p.secs, &[(30, "30 s"), (60, "1 min"), (120, "2 min"), (300, "5 min"), (600, "10 min")], ui.available_width());
    ui.label(egui::RichText::new(tr("Pictures")).font(font(12.5)));
    pick(ui, &mut p.count, &[(5, "5"), (10, "10"), (20, "20"), (40, "40"), (0, tr("All"))], ui.available_width());
    toggle(ui, &mut p.grey, tr("Black and white"));
    toggle(ui, &mut p.turn, tr("Flip some of them"));
    ui.add_enabled_ui(many > 0, |ui| button_w(ui, Some(icons::PLAY), tr("Start"), true, Some(ui.available_width())).clicked()).inner
}

pub fn show(a: &mut App, ctx: &egui::Context, full: Rect, win: &mut Win) {
    let t = theme();
    let Some(mut d) = a.round.take() else { return };
    let mut keep = true;
    let now = Instant::now();
    let dt = now.duration_since(d.tick).as_secs_f32();
    d.tick = now;
    // After a long gap the window was hidden or the computer asleep: that time doesn't count.
    if !d.stopped && !d.over && dt < 3.0 { d.left -= dt; d.spent += dt; if d.left <= 0.0 { d.go(1); } }
    let hit = |k| ctx.input(|i| i.key_pressed(k));
    let calm = motion::calm();
    let since = |i: Instant, s: f32| if calm { 1.0 } else { motion::soft(i.elapsed().as_secs_f32() / s) };
    egui::Area::new(Id::unique("practice")).order(Order::Middle).fixed_pos(full.min).show(ctx, |ui| {
        // The title bar is covered, so the window moves by whatever is empty.
        if ui.allocate_rect(full, Sense::click_and_drag()).drag_started() { win.drag = true; }
        let p = ui.painter().clone();
        let k0 = since(d.start, 0.3);
        p.rect_filled(full, 0.0, t.table.gamma_multiply(k0));
        if k0 < 1.0 { ctx.request_repaint(); }
        if d.over { keep = over(a, ui, full, &mut d); return; }
        let room = Rect::from_min_max(full.min + vec2(28.0, 28.0), full.max - vec2(28.0, 84.0));
        let place = |a: &App, id: &str| -> Option<Rect> { let i = a.shelf.get(id)?; let s = vec2(i.w as f32, i.h as f32); Some(Rect::from_center_size(room.center(), s * (room.width() / s.x).min(room.height() / s.y).min(2.5))) };
        let uv = |f: bool| if f { Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)) } else { FULL };
        let k = since(d.came, 0.4) * k0;
        if k < 1.0 { ctx.request_repaint(); if let Some((id, f)) = d.before.clone() && let Some(r) = place(a, &id) { a.paint(&p, &id, r.translate(vec2(-36.0 * k, 0.0)), uv(f), 5.0, (1.0 - k * 1.6).max(0.0), d.grey, 1.0); } } else { d.before = None; }
        let (id, f) = d.list[d.at].clone();
        if let Some(r) = place(a, &id) {
            let r = r.translate(vec2(36.0 * (1.0 - k), 0.0));
            a.paint(&p, &id, r, uv(f != d.flip), 5.0, k, d.grey, 1.0);
            if d.grid > 0 && k >= 1.0 { super::viewer::lines(&p, r, d.grid); }
        } else { p.text(room.center(), Align2::CENTER_CENTER, tr("The file is gone or can't be read"), font(14.0), t.dim); }
        // The next one is made ready out of sight.
        if let Some((n, _)) = d.list.get(d.at + 1).cloned() && let Some(r) = place(a, &n) { a.paint(&p.with_clip_rect(Rect::NOTHING), &n, r, FULL, 0.0, 1.0, d.grey, 1.0); }
        // The ring. In the last seconds it grows a little, to be noticed from the corner of the eye.
        let y = full.bottom() - 42.0;
        let c = pos2(full.center().x, y);
        let u = (d.left / d.pace.secs as f32).clamp(0.0, 1.0);
        let near = motion::ease(ctx, Id::unique("near"), d.left < 5.5 && !d.stopped, 0.4);
        let (rad, w) = (23.0 + 2.0 * near, 3.0 + 1.5 * near);
        p.circle_stroke(c, rad, Stroke::new(w, t.raised));
        let n = (u * 96.0).ceil() as usize;
        if n > 0 { let q = (0..=n).map(|i| { let g = -std::f32::consts::FRAC_PI_2 - std::f32::consts::TAU * u * i as f32 / n as f32; c + rad * Vec2::angled(g) }).collect(); p.add(Shape::line(q, Stroke::new(w, if d.stopped { t.dim } else { t.on }))); }
        p.text(c, Align2::CENTER_CENTER, time(d.left), bold(12.5), if d.stopped { t.dim } else { t.text });
        // Three times a second is plenty for a ring; the rest of the time nothing is drawn.
        if !d.stopped { ctx.request_repaint_after(std::time::Duration::from_secs_f32((d.pace.secs as f32 / 400.0).clamp(0.05, 0.33))); }
        let side = |ui: &mut Ui, x: f32, i, on, tip: &str, name: &'static str| tool(&mut ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(Rect::from_center_size(pos2(x, y), Vec2::splat(36.0)))), i, on, 36.0, tip).clicked();
        let x = c.x;
        if side(ui, x - 58.0, icons::LEFT, false, &format!("{}\n←", tr("Before")), "back") || hit(K::ArrowLeft) { d.go(-1); }
        if side(ui, x + 58.0, icons::RIGHT, false, &format!("{}\n→", tr("Next")), "next") || hit(K::ArrowRight) { d.go(1); }
        if side(ui, x + 100.0, if d.stopped { icons::PLAY } else { icons::PAUSE }, d.stopped, &format!("{}\n{}", if d.stopped { tr("Go on") } else { tr("Pause") }, tr("Space")), "stop") || hit(K::Space) { d.stopped = !d.stopped; }
        let r = full.right();
        if side(ui, r - 46.0, icons::X, false, &format!("{}\nEsc", tr("Finish")), "end") || hit(K::Escape) { d.go(0); d.over = true; d.came = Instant::now(); }
        if side(ui, r - 98.0, icons::GRID, d.grid > 0, &format!("{}\nD", tr("Grid: thirds, quarters, eighths")), "grid") || hit(K::D) { d.grid = (d.grid + 1) % 4; }
        if side(ui, r - 138.0, icons::CREASES, d.grey, &format!("{}\nG", tr("Black and white, to see light and dark")), "grey") || hit(K::G) { d.grey = !d.grey; }
        if side(ui, r - 178.0, icons::MIRROR, d.flip, &format!("{}\nF", tr("Flip")), "flip") || hit(K::F) { d.flip = !d.flip; }
        p.text(pos2(full.left() + 28.0, y), Align2::LEFT_CENTER, format!("{} / {}", d.at + 1, d.list.len()), bold(14.0), t.dim);
        if d.over && d.drawn.is_empty() { keep = false; }
    });
    if keep { a.round = Some(d); }
}

/// The end: what was drawn, and whether there will be another round.
fn over(a: &mut App, ui: &mut Ui, full: Rect, d: &mut Round) -> bool {
    let t = theme();
    let ctx = ui.ctx().clone();
    let k = if motion::calm() { 1.0 } else { motion::soft(d.came.elapsed().as_secs_f32() / 0.45) };
    if k < 1.0 { ctx.request_repaint(); }
    let p = ui.painter().clone();
    let w = (full.width() - 120.0).min(760.0);
    let some: Vec<String> = d.drawn.iter().take(24).cloned().collect();
    let shape: Vec<f32> = some.iter().map(|i| a.shelf.get(i).map_or(1.0, |i| i.w as f32 / i.h.max(1) as f32)).collect();
    let mut tall = 130.0;
    let (mut rows, mut h) = board::justify(&shape, w, tall, 8.0);
    while h > full.height() - 260.0 && tall > 40.0 { tall *= 0.85; (rows, h) = board::justify(&shape, w, tall, 8.0); }
    // A last row that isn't full stands in the middle.
    let wide = rows.iter().map(|r| r[0] + r[2]).fold(0.0, f32::max);
    let top = full.center().y - (h + 170.0) / 2.0;
    p.text(pos2(full.center().x, top), Align2::CENTER_TOP, tr("Round finished"), bold(24.0), t.text.gamma_multiply(k));
    let mins = (d.spent / 60.0).round().max(1.0) as u32;
    p.text(pos2(full.center().x, top + 38.0), Align2::CENTER_TOP, format!("{} {}  ·  {mins} {}", d.drawn.len(), if d.drawn.len() == 1 { tr("picture") } else { tr("pictures") }, if mins == 1 { tr("minute") } else { tr("minutes") }), font(14.0), t.dim.gamma_multiply(k));
    let o = pos2(full.center().x - wide / 2.0, top + 78.0);
    for (n, (id, r)) in some.iter().zip(&rows).enumerate() {
        let e = if motion::calm() { 1.0 } else { motion::soft((d.came.elapsed().as_secs_f32() - n as f32 * 0.03) / 0.4) };
        if e < 1.0 { ctx.request_repaint(); }
        a.paint(&p, id, Rect::from_min_size(o + vec2(r[0], r[1] + 18.0 * (1.0 - e)), vec2(r[2], r[3])), FULL, 7.0, e, false, 1.0);
    }
    let mut keep = true;
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("after").max_rect(Rect::from_center_size(pos2(full.center().x, top + 78.0 + h + 52.0), vec2(312.0, 34.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    u.set_opacity(k);
    u.spacing_mut().item_spacing.x = 12.0;
    let (esc, enter) = ctx.input(|i| (i.key_pressed(K::Escape), i.key_pressed(K::Enter)));
    if button_w(&mut u, None, tr("Done"), false, Some(150.0)).clicked() || esc && k > 0.5 { keep = false; }
    if button_w(&mut u, Some(icons::PLAY), tr("Another round"), true, Some(150.0)).clicked() || enter { *d = Round::new(d.from.clone(), d.pace); }
    keep
}
