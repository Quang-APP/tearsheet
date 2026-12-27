//! One picture, large: to look at it closely, turn it round, see its light and dark, take its colours.
use super::{icons, motion, theme::*, widgets::*};
use crate::{app::{App, Copied, FULL, Win, clock}, desk, i18n::tr};
use egui::{Align2, Color32, Id, Order, Rect, Sense, Ui, Vec2, pos2, vec2};
use std::time::Instant;

pub fn show(a: &mut App, ui: &mut Ui, full: Rect, win: &mut Win) {
    let ctx = ui.ctx().clone();
    let t = theme();
    let v = a.view.as_mut().unwrap();
    let u = if motion::calm() { 1.0 } else { (v.at.elapsed().as_secs_f32() / if v.leaving { 0.24 } else { 0.32 }).min(1.0) };
    let e = 1.0 - (1.0 - u).powi(4);
    let k = if v.leaving { 1.0 - e } else { e };
    if u < 1.0 { ctx.request_repaint(); }
    if v.leaving && u >= 1.0 { a.view = None; return; }
    let id = v.id.clone();
    let Some(i) = a.shelf.get(&id).cloned() else { a.view = None; return };
    let (leaving, grey, flip) = (v.leaving, v.grey, v.flip);
    egui::Area::new(Id::unique("viewer")).order(Order::Middle).fixed_pos(full.min).show(&ctx, |ui| {
        let resp = ui.allocate_rect(full, Sense::click_and_drag());
        let p = ui.painter().clone();
        let dark = if t.dark { Color32::from_gray(18) } else { Color32::from_gray(224) };
        p.rect_filled(full, 0.0, dark.gamma_multiply(k));
        let room = Rect::from_min_max(full.min + vec2(64.0, 58.0), full.max - vec2(64.0, 76.0));
        let s = vec2(i.w as f32, i.h as f32);
        let ppp = ctx.pixels_per_point();
        // Small pictures aren't blown up beyond twice their size.
        let fit = (room.width() / s.x).min(room.height() / s.y).min(2.0 / ppp);
        let v = a.view.as_mut().unwrap();
        // Looking closer: the wheel zooms where the pointer is.
        if !leaving && let Some(at) = ctx.pointer_hover_pos() {
            let (w, z) = ctx.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let by = z * (w * 0.004).exp();
            if by != 1.0 { let new = (v.zoom * by).clamp(1.0, (12.0 / (fit * ppp)).max(1.0)); let c = room.center() + v.pan; v.pan += (at - c) * (1.0 - new / v.zoom); v.zoom = new; }
        }
        if resp.dragged() { v.pan += resp.drag_delta(); }
        if resp.double_clicked() { if v.zoom > 1.01 { v.zoom = 1.0; v.pan = Vec2::ZERO; } else if let Some(at) = resp.interact_pointer_pos() { let new = (1.0 / (fit * ppp)).max(2.0); v.pan = (at - room.center()) * (1.0 - new); v.zoom = new; } }
        let big = s * fit * v.zoom;
        let most = vec2(((big.x - room.width()) / 2.0).max(0.0), ((big.y - room.height()) / 2.0).max(0.0));
        if !resp.dragged() { v.pan = v.pan.clamp(-most, most); }
        let to = Rect::from_center_size(room.center() + v.pan + vec2(v.slide, 0.0), big);
        v.slide *= if motion::calm() { 0.0 } else { (-ctx.input(|i| i.stable_dt).min(0.05) * 16.0).exp() };
        if v.slide.abs() < 0.5 { v.slide = 0.0; } else { ctx.request_repaint(); }
        let (start, pick, grid) = (v.start, v.pick, v.grid);
        let home = if leaving { a.place_of(&id).unwrap_or(start) } else { start };
        let r = Rect::from_min_max(home.min.lerp(to.min, k), home.max.lerp(to.max, k));
        let uv = if flip { Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)) } else { FULL };
        a.paint(&p, &id, r, uv, 7.0 * (1.0 - k) + 4.0 * k, 1.0, grey, 1.0);
        if grid > 0 && k > 0.9 { lines(&p, r, grid); }
        // Taking a colour.
        let mut said = None;
        if pick && let Some(at) = ctx.pointer_hover_pos().filter(|a| r.contains(*a)) && let Some((_, img)) = a.pics.held.as_ref().filter(|h| h.0 == id) {
            let mut q = (at - r.min) / r.size();
            if flip { q.x = 1.0 - q.x; }
            let c = img.pixels()[((q.y * img.resolution()[1] as f32) as usize).min(img.resolution()[1] - 1) * img.resolution()[0] + ((q.x * img.resolution()[0] as f32) as usize).min(img.resolution()[0] - 1)];
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            loupe(&p, at, c);
            if resp.clicked() { said = Some(c); }
        } else if resp.clicked() && !leaving && !r.contains(resp.interact_pointer_pos().unwrap_or_default()) { let v = a.view.as_mut().unwrap(); v.leaving = true; v.at = Instant::now(); }
        if let Some(c) = said { let h = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()); a.say(format!("{} {h}", tr("Copied")), false, None); win.copy = Some(Copied::Text(h)); }
        if a.pics.missing(&id) { p.text(room.center(), Align2::CENTER_CENTER, tr("The file is gone or can't be read"), font(14.0), t.dim); }
        if leaving { return; }
        // The tools, quiet at the bottom.
        let bar = Rect::from_center_size(pos2(full.center().x, full.bottom() - 36.0 + 20.0 * (1.0 - k)), vec2(306.0, 44.0));
        p.rect_filled(bar, 22.0, t.panel.gamma_multiply(k));
        let mut b = ui.new_child(egui::UiBuilder::new().id_salt("tools").max_rect(bar.shrink(5.0)).layout(egui::Layout::left_to_right(egui::Align::Center)));
        b.set_opacity(k);
        b.spacing_mut().item_spacing.x = 3.0;
        b.add_space(6.0);
        let v = a.view.as_mut().unwrap();
        let ctrl = ctx.input(|i| i.modifiers.any() && !i.modifiers.shift) || ctx.egui_wants_keyboard_input();
        let key = |k| !ctrl && ctx.input(|i| i.key_pressed(k));
        if tool(&mut b, icons::MIRROR, v.flip, 34.0, &format!("{}\nF", tr("Flip"))).clicked() || key(egui::Key::F) { v.flip = !v.flip; }
        if tool(&mut b, icons::CREASES, v.grey, 34.0, &format!("{}\nG", tr("Black and white, to see light and dark"))).clicked() || key(egui::Key::G) { v.grey = !v.grey; }
        if tool(&mut b, icons::GRID, v.grid > 0, 34.0, &format!("{}\nD", tr("Grid: thirds, quarters, eighths"))).clicked() || key(egui::Key::D) { v.grid = (v.grid + 1) % 4; }
        if tool(&mut b, icons::PICK, v.pick, 34.0, &format!("{}\nI", tr("Copy a colour"))).clicked() || key(egui::Key::I) { v.pick = !v.pick; }
        let lay = tool(&mut b, icons::LAYERS, false, 34.0, tr("Add to board"));
        let ids = vec![id.clone()];
        popup_at(&lay, 220.0, egui::RectAlign::TOP, |ui| a.put_on_board(ui, &ids));
        if tool(&mut b, icons::SPARKLES, false, 34.0, tr("Find similar")).clicked() { a.like(&id); let v = a.view.as_mut().unwrap(); v.leaving = true; v.at = Instant::now(); }
        if tool(&mut b, icons::FOLDER, false, 34.0, tr("Show in folder")).clicked() { desk::reveal(&a.shelf.path(&i)); }
        let gone = tool(&mut b, icons::TRASH, false, 34.0, &format!("{}\nDelete", tr("Remove"))).clicked() || key(egui::Key::Delete);
        // Left: what it is and where it came from. Right: its colours.
        let mut l = ui.new_child(egui::UiBuilder::new().id_salt("about").max_rect(Rect::from_min_max(pos2(full.left() + 24.0, full.bottom() - 60.0), pos2(bar.left() - 16.0, full.bottom() - 12.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        l.set_opacity(k);
        l.spacing_mut().item_spacing.y = 2.0;
        l.add(egui::Label::new(egui::RichText::new(if i.meta.title.is_empty() { tr("Untitled") } else { &i.meta.title }).font(bold(13.5))).truncate());
        let site = i.meta.source.split("//").nth(1).and_then(|s| s.split('/').next()).unwrap_or("").trim_start_matches("www.");
        let under = [i.meta.artist.clone(), site.to_string(), i.meta.seconds.map(clock).unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
        if under.is_empty() { note(&mut l, &format!("{} × {}", i.w, i.h)); }
        else { let g = l.add(egui::Label::new(egui::RichText::new(under).font(font(12.5)).color(t.dim)).truncate().sense(if i.meta.source.is_empty() { Sense::hover() } else { Sense::click() })); if !i.meta.source.is_empty() { if g.hovered() { l.painter().hline(g.rect.x_range(), g.rect.bottom(), egui::Stroke::new(1.0, t.dim)); ctx.set_cursor_icon(egui::CursorIcon::PointingHand); } if g.on_hover_text(tr("Open the page it came from")).clicked() { desk::browse(&i.meta.source); } } }
        let tones: Vec<_> = a.looks.all.get(&id).map(|l| l.tones.iter().filter(|t| t.1 > 0).map(|t| t.0).collect()).unwrap_or_default();
        for (n, c) in tones.iter().enumerate() {
            let q = Rect::from_center_size(pos2(full.right() - 38.0 - (tones.len() - 1 - n) as f32 * 30.0, bar.center().y), Vec2::splat(24.0));
            if q.left() < bar.right() + 8.0 { continue; }
            let c = Color32::from_rgb(c[0], c[1], c[2]);
            let resp = ui.interact(q, Id::unique(("tone", n)), Sense::click());
            let h = motion::ease(&ctx, resp.id, resp.hovered(), 0.12);
            p.circle_filled(q.center(), 11.0 + 2.0 * h, c.gamma_multiply(k));
            let hex = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
            if resp.on_hover_text(format!("{} {hex}", tr("Copy"))).clicked() { a.say(format!("{} {hex}", tr("Copied")), false, None); win.copy = Some(Copied::Text(hex)); }
        }
        // Closing, and the ones beside it.
        if tool(&mut ui.new_child(egui::UiBuilder::new().id_salt("close").max_rect(Rect::from_min_size(pos2(full.right() - 50.0, full.top() + 14.0), Vec2::splat(34.0)))), icons::X, false, 34.0, tr("Close")).clicked() { let v = a.view.as_mut().unwrap(); v.leaving = true; v.at = Instant::now(); }
        let mut to = None;
        for (by, x, ic, key_) in [(-1, full.left() + 32.0, icons::LEFT, egui::Key::ArrowLeft), (1, full.right() - 32.0, icons::RIGHT, egui::Key::ArrowRight)] {
            let Some(n) = a.beside(&id, by) else { continue };
            if tool(&mut ui.new_child(egui::UiBuilder::new().id_salt(by).max_rect(Rect::from_center_size(pos2(x, room.center().y), Vec2::splat(38.0)))), ic, false, 38.0, "").clicked() || key(key_) { to = Some((n, by)); }
        }
        if gone { to = a.beside(&id, 1).or_else(|| a.beside(&id, -1)).map(|n| (n, 1)); a.drop_one(id.clone()); if to.is_none() { a.view = None; return; } }
        if let Some((n, by)) = to { let v = a.view.as_mut().unwrap(); v.id = n; v.zoom = 1.0; v.pan = Vec2::ZERO; v.slide = by as f32 * 90.0; v.start = Rect::from_center_size(full.center(), Vec2::splat(80.0)); a.pics.held = None; }
    });
}
pub fn lines(p: &egui::Painter, r: Rect, kind: u8) {
    let n = [0, 3, 4, 8][kind.min(3) as usize];
    for i in 1..n { let k = i as f32 / n as f32; for (w, c) in [(2.5, Color32::from_black_alpha(90)), (1.0, Color32::from_white_alpha(190))] { p.vline(r.left() + r.width() * k, r.y_range(), egui::Stroke::new(w, c)); p.hline(r.x_range(), r.top() + r.height() * k, egui::Stroke::new(w, c)); } }
}
pub fn loupe(p: &egui::Painter, at: egui::Pos2, c: Color32) { let m = at + vec2(34.0, -34.0); p.circle_filled(m, 22.0, Color32::WHITE); p.circle_filled(m, 20.0, Color32::from_rgb(c.r(), c.g(), c.b())); }
