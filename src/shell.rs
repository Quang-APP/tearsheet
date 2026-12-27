//! The window: brings mouse, pen and keys in and pictures out. Draws only when something changed.
use crate::{app::{App as Home, Copied, Win}, brand, gpu::{Gpu, PipeOpts}, studio::Settings, ui::{motion, theme}};
use glam::{Vec2, vec2};
use std::{path::PathBuf, sync::Arc, time::{Duration, Instant}};
use winit::{
    application::ApplicationHandler,
    cursor::{Cursor, CursorIcon},
    data_transfer::{DataTransferId, DataTransferSendBuilder, TypeHint},
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ButtonSource, ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, PointerKind, TabletToolButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, DndAction, EventLoop},
    keyboard::{Key, ModifiersState, NamedKey},
    raw_window_handle as rwh,
    window::{ImeCapabilities, ImeEnableRequest, ImeRequest, ImeRequestData, ResizeDirection, Window, WindowAttributes, WindowId},
};

pub fn run(open: Vec<PathBuf>) -> Result<(), String> {
    let l = EventLoop::new().map_err(|e| e.to_string())?;
    l.run_app(Box::new(Boot { app: None, open, start: Instant::now() })).map_err(|e| e.to_string())
}
struct Boot { app: Option<App>, open: Vec<PathBuf>, start: Instant }
#[derive(Clone, Copy, PartialEq)]
enum Paste { Text, Picture, Files }
struct App {
    win: Arc<dyn Window>, surface: wgpu::Surface<'static>, conf: wgpu::SurfaceConfiguration, gpu: Arc<Gpu>, corner: Option<wgpu::RenderPipeline>,
    home: Home, ctx: egui::Context, paint: egui_wgpu::Renderer, jobs: Vec<egui::ClippedPrimitive>, screen: egui_wgpu::ScreenDescriptor, input: egui::RawInput, bar: Win,
    start: Instant, mods: ModifiersState, at: Vec2, fresh: bool, again: Option<Instant>, pressed: Vec<u8>, cursor: Option<CursorIcon>, ime: bool,
    drag: Option<(DataTransferId, bool)>, paste: Option<Paste>, look: (bool, bool), saved: Settings, saved_at: Instant, round: bool, first: bool,
    /// Smock and a board, waiting for the desktop's leave to come to the front.
    smock: Option<(PathBuf, PathBuf, Instant)>,
}
impl ApplicationHandler for Boot {
    fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        if self.app.is_some() { return; }
        match App::new(el, self.start) { Ok(mut a) => { if !self.open.is_empty() { a.home.take_in(std::mem::take(&mut self.open)); } self.app = Some(a); } Err(e) => { eprintln!("{}: {e}", brand::NAME); complain(&e); el.exit(); } }
    }
    fn proxy_wake_up(&mut self, _: &dyn ActiveEventLoop) { if let Some(a) = &mut self.app && a.home.news() { a.touch(); } }
    fn window_event(&mut self, el: &dyn ActiveEventLoop, _: WindowId, e: WindowEvent) { if let Some(a) = &mut self.app { a.event(el, e); if a.home.quit { a.keep(); el.exit(); } } }
    fn about_to_wait(&mut self, el: &dyn ActiveEventLoop) {
        let Some(a) = &mut self.app else { return };
        if a.home.quit { a.keep(); el.exit(); return; }
        let now = Instant::now();
        if a.again.is_some_and(|t| t <= now) { a.again = None; a.touch(); }
        if let Some((p, b, t)) = a.smock.take() { if t <= now { a.home.open_smock(p, b, None); } else { a.again = Some(a.again.map_or(t, |x| x.min(t))); a.smock = Some((p, b, t)); } }
        if a.saved_at.elapsed().as_secs() > 3 { a.saved_at = now; a.keep(); }
        el.set_control_flow(a.again.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// Without a window there is no other place to say what is wrong.
fn complain(e: &str) {
    #[cfg(target_os = "linux")]
    { let _ = std::process::Command::new("zenity").args(["--error", "--title", brand::NAME, "--text"]).arg(format!("{} could not start its graphics: {e}\n\nIt needs a graphics driver with Vulkan.", brand::NAME)).spawn(); }
    #[cfg(windows)]
    unsafe {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), w(&format!("{} could not start its graphics: {e}\n\nUpdating the graphics driver usually helps.", brand::NAME)).as_ptr(), w(brand::NAME).as_ptr(), 0x10);
    }
}

fn at(p: PhysicalPosition<f64>) -> Vec2 { vec2(p.x as f32, p.y as f32) }
fn copy_text(el: &dyn ActiveEventLoop, t: String) { let _ = el.set_clipboard(DataTransferSendBuilder::new(t).with_type(TypeHint::Plaintext, |t: &String, _| Some(t.clone())).build()); }
fn copy_picture(el: &dyn ActiveEventLoop, w: u32, h: u32, px: &[u8]) { let _ = el.set_clipboard(DataTransferSendBuilder::new(crate::pic::png(&crate::pic::Pic { w, h, px: px.to_vec() })).with_type(TypeHint::Image { extension_hint: Some("png") }, |d: &Vec<u8>, _| Some(d.clone())).build()); }

/// Window and display, held together for the surface.
struct Handle(Arc<dyn Window>, winit::event_loop::OwnedDisplayHandle);
impl rwh::HasWindowHandle for Handle { fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> { self.0.window_handle() } }
impl rwh::HasDisplayHandle for Handle { fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> { self.1.display_handle() } }

fn icon_of(c: egui::CursorIcon) -> CursorIcon {
    use egui::CursorIcon as E;
    match c { E::PointingHand => CursorIcon::Pointer, E::Text => CursorIcon::Text, E::ResizeHorizontal => CursorIcon::EwResize, E::ResizeVertical => CursorIcon::NsResize, E::Grab => CursorIcon::Grab, E::Grabbing => CursorIcon::Grabbing, _ => CursorIcon::Default }
}
fn egui_key(e: &KeyEvent) -> Option<egui::Key> {
    use egui::Key as K;
    Some(match e.key_without_modifiers.as_ref() {
        Key::Named(n) => match n { NamedKey::ArrowDown => K::ArrowDown, NamedKey::ArrowLeft => K::ArrowLeft, NamedKey::ArrowRight => K::ArrowRight, NamedKey::ArrowUp => K::ArrowUp, NamedKey::Escape => K::Escape, NamedKey::Tab => K::Tab, NamedKey::Backspace => K::Backspace, NamedKey::Enter => K::Enter, NamedKey::Delete => K::Delete, NamedKey::Home => K::Home, NamedKey::End => K::End, _ => return None },
        Key::Character(c) => K::from_name(&c.to_uppercase())?,
        _ => return None,
    })
}

impl App {
    fn new(el: &dyn ActiveEventLoop, start: Instant) -> Result<Self, String> {
        let set = Settings::load();
        let size = set.window.unwrap_or([1280, 820]);
        let mut a = WindowAttributes::default().with_title(brand::NAME).with_surface_size(LogicalSize::new(size[0].max(720), size[1].max(500))).with_min_surface_size(LogicalSize::new(720, 500)).with_decorations(false).with_transparent(cfg!(not(windows)));
        #[cfg(target_os = "linux")]
        {
            use winit::platform::wayland::ActiveEventLoopExtWayland;
            a = if el.is_wayland() { a.with_platform_attributes(Box::new(winit::platform::wayland::WindowAttributesWayland::default().with_name(brand::ID, ""))) } else { a.with_platform_attributes(Box::new(winit::platform::x11::WindowAttributesX11::default().with_name(brand::ID, brand::ID))) };
        }
        #[cfg(windows)]
        { use winit::platform::windows::{CornerPreference, WindowAttributesWindows}; a = a.with_platform_attributes(Box::new(WindowAttributesWindows::default().with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round))); }
        let ic = crate::pic::read(include_bytes!("../assets/icon-64.png")).ok().and_then(|p| winit::icon::RgbaIcon::new(p.px, p.w, p.h).ok());
        let win: Arc<dyn Window> = el.create_window(a.with_window_icon(ic.map(Into::into))).map_err(|e| e.to_string())?.into();
        let mut found = Err(String::new());
        for w in Gpu::ways() {
            let inst = Gpu::instance(w);
            found = inst.create_surface(Handle(win.clone(), el.owned_display_handle())).map_err(|e| e.to_string()).and_then(|s| Ok((Gpu::new(inst, Some(&s))?, s)));
            if found.is_ok() { break; }
        }
        let (gpu, surface) = found?;
        let cap = surface.get_capabilities(&gpu.adapter);
        use wgpu::{CompositeAlphaMode as A, PresentMode as P, TextureFormat as F};
        let format = [F::Bgra8Unorm, F::Rgba8Unorm].into_iter().find(|f| cap.formats.contains(f)).or(cap.formats.first().copied()).ok_or("this screen can't be drawn to")?;
        let s = win.surface_size();
        let round = cap.alpha_modes.contains(&A::PreMultiplied) && !cfg!(windows);
        let mut conf = surface.get_default_config(&gpu.adapter, s.width.max(1), s.height.max(1)).ok_or("this screen can't be drawn to")?;
        conf.format = format; conf.present_mode = if cap.present_modes.contains(&P::Mailbox) { P::Mailbox } else { P::Fifo }; conf.desired_maximum_frame_latency = 1; conf.view_formats = vec![];
        conf.alpha_mode = if round { A::PreMultiplied } else if cap.alpha_modes.contains(&A::Opaque) { A::Opaque } else { cap.alpha_modes[0] };
        surface.configure(&gpu.device, &conf);
        let ctx = egui::Context::default();
        theme::setup(&ctx, set.dark);
        motion::set_calm(set.calm);
        ctx.options_mut(|o| { o.zoom_with_keyboard = false; o.max_passes = std::num::NonZeroUsize::new(1).unwrap(); });
        let paint = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions { dithering: false, ..Default::default() });
        let proxy = el.create_proxy();
        let max = gpu.max_size;
        let home = Home::new(set.clone(), Arc::new(move || proxy.wake_up()), max);
        let mut a = Self {
            surface, conf, gpu, corner: None, home, ctx, paint, jobs: vec![], screen: egui_wgpu::ScreenDescriptor { size_in_pixels: [1, 1], pixels_per_point: 1.0 }, input: Default::default(), bar: Win::default(), start,
            mods: ModifiersState::empty(), at: Vec2::ZERO, fresh: true, again: None, pressed: vec![], cursor: None, ime: false, drag: None, paste: None, look: (set.dark, set.calm), saved: set, saved_at: Instant::now(), round, first: true, smock: None, win,
        };
        a.frame(None);
        a.win.request_redraw();
        Ok(a)
    }
    fn touch(&mut self) { self.fresh = true; self.win.request_redraw(); }
    fn ppp(&self) -> f32 { self.win.scale_factor() as f32 * if self.home.set.large { 1.2 } else { 1.0 } }
    fn time(&self) -> f64 { self.start.elapsed().as_secs_f64() }
    fn keep(&mut self) {
        if !self.bar.maximized && !self.bar.full { let s = self.win.surface_size().to_logical::<u32>(self.win.scale_factor()); if s.width > 100 { self.home.set.window = Some([s.width, s.height]); } }
        if self.home.set != self.saved { self.home.set.save(); self.saved = self.home.set.clone(); }
    }
    fn frame(&mut self, el: Option<&dyn ActiveEventLoop>) {
        let s = self.win.surface_size();
        if s.width == 0 || s.height == 0 { return; }
        if s.width != self.conf.width || s.height != self.conf.height { (self.conf.width, self.conf.height) = (s.width, s.height); self.surface.configure(&self.gpu.device, &self.conf); self.fresh = true; }
        let window = [s.width, s.height];
        if self.fresh || self.jobs.is_empty() { self.interface(el, window); }
        let g = self.gpu.clone();
        use wgpu::CurrentSurfaceTexture as T;
        let tex = match self.surface.get_current_texture() {
            T::Success(t) | T::Suboptimal(t) => t,
            T::Outdated | T::Lost | T::Validation => { self.surface.configure(&g.device, &self.conf); self.win.request_redraw(); return; }
            T::Timeout => { self.win.request_redraw(); return; }
            T::Occluded => return,
        };
        let to = tex.texture.create_view(&Default::default());
        let mut e = g.encoder();
        let more = self.paint.update_buffers(&g.device, &g.queue, &mut e, &self.jobs, &self.screen);
        {
            let c = theme::theme().table;
            let f = |v: u8| v as f64 / 255.0;
            let mut p = crate::gpu::pass(&mut e, &[(&to, Some([f(c.r()), f(c.g()), f(c.b()), 1.0]))], None).forget_lifetime();
            self.paint.render(&mut p, &self.jobs, &self.screen);
            if self.round && !self.bar.maximized && !self.bar.full { self.corners(&mut p, 12.0 * self.ppp(), window); }
        }
        g.queue.submit(more.into_iter().chain([e.finish()]));
        self.win.pre_present_notify();
        g.queue.present(tex);
        if std::mem::take(&mut self.first) && std::env::var_os("TEARSHEET_STATS").is_some() { eprintln!("first picture {:.0} ms", self.start.elapsed().as_secs_f32() * 1000.0); }
    }
    fn corners(&mut self, p: &mut wgpu::RenderPass<'_>, r: f32, window: [u32; 2]) {
        use wgpu::{BlendComponent, BlendFactor as B, BlendOperation as O};
        let g = self.gpu.clone();
        let format = self.conf.format;
        let pipe = self.corner.get_or_insert_with(|| {
            let keep = |f| BlendComponent { src_factor: B::Zero, dst_factor: f, operation: O::Add };
            g.pipeline(&g.shader("corner", &[include_str!("shaders/corner.wgsl")]), "vs_full", "fs_corner", &[], &[(format, Some(wgpu::BlendState { color: keep(B::Src), alpha: keep(B::SrcAlpha) }))], PipeOpts::default())
        });
        let u = g.uniform(&[[0.0, 0.0, window[0] as f32, window[1] as f32, r, 1.0, 0.0, 0.0f32]]);
        p.set_viewport(0.0, 0.0, window[0] as f32, window[1] as f32, 0.0, 1.0);
        p.set_pipeline(pipe);
        p.set_bind_group(0, &g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding()]), &[]);
        let k = (r.ceil() as u32 + 1).min(window[0] / 2).min(window[1] / 2).max(1);
        for (x, y) in [(0, 0), (window[0] - k, 0), (0, window[1] - k), (window[0] - k, window[1] - k)] { p.set_scissor_rect(x, y, k, k); p.draw(0..3, 0..1); }
    }
    fn interface(&mut self, el: Option<&dyn ActiveEventLoop>, size: [u32; 2]) {
        self.fresh = false;
        let ppp = self.ppp();
        let look = (self.home.set.dark, self.home.set.calm);
        if look != self.look { theme::apply(&self.ctx, look.0); motion::set_calm(look.1); self.look = look; }
        self.bar.maximized = self.win.is_maximized();
        self.bar.full = self.win.fullscreen().is_some();
        self.bar.dropping = self.drag.as_ref().is_some_and(|d| d.1);
        let mut raw = std::mem::take(&mut self.input);
        raw.time = Some(self.time());
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32 / ppp, size[1] as f32 / ppp)));
        raw.max_texture_side = Some(self.gpu.max_size as usize);
        raw.focused = self.win.has_focus();
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        self.ctx.set_pixels_per_point(ppp);
        let (home, bar) = (&mut self.home, &mut self.bar);
        let out = self.ctx.run_ui(raw, |ui| home.show(ui, bar));
        let g = self.gpu.clone();
        for (id, d) in &out.textures_delta.set { for d in d { self.paint.update_texture(&g.device, &g.queue, *id, d); } }
        self.jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        self.screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: ppp };
        for id in &out.textures_delta.free { self.paint.free_texture(id); }
        if let Some(v) = out.viewport_output.get(&egui::ViewportId::ROOT) {
            if v.repaint_delay.is_zero() { self.fresh = true; self.win.request_redraw(); self.again = None; }
            else { self.again = Instant::now().checked_add(v.repaint_delay).filter(|_| v.repaint_delay < Duration::from_secs(3600)); }
        }
        let c = self.edge().map_or(icon_of(out.platform_output.cursor_icon), |d| CursorIcon::from(d));
        if self.cursor != Some(c) { self.win.set_cursor(Cursor::Icon(c)); self.cursor = Some(c); }
        for c in out.platform_output.commands { if let (egui::OutputCommand::CopyText(t), Some(el)) = (c, el) { copy_text(el, t); } }
        self.typing(out.platform_output.ime.map(|i| i.cursor_rect), ppp);
        let b = std::mem::take(&mut self.bar);
        self.bar = Win { maximized: b.maximized, full: b.full, ..Win::default() };
        if b.drag { self.input.events.push(egui::Event::PointerButton { pos: self.pos(), button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }); self.pressed.clear(); let _ = self.win.drag_window(); }
        if b.min { self.win.set_minimized(true); }
        if b.max { self.win.set_maximized(!self.win.is_maximized()); }
        if b.close { self.home.quit = true; }
        if let (Some(c), Some(el)) = (b.copy, el) { match c { Copied::Text(t) => copy_text(el, t), Copied::Picture(p) => copy_picture(el, p.w, p.h, &p.px) } }
        if let Some((p, d)) = b.smock {
            #[cfg(target_os = "linux")]
            { use winit::platform::startup_notify::WindowExtStartupNotify; let _ = self.win.request_activation_token(); }
            self.smock = Some((p, d, Instant::now() + Duration::from_millis(if cfg!(windows) { 0 } else { 500 })));
        }
        if let (true, Some(el)) = (b.paste, el) { self.fetch(el, false); }
    }
    /// Turns the input method on only while a text field has the focus, so that it never swallows a shortcut.
    fn typing(&mut self, r: Option<egui::Rect>, ppp: f32) {
        let data = |r: egui::Rect| ImeRequestData::default().with_cursor_area(PhysicalPosition::new(r.left() * ppp, r.top() * ppp).into(), PhysicalSize::new(1.0, r.height() * ppp).into());
        match (r, self.ime) {
            (Some(r), false) => { if let Some(q) = ImeEnableRequest::new(ImeCapabilities::new().with_cursor_area(), data(r)) { let _ = self.win.request_ime_update(ImeRequest::Enable(q)); } self.ime = true; }
            (Some(r), true) => { let _ = self.win.request_ime_update(ImeRequest::Update(data(r))); }
            (None, true) => { let _ = self.win.request_ime_update(ImeRequest::Disable); self.ime = false; }
            _ => {}
        }
    }

    /// Near the border the window can be made larger.
    fn edge(&self) -> Option<ResizeDirection> {
        if self.bar.maximized || self.bar.full { return None; }
        let s = self.win.surface_size();
        let k = 5.0 * self.ppp();
        let (l, r, t, b) = (self.at.x < k, self.at.x > s.width as f32 - k, self.at.y < k, self.at.y > s.height as f32 - k);
        use ResizeDirection as D;
        Some(match (l, r, t, b) { (true, _, true, _) => D::NorthWest, (_, true, true, _) => D::NorthEast, (true, _, _, true) => D::SouthWest, (_, true, _, true) => D::SouthEast, (true, ..) => D::West, (_, true, ..) => D::East, (_, _, true, _) => D::North, (_, _, _, true) => D::South, _ => return None })
    }
    fn full_screen(&mut self) { let on = self.win.fullscreen().is_some(); self.win.set_fullscreen((!on).then_some(winit::monitor::Fullscreen::Borderless(None))); }
    fn pos(&self) -> egui::Pos2 { let k = self.ppp(); egui::pos2(self.at.x / k, self.at.y / k) }
    fn egui_mods(&self) -> egui::Modifiers { let m = self.mods; egui::Modifiers { alt: m.alt_key(), ctrl: m.control_key(), shift: m.shift_key(), mac_cmd: false, command: m.control_key() } }

    fn event(&mut self, el: &dyn ActiveEventLoop, e: WindowEvent) {
        match e {
            WindowEvent::RedrawRequested => self.frame(Some(el)),
            WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. } | WindowEvent::ThemeChanged(_) => self.touch(),
            WindowEvent::ActivationTokenDone { token, .. } => if let Some((p, d, _)) = self.smock.take() { self.home.open_smock(p, d, Some(token.into_raw())); },
            WindowEvent::CloseRequested => self.home.quit = true,
            WindowEvent::Focused(on) => { if !on { self.pressed.clear(); self.mods = ModifiersState::empty(); self.input.events.push(egui::Event::PointerGone); } else { self.home.woke(); } self.input.events.push(egui::Event::WindowFocused(on)); self.touch(); }
            WindowEvent::ModifiersChanged(m) => { self.mods = m.state(); let m = self.egui_mods(); self.input.events.push(egui::Event::ModifiersChanged(m)); self.touch(); }
            WindowEvent::PointerMoved { position, .. } => { self.at = at(position); let p = self.pos(); if let Some(egui::Event::PointerMoved(l)) = self.input.events.last_mut() { *l = p; } else { self.input.events.push(egui::Event::PointerMoved(p)); } self.touch(); }
            WindowEvent::PointerEntered { position, .. } => { self.at = at(position); self.cursor = None; self.touch(); }
            WindowEvent::PointerLeft { kind, .. } => { if cfg!(windows) && matches!(kind, PointerKind::TabletTool(_)) { return; } self.input.events.push(egui::Event::PointerGone); self.touch(); }
            WindowEvent::PointerButton { state, position, button, .. } => {
                use egui::PointerButton as B;
                let (n, b) = match button {
                    ButtonSource::Mouse(m) => match m { MouseButton::Left => (0, B::Primary), MouseButton::Middle => (1, B::Middle), MouseButton::Right => (2, B::Secondary), _ => return },
                    ButtonSource::Touch { .. } => (0, B::Primary),
                    ButtonSource::TabletTool { button, .. } => match button { TabletToolButton::Contact => (3, B::Primary), TabletToolButton::Barrel => (4, B::Middle), _ => (5, B::Secondary) },
                    _ => return,
                };
                self.at = at(position);
                let down = state == ElementState::Pressed;
                if down && b == B::Primary && let Some(d) = self.edge() { let _ = self.win.drag_resize_window(d); return; }
                if down { if !self.pressed.contains(&n) { self.pressed.push(n); } } else { let l = self.pressed.len(); self.pressed.retain(|x| *x != n); if l == self.pressed.len() { return; } }
                let (pos, modifiers) = (self.pos(), self.egui_mods());
                self.input.events.push(egui::Event::PointerMoved(pos));
                self.input.events.push(egui::Event::PointerButton { pos, button: b, pressed: down, modifiers });
                self.touch();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (d, fine) = match delta { MouseScrollDelta::LineDelta(x, y) => (vec2(x, y), false), MouseScrollDelta::PixelDelta(p) => (vec2(p.x as f32, p.y as f32) / self.ppp(), true), _ => return };
                self.input.events.push(egui::Event::MouseWheel { unit: if fine { egui::MouseWheelUnit::Point } else { egui::MouseWheelUnit::Line }, delta: egui::vec2(d.x, d.y), phase: egui::TouchPhase::Move, source: if fine { egui::MouseWheelSource::Trackpad } else { egui::MouseWheelSource::Wheel }, modifiers: self.egui_mods() });
                self.touch();
            }
            WindowEvent::PinchGesture { delta, .. } => { self.input.events.push(egui::Event::Zoom((delta as f32).exp())); self.touch(); }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => { if !(is_synthetic && event.state == ElementState::Pressed) { self.key(el, event); } self.touch(); }
            WindowEvent::Ime(i) => {
                let chars = |t: &str, a: usize| t.char_indices().take_while(|c| c.0 < a).count();
                self.input.events.push(match i { Ime::Preedit(t, r) => egui::Event::Ime(egui::ImeEvent::Preedit { active_range_chars: r.map(|(a, b)| chars(&t, a)..chars(&t, b)), text: t }), Ime::Commit(t) => egui::Event::Ime(egui::ImeEvent::Commit(t)), Ime::DeleteSurrounding { before_bytes, after_bytes } => egui::Event::Ime(egui::ImeEvent::DeleteSurrounding { before_chars: before_bytes, after_chars: after_bytes }), _ => return });
                self.touch();
            }
            WindowEvent::DragEntered { id, .. } => { let good = el.data_transfer(id).is_ok_and(|d| d.has_type(&TypeHint::UriList)); let _ = el.set_valid_dnd_actions(id, if good { &[DndAction::Copy] } else { &[] }); self.drag = Some((id, good)); self.touch(); }
            WindowEvent::DragPosition { id, .. } => { let _ = el.set_valid_dnd_actions(id, &[DndAction::Copy]); }
            WindowEvent::DragLeft { .. } => { self.drag = None; self.touch(); }
            WindowEvent::DragDropped { id, .. } => { let _ = el.fetch_data_transfer(id, &TypeHint::UriList); if let Some(d) = &mut self.drag { d.1 = false; } self.touch(); }
            WindowEvent::DataTransferReceived { value, .. } => {
                let files = |v: &dyn winit::data_transfer::TypedData| v.try_as_uris().map(|u| u.iter().map(|u| u.to_string()).collect::<Vec<_>>()).unwrap_or_default();
                if self.drag.take().is_some() { self.home.dropped(files(&*value)); } else { match self.paste.take() { Some(Paste::Text) => if let Ok(s) = value.try_as_string() { self.input.events.push(egui::Event::Paste(s)); }, Some(Paste::Files) => self.home.dropped(files(&*value)), Some(Paste::Picture) => if let Ok(d) = value.try_as_bytes() { self.home.pasted(d.to_vec()); }, None => {} } }
                self.touch();
            }
            _ => {}
        }
    }
    fn key(&mut self, el: &dyn ActiveEventLoop, e: KeyEvent) {
        let down = e.state == ElementState::Pressed;
        let ctrl = self.mods.control_key();
        if e.logical_key == Key::Named(NamedKey::F11) && down && !e.repeat { self.full_screen(); return; }
        if let Some(k) = egui_key(&e) { self.input.events.push(egui::Event::Key { key: k, physical_key: None, pressed: down, repeat: e.repeat, modifiers: self.egui_mods() }); }
        if !down { return; }
        let typing = self.ctx.egui_wants_keyboard_input();
        if ctrl { match e.key_without_modifiers.as_ref() { Key::Character("c") => self.input.events.push(egui::Event::Copy), Key::Character("x") if typing => self.input.events.push(egui::Event::Cut), Key::Character("v") => self.fetch(el, typing), _ => {} } }
        else if let Some(t) = &e.text { let s: String = t.chars().filter(|c| !c.is_control()).collect(); if !s.is_empty() { self.input.events.push(egui::Event::Text(s)); } }
    }
    /// Asks for what is on the clipboard; it comes in a moment later.
    fn fetch(&mut self, el: &dyn ActiveEventLoop, text: bool) {
        let Ok(Some(id)) = el.clipboard() else { return };
        let Ok(d) = el.data_transfer(id) else { return };
        let png = TypeHint::Image { extension_hint: Some("png") };
        let (t, p) = if d.has_type(&png) { (png, Paste::Picture) } else if d.has_type(&TypeHint::UriList) { (TypeHint::UriList, Paste::Files) } else if text { (TypeHint::Plaintext, Paste::Text) } else { return };
        drop(d);
        if el.fetch_data_transfer(id, &t).is_ok() { self.paste = Some(p); }
    }
}
