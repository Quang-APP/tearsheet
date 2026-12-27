//! The few controls the app is made of.
pub use super::motion::Icon;
use super::{motion::ease, theme::*};
use egui::{Align2, Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

fn mix(a: Color32, b: Color32, k: f32) -> Color32 { a.lerp_to_gamma(b, k) }

/// A round-cornered square with a sign in it. White when chosen.
pub fn tool(ui: &mut Ui, icon: Icon, on: bool, size: f32, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = theme();
    let h = ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let k = ease(ui.ctx(), resp.id.with("on"), on, 0.16);
    let enabled = ui.is_enabled();
    let bg = mix(mix(t.panel.gamma_multiply(0.0), t.hover, h), t.on, k);
    let s = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    ui.painter().rect_filled(r.shrink(s), size * 0.27, bg);
    icon.live(ui.painter(), &resp, r.center(), size * 0.55, on, mix(if enabled { t.text } else { t.dim.gamma_multiply(0.5) }, t.on_text, k));
    named(resp, tip)
}
/// A small sign without a frame.
pub fn small(ui: &mut Ui, icon: Icon, on: bool, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let t = theme();
    let h = ease(ui.ctx(), resp.id.with("h"), resp.hovered() && ui.is_enabled(), 0.12);
    ui.painter().rect_filled(r, 7.0, t.hover.gamma_multiply(h));
    let c = if !ui.is_enabled() { t.dim.gamma_multiply(0.45) } else if on { t.text } else { mix(t.dim, t.text, h) };
    icon.live(ui.painter(), &resp, r.center(), 16.0, on, c);
    named(resp, tip)
}
fn named(r: Response, tip: &str) -> Response {
    if tip.is_empty() { return r; }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    r.on_hover_ui(|ui| { ui.set_max_width(260.0); match tip.split_once('\n') { Some((a, b)) => { ui.label(egui::RichText::new(a).font(bold(13.0))); ui.label(egui::RichText::new(b).color(theme().dim)); } None => { ui.label(tip); } } })
}

pub fn button(ui: &mut Ui, icon: Option<Icon>, text: &str, main: bool) -> Response { button_w(ui, icon, text, main, None) }
pub fn button_w(ui: &mut Ui, icon: Option<Icon>, text: &str, main: bool, width: Option<f32>) -> Response {
    let t = theme();
    let g = ui.painter().layout_no_wrap(text.into(), bold(13.0), Color32::PLACEHOLDER);
    let iw = if icon.is_some() { 22.0 } else { 0.0 };
    let w = width.unwrap_or(g.size().x + iw + 26.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let h = ease(ui.ctx(), resp.id.with("h"), resp.hovered() && ui.is_enabled(), 0.12);
    let (bg, fg) = if main { (mix(t.on, if t.dark { Color32::WHITE } else { Color32::BLACK }, h), t.on_text) } else { (mix(t.raised, t.hover, h), t.text) };
    let (bg, fg) = if ui.is_enabled() { (bg, fg) } else { (bg.gamma_multiply(0.45), fg.gamma_multiply(0.45)) };
    ui.painter().rect_filled(if resp.is_pointer_button_down_on() { r.shrink(0.7) } else { r }, 9.0, bg);
    let x = r.center().x - (g.size().x + iw) * 0.5;
    if let Some(i) = icon { i.live(ui.painter(), &resp, pos2(x + 7.0, r.center().y), 16.0, main, fg); }
    ui.painter().galley(pos2(x + iw, r.center().y - g.size().y * 0.5), g, fg);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp
}

/// A row in a menu.
pub fn item(ui: &mut Ui, icon: Option<Icon>, text: &str, keys: &str) -> Response { item_on(ui, icon, text, keys, false) }
pub fn item_on(ui: &mut Ui, icon: Option<Icon>, text: &str, keys: &str, on: bool) -> Response {
    let t = theme();
    let g = ui.painter().layout_no_wrap(text.into(), font(13.0), Color32::PLACEHOLDER);
    let k = (!keys.is_empty()).then(|| ui.painter().layout_no_wrap(keys.into(), font(11.5), t.dim));
    let need = g.size().x + if icon.is_some() { 30.0 } else { 12.0 } + k.as_ref().map_or(0.0, |k| k.size().x + 24.0) + 12.0;
    let (r, resp) = ui.allocate_exact_size(vec2(need.max(ui.available_width().min(400.0)), 30.0), Sense::click());
    let hot = resp.hovered() && ui.is_enabled();
    if hot || on { ui.painter().rect_filled(r, 7.0, if hot { t.hover } else { t.raised }); }
    let c = if ui.is_enabled() { t.text } else { t.dim.gamma_multiply(0.6) };
    let mut x = r.left() + 10.0;
    if let Some(i) = icon { i.live(ui.painter(), &resp, pos2(x + 7.0, r.center().y), 16.0, on, c); x += 24.0; }
    ui.painter().galley(pos2(x, r.center().y - g.size().y * 0.5), g, c);
    if let Some(k) = k { ui.painter().galley(pos2(r.right() - 10.0 - k.size().x, r.center().y - k.size().y * 0.5), k, t.dim); }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp
}

/// One of a few choices, side by side.
pub fn pick<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, all: &[(T, &str)], width: f32) -> bool {
    let t = theme();
    let (r, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, t.raised);
    let w = (r.width() - 4.0) / all.len() as f32;
    let mut hit = false;
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let at = all.iter().position(|a| a.0 == *now);
    if let Some(i) = at {
        let x = ui.ctx().animate_value_with_time(id.with("x"), i as f32, 0.13);
        ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(2.0 + x * w, 2.0), vec2(w, r.height() - 4.0)), 6.5, t.on);
    }
    for (i, (v, name)) in all.iter().enumerate() {
        let c = Rect::from_min_size(r.min + vec2(2.0 + i as f32 * w, 0.0), vec2(w, r.height()));
        let resp = ui.interact(c, id.with(i), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, Some(i) == at, *name));
        let col = if Some(i) == at { t.on_text } else if resp.hovered() { t.text } else { t.dim };
        ui.painter().with_clip_rect(c).text(c.center(), Align2::CENTER_CENTER, name, if Some(i) == at { bold(12.0) } else { font(12.0) }, col);
        if resp.clicked() && *now != *v { *now = *v; hit = true; }
    }
    hit
}

pub struct Slide<'a> { pub name: &'a str, pub min: f32, pub max: f32, /// Fine steps for small values, coarse ones for large.
    pub curve: bool, pub show: &'a dyn Fn(f32) -> String }
/// A bar to pull. The name and the value stand in it; a double click types a value.
pub fn slide(ui: &mut Ui, v: &mut f32, o: Slide<'_>, width: f32) -> Response {
    let t = theme();
    let (r, mut resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click_and_drag());
    let to = |v: f32| -> f32 { let k = ((v - o.min) / (o.max - o.min)).clamp(0.0, 1.0); if o.curve { k.powf(1.0 / 2.6) } else { k } };
    let from = |k: f32| -> f32 { let k = k.clamp(0.0, 1.0); o.min + (o.max - o.min) * if o.curve { k.powf(2.6) } else { k } };
    let edit = resp.id.with("text");
    let typing: Option<String> = ui.data(|d| d.get_temp(edit));
    if let Some(mut s) = typing {
        ui.painter().rect_filled(r, 8.0, t.raised);
        let e = put(ui, r.shrink2(vec2(8.0, 4.0)), egui::TextEdit::singleline(&mut s).frame(egui::Frame::NONE).font(font(13.0)));
        if !e.has_focus() && !e.lost_focus() { e.request_focus(); }
        if e.lost_focus() {
            let n: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == ',').map(|c| if c == ',' { '.' } else { c }).collect();
            if let Ok(x) = n.parse::<f32>() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                // Percentages are typed as they are shown.
                let x = if (o.show)(o.max).ends_with('%') { x / 100.0 } else { x };
                *v = x.clamp(o.min, o.max);
                resp.mark_changed();
            }
            ui.data_mut(|d| d.remove::<String>(edit));
        } else { ui.data_mut(|d| d.insert_temp(edit, s)); }
        return resp;
    }
    if resp.double_clicked() { ui.data_mut(|d| d.insert_temp(edit, String::new())); }
    if (resp.dragged() || resp.clicked()) && !resp.double_clicked() && let Some(p) = resp.interact_pointer_pos() {
        let n = from((p.x - r.left()) / r.width());
        if n != *v { *v = n; resp.mark_changed(); }
    }
    if resp.hovered() {
        let d = ui.input(|i| i.smooth_scroll_delta().y);
        if d != 0.0 { *v = from(to(*v) + d * 0.0012); resp.mark_changed(); }
    }
    let k = to(*v);
    ui.painter().rect_filled(r, 8.0, t.raised);
    let hot = resp.hovered() || resp.dragged();
    let fill = Rect::from_min_max(r.min, pos2(r.left() + r.width() * k, r.bottom()));
    ui.painter().with_clip_rect(fill.intersect(ui.clip_rect())).rect_filled(r, 8.0, if hot { mix(t.hover, t.text, 0.10) } else { mix(t.hover, t.text, 0.03) });
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, o.name, font(12.0), t.dim);
    ui.painter().text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, (o.show)(*v), bold(12.0), t.text);
    resp.widget_info(|| egui::WidgetInfo::slider(true, *v as f64, o.name));
    resp
}
/// Puts something in a place of its own, without moving what comes after it.
pub fn put(ui: &mut Ui, r: Rect, w: impl egui::Widget) -> Response { let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("put", r.left() as i32)).max_rect(r).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown))); u.add(w) }
pub fn percent(v: f32) -> String { format!("{:.0}%", v * 100.0) }

pub fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let t = theme();
    let (r, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let k = ease(ui.ctx(), resp.id, *on, 0.18);
    let s = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(30.0, 18.0));
    ui.painter().rect_filled(s, 9.0, mix(t.hover, t.on, k));
    ui.painter().circle_filled(pos2(s.left() + 9.0 + k * 12.0, s.center().y), 6.5, mix(t.dim, t.on_text, k));
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, name, font(13.0), if ui.is_enabled() { t.text } else { t.dim });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, name));
    resp
}

pub fn title(ui: &mut Ui, text: &str) { ui.label(egui::RichText::new(text).font(bold(13.0)).color(theme().text)); }
pub fn note(ui: &mut Ui, text: &str) { ui.label(egui::RichText::new(text).font(font(12.0)).color(theme().dim)); }
pub fn rule(ui: &mut Ui) { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover()); ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, theme().line)); }

/// A floating part of the window.
pub fn card() -> egui::Frame { let t = theme(); egui::Frame::new().fill(t.panel).corner_radius(CornerRadius::same(14)).stroke(Stroke::new(1.0, t.line)).inner_margin(6).shadow(shadow()) }

pub fn popup<R>(from: &Response, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> { popup_at(from, width, egui::RectAlign::BOTTOM_START, add) }
pub fn popup_at<R>(from: &Response, width: f32, align: egui::RectAlign, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    egui::Popup::from_toggle_button_response(from).align(align).gap(8.0).width(width).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).frame(card().inner_margin(10)).show(|ui| { ui.set_width(width); add(ui) }).map(|r| r.inner)
}

