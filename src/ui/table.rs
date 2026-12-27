//! A board: a surface to lay pictures out on, with room to all sides.
use super::{icons, motion, theme::*, widgets::*};
use crate::{app::{App, Copied, FULL, Hold, Win}, i18n::tr};
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use std::collections::HashSet;

pub fn show(a: &mut App, ui: &mut Ui, r: Rect, win: &mut Win) {
    let ctx = ui.ctx().clone();
    let t = theme();
    let mut t_ = a.table.take().unwrap();
    let b = &mut t_;
    let resp = ui.interact(r, Id::unique("table"), Sense::click_and_drag());
    let p = ui.painter().with_clip_rect(r);
    let typing = ctx.egui_wants_keyboard_input();
    let (m, space) = ctx.input(|i| (i.modifiers, i.key_down(egui::Key::Space)));
    if b.fit { b.fit = false; if let Some(o) = b.b.bounds() { let s = vec2(o[2] - o[0], o[3] - o[1]); b.zoom = ((r.width() - 80.0) / s.x).min((r.height() - 80.0) / s.y).clamp(0.05, 1.6); b.pan = -vec2(o[0] + o[2], o[1] + o[3]) * 0.5 * b.zoom; } else { b.zoom = 1.0; b.pan = Vec2::ZERO; } }
    let mid = r.center();
    if resp.contains_pointer() && let Some(at) = ctx.pointer_hover_pos() {
        let (d, z) = ctx.input(|i| (i.smooth_scroll_delta(), i.zoom_delta()));
        let by = z * (d.y * 0.004).exp();
        if by != 1.0 { let n = (b.zoom * by).clamp(0.04, 12.0); let c = mid + b.pan; b.pan += (at - c) * (1.0 - n / b.zoom); b.zoom = n; }
    }
    let k = if motion::calm() { 1.0 } else { (b.at.elapsed().as_secs_f32() / 0.45).min(1.0) };
    if k < 1.0 { ctx.request_repaint(); }
    let to = |x: f32, y: f32| mid + b.pan + vec2(x, y) * b.zoom;
    let rect = |i: &crate::board::Placed| Rect::from_center_size(to(i.x, i.y), vec2(i.w, i.h()) * b.zoom);
    let at = ctx.pointer_latest_pos().unwrap_or(mid);
    let hit = (0..b.b.items.len()).rev().find(|n| rect(&b.b.items[*n]).contains(at)).filter(|_| r.contains(at));
    // The corner of the one that is chosen, to make it larger or smaller.
    let one = (b.sel.len() == 1).then(|| *b.sel.iter().next().unwrap()).filter(|n| *n < b.b.items.len());
    let corner = one.map(|n| rect(&b.b.items[n]).right_bottom()).filter(|c| c.distance(at) < 14.0);
    let mut save = false;
    if resp.drag_started() {
        let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(at);
        let left = ctx.input(|i| i.pointer.primary_down());
        let under = (0..b.b.items.len()).rev().find(|n| rect(&b.b.items[*n]).contains(from));
        let c = one.map(|n| (n, rect(&b.b.items[n]).right_bottom())).filter(|c| c.1.distance(from) < 14.0);
        b.hold = if !left || space { Hold::Pan } else if let Some((n, _)) = c { b.undo.push(b.b.items.clone()); let i = &b.b.items[n]; Hold::Size(n, i.x - i.w / 2.0, i.y - i.h() / 2.0) } else if let Some(n) = under { b.undo.push(b.b.items.clone()); if !b.sel.contains(&n) { if !m.shift { b.sel.clear(); } b.sel.insert(n); } Hold::Move(Vec2::ZERO) } else if m.shift { Hold::Marquee(from) } else { Hold::Pan };
    }
    match b.hold.clone() {
        Hold::Pan => { b.pan += resp.drag_delta(); ctx.set_cursor_icon(CursorIcon::Grabbing); }
        Hold::Move(_) => { let d = resp.drag_delta() / b.zoom; for n in &b.sel { let i = &mut b.b.items[*n]; i.x += d.x; i.y += d.y; } ctx.set_cursor_icon(CursorIcon::Grabbing); }
        Hold::Size(n, x, y) => { let i = &mut b.b.items[n]; let q = (at - mid - b.pan) / b.zoom; let a = i.height as f32 / i.width as f32; let w = ((q.x - x) + (q.y - y) / a) / 2.0; i.w = w.clamp(24.0, 6000.0); i.x = x + i.w / 2.0; i.y = y + i.h() / 2.0; ctx.set_cursor_icon(CursorIcon::ResizeNwSe); }
        Hold::Marquee(from) => { let q = Rect::from_two_pos(from, at); b.sel = (0..b.b.items.len()).filter(|n| rect(&b.b.items[*n]).intersects(q)).collect(); }
        Hold::None => if b.pick { ctx.set_cursor_icon(CursorIcon::Crosshair); } else if corner.is_some() { ctx.set_cursor_icon(CursorIcon::ResizeNwSe); } else if hit.is_some() && resp.hovered() { ctx.set_cursor_icon(CursorIcon::PointingHand); }
    }
    if resp.drag_stopped() { if matches!(b.hold, Hold::Move(_) | Hold::Size(..)) { save = true; } b.hold = Hold::None; }
    let mut open = None;
    if resp.double_clicked() && !b.pick { open = hit.map(|n| b.b.items[n].id.clone()); }
    else if resp.clicked() && !b.pick { match hit { Some(n) => { if m.shift || m.ctrl { if !b.sel.remove(&n) { b.sel.insert(n); } } else { b.sel = HashSet::from([n]); } } None => b.sel.clear() } }
    // The pictures. After tidying up they glide to their new places.
    let g = b.was.as_ref().map_or(1.0, |w| motion::soft(w.at.elapsed().as_secs_f32() / 0.38));
    if g >= 1.0 || motion::calm() || b.hold != Hold::None { b.was = None; } else { ctx.request_repaint(); }
    let to = |x: f32, y: f32| mid + b.pan + vec2(x, y) * b.zoom;
    for (n, i) in b.b.items.iter().enumerate() {
        let e = 1.0 - (1.0 - ((k * 1.5 - n as f32 * 0.03).clamp(0.0, 1.0))).powi(4);
        let mut q = Rect::from_center_size(to(i.x, i.y) + vec2(0.0, 26.0 * (1.0 - e)), vec2(i.w, i.h()) * b.zoom);
        if let Some(w) = &b.was { let o = w.items.get(n).filter(|o| o.id == i.id).or_else(|| w.items.iter().find(|o| o.id == i.id)); if let Some(o) = o { let o = rect_of(o, mid + w.pan, w.zoom); q = Rect::from_min_max(o.min.lerp(q.min, g), o.max.lerp(q.max, g)); } }
        if !q.intersects(r) { continue; }
        if a.shelf.get(&i.id).is_none() { p.rect_filled(q, 6.0, t.panel); p.text(q.center(), Align2::CENTER_CENTER, if i.title.is_empty() { tr("No longer in the library") } else { &i.title }, font(12.0), t.dim); }
        let uv = if i.flip { Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)) } else { FULL };
        a.paint(&p, &i.id, q, uv, 5.0, e, i.gray || b.grey, 1.0);
        if b.grid > 0 { super::viewer::lines(&p, q, b.grid); }
        if b.sel.contains(&n) { p.rect_stroke(q.expand(2.0), 7.0, egui::Stroke::new(2.0, t.on), egui::StrokeKind::Middle); if one == Some(n) { p.circle_filled(q.right_bottom(), 7.0, t.on); p.circle_stroke(q.right_bottom(), 7.0, egui::Stroke::new(1.5, t.on_text)); } }
    }
    if let Hold::Marquee(from) = b.hold { let q = Rect::from_two_pos(from, at); p.rect_filled(q, 3.0, t.on.gamma_multiply(0.12)); p.rect_stroke(q, 3.0, egui::Stroke::new(1.0, t.on), egui::StrokeKind::Inside); }
    if b.b.items.is_empty() {
        icons::LAYERS.paint(&p, mid - vec2(0.0, 40.0), 34.0, false, t.dim);
        p.text(mid + vec2(0.0, 4.0), Align2::CENTER_CENTER, tr("An empty board"), bold(17.0), t.text);
        p.text(mid + vec2(0.0, 28.0), Align2::CENTER_CENTER, tr("Go back, choose pictures and press Add to board. Or drag files in here."), font(13.0), t.dim);
    }
    // Taking a colour from what is there.
    if b.pick && resp.hovered() && let Some(n) = hit {
        let i = &b.b.items[n];
        let q = rect_of(i, mid + b.pan, b.zoom);
        let mut u = (at - q.min) / q.size();
        if i.flip { u.x = 1.0 - u.x; }
        if let Some(c) = a.colour(&i.id, u) { super::viewer::loupe(&p, at, c); if resp.clicked() { let h = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()); win.copy = Some(Copied::Text(h.clone())); a.say(format!("{} {h}", tr("Copied")), false, None); } }
    }
    // Keys.
    if !typing && a.view.is_none() && a.round.is_none() {
        let hit = |k| ctx.input(|i| i.key_pressed(k));
        use egui::Key as K;
        if m.ctrl { if hit(K::Z) && !b.undo.is_empty() { b.glide(); b.b.items = b.undo.pop().unwrap(); b.sel.clear(); save = true; } if hit(K::A) { b.sel = (0..b.b.items.len()).collect(); } }
        else {
            if hit(K::Delete) && !b.sel.is_empty() { b.undo.push(b.b.items.clone()); let mut n = 0; b.b.items.retain(|_| { n += 1; !b.sel.contains(&(n - 1)) }); b.sel.clear(); save = true; }
            if hit(K::F) && !b.sel.is_empty() { b.undo.push(b.b.items.clone()); for n in &b.sel { b.b.items[*n].flip = !b.b.items[*n].flip; } save = true; }
            if hit(K::G) { if b.sel.is_empty() { b.grey = !b.grey; } else { b.undo.push(b.b.items.clone()); for n in &b.sel { b.b.items[*n].gray = !b.b.items[*n].gray; } save = true; } }
            if hit(K::D) { b.grid = (b.grid + 1) % 4; }
            if hit(K::I) { b.pick = !b.pick; }
            if hit(K::T) { b.keep(); b.b.tidy(); b.fit = true; save = true; }
            if hit(K::Num0) { b.glide(); b.fit = true; ctx.request_repaint(); }
            if hit(K::CloseBracket) && !b.sel.is_empty() { let mut top = vec![]; let mut n = 0; b.b.items.retain(|i| { n += 1; if b.sel.contains(&(n - 1)) { top.push(i.clone()); false } else { true } }); let s = b.b.items.len(); b.b.items.extend(top); b.sel = (s..b.b.items.len()).collect(); save = true; }
        }
    }
    if b.undo.len() > 60 { b.undo.remove(0); }
    a.table = Some(t_);
    if save { a.changed_board(); }
    if let Some(id) = open { a.look(&id); }
}
fn rect_of(i: &crate::board::Placed, o: Pos2, z: f32) -> Rect { Rect::from_center_size(o + vec2(i.x, i.y) * z, vec2(i.w, i.h()) * z) }

/// The top bar while a board is open.
pub fn bar(a: &mut App, ui: &mut Ui, r: Rect, y: f32) {
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("table-left").max_rect(Rect::from_min_max(pos2(r.left() + 14.0, y - 17.0), pos2(r.center().x - 40.0, y + 17.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    if tool(&mut u, icons::LEFT, false, 34.0, &format!("{}\nEsc", tr("Back to the library"))).clicked() { a.close_board(); return; }
    let mut done = false;
    if let Some(b) = &mut a.table {
        let name = b.name_mut();
        let e = u.add(egui::TextEdit::singleline(name).id(Id::unique("board-name")).frame(egui::Frame::NONE).font(bold(16.0)).desired_width((r.center().x - r.left() - 130.0).max(80.0)).align(egui::Align2::LEFT_CENTER));
        if e.lost_focus() { done = true; }
    }
    if done { a.rename_board(); }
    let mut x = r.right() - 6.0;
    let mut spot = |ui: &mut Ui, n: &'static str| { let q = Rect::from_min_size(pos2(x - 34.0, y - 17.0), Vec2::splat(34.0)); x -= 38.0; ui.new_child(egui::UiBuilder::new().id_salt(n).max_rect(q)) };
    let more = tool(&mut spot(ui, "more"), icons::DOTS, false, 34.0, tr("More"));
    if a.table.as_ref().is_some_and(|b| !b.b.items.is_empty()) { let time = tool(&mut spot(ui, "time"), icons::TIMER, false, 34.0, tr("Timed practice")); a.practise(&time); }
    let Some(b) = &mut a.table else { return };
    if tool(&mut spot(ui, "pick"), icons::PICK, b.pick, 34.0, &format!("{}\nI", tr("Copy a colour"))).clicked() { b.pick = !b.pick; }
    if tool(&mut spot(ui, "grid"), icons::GRID, b.grid > 0, 34.0, &format!("{}\nD", tr("Grid: thirds, quarters, eighths"))).clicked() { b.grid = (b.grid + 1) % 4; }
    if tool(&mut spot(ui, "grey"), icons::CREASES, b.grey, 34.0, &format!("{}\nG", tr("Black and white, to see light and dark"))).clicked() { b.grey = !b.grey; }
    let tidy = tool(&mut spot(ui, "tidy"), icons::TILE, false, 34.0, &format!("{}\nT", tr("Tidy up"))).clicked();
    if tidy { b.keep(); b.b.tidy(); b.fit = true; }
    popup_at(&more, 250.0, egui::RectAlign::BOTTOM_END, |ui| {
        if item(ui, Some(icons::FIT), tr("Show everything"), "0").clicked() { if let Some(b) = &mut a.table { b.glide(); b.fit = true; } ui.close(); }
        if item(ui, Some(icons::FOLDER), tr("Show in folder"), "").clicked() { if let Some(b) = &a.table { crate::desk::reveal(&b.b.path); } ui.close(); }
        note(ui, tr("F flips a picture, G takes its colour away, ] brings it to the front, Delete takes it off the board."));
        rule(ui);
        if item(ui, Some(icons::TRASH), tr("Delete this board"), "").clicked() { a.delete_board(); ui.close(); }
    });
    if tidy { a.changed_board(); }
    let _ = Color32::WHITE;
}
