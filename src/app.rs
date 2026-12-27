//! What the app does and shows: the library, a search in it, one picture, a board.
use crate::{board::{self, Board}, desk, host, i18n::{self, tr}, pic, pics::{From as Src, Pics}, shelf::{self, Item, Look, Looks, Meta, Shelf}, studio::{Settings, Wake}, ui::{self, icons, motion, theme::*, widgets::*}, words::{self, Reading}};
use egui::{Align2, Color32, Id, Order, Painter, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};

#[derive(Default)]
pub struct Win { pub maximized: bool, pub full: bool, pub min: bool, pub max: bool, pub close: bool, pub drag: bool, pub dropping: bool, pub copy: Option<Copied>, pub paste: bool, /// Smock, and the board to open in it.
    pub smock: Option<(PathBuf, PathBuf)> }
pub enum Copied { Text(String), Picture(pic::Pic) }
pub enum News { Words(String, Vec<Vec<f32>>), NoModel, Added(usize, usize, Option<String>, Vec<String>), Changed, Chosen(Option<PathBuf>), Library(Option<PathBuf>), Joined(Result<(Vec<&'static str>, PathBuf), String>), Bad(String) }
#[derive(Clone)]
pub enum Act { Undo(Vec<String>), Board(String) }
struct Toast { text: String, bad: bool, act: Option<(&'static str, Act)>, born: Instant }
#[derive(Clone, Copy, PartialEq)]
enum Page { None, Settings, Chrome }

/// One picture, large. It grows out of its place among the others and goes back there.
pub struct Viewer { pub id: String, pub start: Rect, pub at: Instant, pub leaving: bool, pub zoom: f32, pub pan: Vec2, pub flip: bool, pub grey: bool, pub grid: u8, pub pick: bool, pub info: bool, pub slide: f32 }
pub struct Table { pub b: Board, pub pan: Vec2, pub zoom: f32, pub fit: bool, pub sel: HashSet<usize>, pub undo: Vec<Vec<board::Placed>>, pub hold: Hold, pub grid: u8, pub grey: bool, pub pick: bool, pub at: Instant, name: String, /// Where things were before they were put in order, to glide from there.
    pub was: Option<Was> }
pub struct Was { pub items: Vec<board::Placed>, pub pan: Vec2, pub zoom: f32, pub at: Instant }
impl Table {
    /// Keeps what is there now: to undo, and to glide from.
    pub fn keep(&mut self) { self.undo.push(self.b.items.clone()); self.glide(); }
    pub fn glide(&mut self) { self.was = Some(Was { items: self.b.items.clone(), pan: self.pan, zoom: self.zoom, at: Instant::now() }); }
}
#[derive(Clone, PartialEq)]
pub enum Hold { None, Move(Vec2), Size(usize, f32, f32), Pan, Marquee(Pos2) }

pub struct App {
    pub set: Settings, pub quit: bool, pub shelf: Shelf, pub looks: Looks, boards: Vec<Board>, pub pics: Pics,
    q: String, asked: String, reading: Option<Reading>, vecs: Vec<Vec<f32>>, told: String, tone: Option<[u8; 3]>, like: Option<String>, focus: bool,
    list: Vec<String>, sure: usize, stale: bool, place: Vec<[f32; 4]>, tall: f32, wide: f32, high: f32, top: bool,
    shown: HashMap<String, Rect>, from: HashMap<String, Rect>, moved: Option<Instant>, scroll: f32,
    chosen: HashSet<String>, anchor: Option<String>, carry: Option<Vec<String>>,
    pub view: Option<Viewer>, pub table: Option<Table>, pub round: Option<ui::practice::Round>,
    toasts: Vec<Toast>, page: Page, joined: Option<Result<(Vec<&'static str>, PathBuf), String>>, model: bool, busy: (usize, usize), hue: f32,
    news: mpsc::Receiver<News>, tell: mpsc::Sender<News>, wake: Wake, ask: mpsc::Sender<String>, max: u32, seen_chrome: bool, bg: Vec<f32>,
}
const BAR: f32 = 60.0;
const EDGE: f32 = 18.0;
const GAP: f32 = 10.0;

impl App {
    pub fn new(set: Settings, wake: Wake, max: u32) -> Self {
        i18n::set(set.lang);
        let (tell, news) = mpsc::channel();
        let root = set.root();
        let mut late = vec![];
        let shelf = Shelf::open(&root).unwrap_or_else(|e| { late.push(e); Shelf::open(&std::env::temp_dir().join("tearsheet-spare")).expect("no place for pictures") });
        let looks = Looks::open(&shelf.root);
        let (ask, asks) = mpsc::channel::<String>();
        {
            // Reads what is being searched for. Only the newest wish counts.
            let (tell, wake) = (tell.clone(), wake.clone());
            std::thread::spawn(move || {
                let mut eyes = None;
                while let Ok(mut q) = asks.recv() {
                    while let Ok(n) = asks.try_recv() { q = n; }
                    if eyes.is_none() { eyes = crate::eyes::Eyes::open(&shelf::model()).ok().filter(|e| e.dims() == shelf::DIMS); }
                    let n = match &eyes { None => News::NoModel, Some(e) => {
                        let mean = |t: &[String]| { let v = e.read(t); let mut m = vec![0.0; shelf::DIMS]; for v in &v { for (a, b) in m.iter_mut().zip(v) { *a += b; } } crate::eyes::unit(&mut m); m };
                        if q == "\0" { News::Words(q, vec![mean(&["a photo", "a picture", "something", "an image of a thing"].map(String::from))]) } else { let v = q.split('\n').map(|s| mean(&words::ways(s))).collect(); News::Words(q, v) }
                    } };
                    if tell.send(n).is_err() { return; }
                    wake();
                }
            });
        }
        let _ = ask.send("\0".into());
        let mut a = Self {
            boards: board::all(&shelf.root), pics: Pics::new(wake.clone()), quit: false, looks, q: String::new(), asked: String::new(), reading: None, vecs: vec![], told: String::new(), tone: None, like: None, focus: false,
            list: vec![], sure: 0, stale: true, place: vec![], tall: set.tall, wide: 0.0, high: 0.0, top: false, shown: HashMap::new(), from: HashMap::new(), moved: None, scroll: 0.0,
            chosen: HashSet::new(), anchor: None, carry: None, view: None, table: None, round: None, toasts: vec![], page: Page::None, joined: None, model: true, busy: (0, 0), hue: 0.08, news, tell, wake, ask, max, seen_chrome: host::seen(), bg: vec![], shelf, set,
        };
        for e in late { a.say(format!("{} {e}", tr("The library can't be opened:")), true, None); }
        a.work();
        a.watch();
        a.shelf.sweep();
        // Browsers must know where the app is, also after it moved.
        std::thread::spawn(|| { let _ = put_extension(); if std::env::var_os("TEARSHEET_ALONE").is_none() { let _ = host::join(); } });
        a
    }
    fn send(&self) -> impl Fn(News) + Send + 'static { let (t, w) = (self.tell.clone(), self.wake.clone()); move |n| { let _ = t.send(n); w(); } }
    /// Notices what Chrome's helper and the worker write.
    fn watch(&self) {
        let send = self.send();
        let looks = desk::data().join("looks").join(&pic::mark(self.shelf.root.to_string_lossy().as_bytes())[..12]).join("looks.bin");
        let files = [self.shelf.root.join(".tearsheet/list.jsonl"), looks, board::dir(&self.shelf.root)];
        let alive = std::sync::Arc::downgrade(&self.wake);
        std::thread::spawn(move || {
            let look = || files.each_ref().map(|f| std::fs::metadata(f).ok().map(|m| (m.len(), m.modified().ok())));
            let mut last = look();
            while alive.strong_count() > 0 { std::thread::sleep(Duration::from_millis(400)); let n = look(); if n != last { last = n; send(News::Changed); } }
        });
    }
    fn work(&self) { if self.shelf.items.iter().any(|i| self.looks.all.get(&i.id).is_none_or(|l| l.seen.is_none())) { shelf::start_work(&self.shelf.root); } }
    pub fn woke(&mut self) { self.seen_chrome = host::seen(); }
    pub fn say(&mut self, text: impl Into<String>, bad: bool, act: Option<(&'static str, Act)>) { let text = text.into(); self.toasts.retain(|t| t.text != text); self.toasts.push(Toast { text, bad, act, born: Instant::now() }); if self.toasts.len() > 3 { self.toasts.remove(0); } }

    /// Takes in what came from other threads. True when there is something new to show.
    pub fn news(&mut self) -> bool {
        let all: Vec<News> = self.news.try_iter().collect();
        for n in all { match n {
            News::Words(q, v) => if q == "\0" { self.bg = v.into_iter().next().unwrap_or_default(); self.stale = true; } else if q == self.told { self.vecs = v; self.stale = true; },
            News::NoModel => self.model = false,
            News::Changed => {
                self.seen_chrome = host::seen();
                if self.shelf.refresh() { self.stale = true; }
                if self.looks.refresh() && (!self.asked.is_empty() || self.tone.is_some() || self.like.is_some()) { self.stale = true; }
                self.boards = board::all(&self.shelf.root);
                // Pictures that Chrome put on the open board.
                if let Some(t) = &mut self.table && t.hold == Hold::None && let Some(b) = self.boards.iter().find(|b| b.id == t.b.id) && b.changed > t.b.changed && b.items.len() > t.b.items.len() { t.b = b.clone(); }
                let all = self.shelf.items.len();
                let done = self.shelf.items.iter().filter(|i| self.looks.all.get(&i.id).is_some_and(|l| l.seen.is_some())).count();
                self.busy = (done, all);
            }
            News::Added(new, twice, bad, ids) => {
                self.shelf.refresh(); self.stale = true; self.work();
                if let Some(t) = &mut self.table { let v: Vec<&Item> = ids.iter().filter_map(|i| self.shelf.get(i)).collect(); if !v.is_empty() { t.keep(); t.b.add(&v); t.fit = true; } self.save_board(); }
                let text = match (new, twice) { (0, 0) => String::new(), (0, 1) => tr("Already in your library").into(), (0, n) => format!("{n} {}", tr("pictures were already here")), (1, 0) => tr("Added").into(), (n, 0) => format!("{} {n}", tr("Pictures added:")), (n, t) => format!("{} {n}. {} {t}", tr("Pictures added:"), tr("Already here:")) };
                if !text.is_empty() { self.say(text, false, None); }
                if let Some(b) = bad { self.say(b, true, None); }
            }
            News::Chosen(p) => if let Some(p) = p { self.take_in(vec![p]); },
            News::Library(p) => if let Some(p) = p.and_then(|p| p.parent().map(Path::to_path_buf)) { self.move_to(p); },
            News::Joined(r) => self.joined = Some(r),
            News::Bad(e) => self.say(e, true, None),
        } }
        true
    }
    fn move_to(&mut self, p: PathBuf) { match Shelf::open(&p) { Ok(s) => { self.set.library = Some(p); self.looks = Looks::open(&s.root); self.shelf = s; self.boards = board::all(&self.shelf.root); self.shown.clear(); self.stale = true; self.work(); self.watch(); self.say(tr("This folder is your library now"), false, None); } Err(e) => self.say(e, true, None) } }

    // ---- pictures coming in ----

    pub fn take_in(&mut self, files: Vec<PathBuf>) {
        let (send, root) = (self.send(), self.shelf.root.clone());
        std::thread::spawn(move || {
            let mut all = vec![];
            let mut dirs: Vec<PathBuf> = vec![];
            let fits = |p: &Path| p.extension().is_some_and(|e| pic::ENDINGS.contains(&e.to_string_lossy().to_lowercase().as_str()));
            let mut wrong = None;
            for p in files { if p.is_dir() { if root.starts_with(&p) || p.starts_with(&root) { wrong = Some(i18n_shared("That folder is the library itself")); } else { dirs.push(p); } } else if fits(&p) { all.push(p); } else { wrong = Some(format!("{}: {}", p.file_name().unwrap_or_default().to_string_lossy(), i18n_shared("only JPEG, PNG, WebP and GIF pictures can come in"))); } }
            while let Some(d) = dirs.pop() { let mut v: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect(); v.sort(); for p in v { if p.is_dir() { dirs.push(p); } else if fits(&p) { all.push(p); } } }
            let (mut new, mut twice, mut ids) = (0, 0, vec![]);
            match Shelf::open(&root) {
                Ok(mut s) => for p in all { match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|d| s.add(&d, Meta { title: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), ..Default::default() })) { Ok(a) => { if a.twice { twice += 1; } else { new += 1; } ids.push(a.id); } Err(e) => wrong = Some(format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy())) } },
                Err(e) => wrong = Some(e),
            }
            send(News::Added(new, twice, wrong, ids));
        });
    }
    /// What was let go over the window: files, or addresses from a browser.
    pub fn dropped(&mut self, uris: Vec<String>) {
        if self.carry.take().is_some() { return; }
        let f: Vec<PathBuf> = uris.iter().filter_map(|u| desk::path_of(u)).collect();
        if f.is_empty() { if uris.iter().any(|u| u.starts_with("http")) { self.say(tr("To save from a web page, press Alt+S there"), true, None); } } else { self.take_in(f); }
    }
    pub fn pasted(&mut self, d: Vec<u8>) { let r = self.shelf.add(&d, Meta { title: tr("Pasted").into(), ..Default::default() }); self.added(r); }
    fn added(&mut self, r: Result<shelf::Added, String>) { let _ = self.tell.send(match r { Ok(a) => News::Added(!a.twice as usize, a.twice as usize, None, vec![a.id]), Err(e) => News::Bad(e) }); self.news(); }
    fn choose(&self) { let send = self.send(); let a = desk::Ask { title: tr("Add pictures").into(), save: false, kinds: vec![(tr("Pictures").into(), pic::ENDINGS.to_vec())], name: String::new(), dir: None }; std::thread::spawn(move || send(News::Chosen(desk::choose(&a)))); }
    fn capture(&self) { let send = self.send(); let bad = tr("The screen could not be captured"); std::thread::spawn(move || match desk::capture() { Ok(p) => send(News::Chosen(p)), Err(_) => send(News::Bad(bad.into())) }); }

    // ---- finding ----

    fn searching(&self) -> bool { !self.asked.is_empty() || self.tone.is_some() || self.like.is_some() }
    fn typed(&mut self) {
        let q = self.q.trim().to_string();
        if q == self.asked { return; }
        self.asked = q.clone();
        self.reading = words::english(&q);
        let mut w = vec![];
        if let Some(r) = &self.reading && !r.english.is_empty() { w.push(r.english.clone()); }
        if !q.is_empty() && self.reading.as_ref().is_none_or(|r| !r.sure) { w.push(q); }
        let w = w.join("\n");
        if w != self.told { self.told = w.clone(); self.vecs.clear(); if !w.is_empty() { let _ = self.ask.send(w); } }
        self.stale = true; self.top = true;
    }
    fn sort_out(&mut self) {
        self.stale = false;
        let mut new: Vec<String>;
        if !self.searching() { new = self.shelf.items.iter().rev().map(|i| i.id.clone()).collect(); self.sure = new.len(); }
        else {
            let bare = words::bare(&self.asked);
            let parts: Vec<&str> = bare.split_whitespace().collect();
            let tone = self.tone.map(pic::lab);
            let like = self.like.as_ref().and_then(|i| self.looks.all.get(i)?.seen.as_ref()).map(|v| shelf::large(v));
            let score = |i: &Item| -> f32 {
                let l: Option<&Look> = self.looks.all.get(&i.id);
                let mut s = 0.0;
                if !parts.is_empty() {
                    let t = words::bare(&format!("{} {} {}", i.meta.title, i.meta.artist, i.meta.source));
                    let named = parts.iter().all(|p| t.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(p)));
                    let seen = l.and_then(|l| l.seen.as_ref()).filter(|_| !self.vecs.is_empty()).map(|v| self.vecs.iter().map(|q| shelf::near(v, q)).fold(f32::MIN, f32::max) - if self.bg.is_empty() { 0.2 } else { shelf::near(v, &self.bg) });
                    s += match (named, seen) { (true, v) => 0.12 + v.unwrap_or(0.0).max(0.0), (false, Some(v)) => v, _ => -1.0 };
                }
                if let Some(q) = &like { s += if self.like.as_ref() == Some(&i.id) { 9.0 } else { l.and_then(|l| l.seen.as_ref()).map_or(-1.0, |v| (shelf::near(v, q) - 0.5) * 0.4) }; }
                if let Some(t) = tone { let k = l.map_or(0.0, |l| l.tones.iter().filter(|c| c.1 > 0).map(|(c, n)| { let c = pic::lab(*c); let d = ((c[0] - t[0]).powi(2) * 0.35 + (c[1] - t[1]).powi(2) + (c[2] - t[2]).powi(2)) / 400.0; (-d).exp() * (*n as f32 / 255.0).sqrt() }).fold(0.0, f32::max)); s += if parts.is_empty() && like.is_none() { k * 0.2 - 0.06 } else { (k - 0.5) * 0.1 }; }
                s
            };
            let mut v: Vec<(f32, &Item)> = self.shelf.items.iter().rev().map(|i| (score(i), i)).filter(|s| s.0 > -0.5).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            let best = v.iter().map(|s| s.0).find(|s| *s < 5.0).unwrap_or(0.0);
            // Those that stand out: nearer to the best one than to what is usual here for this search.
            let usual = v.get(v.len() / 2).map_or(0.0, |s| s.0);
            let line = usual + (best - usual) * 0.55;
            self.sure = if v.len() < 12 && best < 0.02 || best - usual < 0.022 { 0 } else { v.iter().take_while(|s| s.0 >= line).count() };
            new = v.into_iter().take((self.sure + 40).max(60)).map(|s| s.1.id.clone()).collect();
        }
        new.dedup();
        if new != self.list { self.list = new; self.set_out(true); }
        self.chosen.retain(|c| self.shelf.get(c).is_some());
    }
    /// Gives every picture its place. The ones on the screen glide there.
    fn set_out(&mut self, glide: bool) {
        let shape = |ids: &[String]| -> Vec<f32> { ids.iter().map(|i| self.shelf.get(i).map_or(1.0, |i| i.w as f32 / i.h.max(1) as f32)).collect() };
        let n = self.sure.min(self.list.len());
        let (mut a, h) = board::justify(&shape(&self.list[..n]), self.wide, self.tall, GAP);
        self.high = h;
        if n < self.list.len() { let y = if n == 0 { 40.0 } else { h + 54.0 }; let (b, h2) = board::justify(&shape(&self.list[n..]), self.wide, self.tall * 0.8, GAP); a.extend(b.into_iter().map(|r| [r[0], r[1] + y, r[2], r[3]])); self.high = y + h2; }
        self.place = a;
        if glide && !motion::calm() { self.from = std::mem::take(&mut self.shown); self.moved = Some(Instant::now()); }
    }
    fn clear(&mut self) { self.q.clear(); self.tone = None; self.like = None; self.typed(); self.stale = true; self.top = true; }

    // ---- boards ----

    fn save_board(&mut self) { if let Some(t) = &mut self.table { if let Err(e) = t.b.save(&self.shelf.root) { let e = format!("{} {e}", tr("The board could not be saved:")); self.say(e, true, None); } else { self.boards = board::all(&self.shelf.root); } } }
    fn open_board(&mut self, b: Board) { self.chosen.clear(); self.table = Some(Table { name: b.name.clone(), b, pan: Vec2::ZERO, zoom: 1.0, fit: true, sel: HashSet::new(), undo: vec![], hold: Hold::None, grid: 0, grey: false, pick: false, at: Instant::now(), was: None }); }
    fn gather(&mut self, id: Option<&str>, ids: &[String]) {
        let root = self.shelf.root.clone();
        let mut b = match id.and_then(|i| self.boards.iter().find(|b| b.id == i)) { Some(b) => b.clone(), None => Board::new(&root, &format!("{} {}", tr("Board"), self.boards.len() + 1)) };
        let v: Vec<&Item> = self.list.iter().filter(|i| ids.contains(i)).filter_map(|i| self.shelf.get(i)).collect();
        b.add(&v);
        if let Err(e) = b.save(&root) { self.say(e, true, None); return; }
        self.boards = board::all(&root);
        self.chosen.clear();
        if id.is_none() { self.open_board(b); } else { self.say(format!("{} {}", tr("Added to"), b.name), false, Some(("Open", Act::Board(b.id)))); }
    }
    fn to_smock(&mut self, win: &mut Win) {
        let Some(t) = &self.table else { return };
        match board::smock() {
            Ok(p) => { win.smock = Some((p, t.b.path.clone())); self.say(tr("Opening in Smock"), false, None); }
            Err(true) => self.say(tr("This Smock doesn't know boards yet. Install Smock 0.2.0 or newer"), true, None),
            Err(false) => self.say(tr("Smock isn't installed on this computer"), true, None),
        }
    }
    fn act(&mut self, a: Act) { match a { Act::Undo(v) => { if let Err(e) = self.shelf.restore(&v) { self.say(e, true, None); } self.stale = true; } Act::Board(i) => if let Some(b) = self.boards.iter().find(|b| b.id == i).cloned() { self.view = None; self.open_board(b); } } }
    fn delete(&mut self, v: Vec<String>) {
        if v.is_empty() { return; }
        match self.shelf.remove(&v) { Ok(()) => { let t = if v.len() == 1 { tr("Picture removed").to_string() } else { format!("{} {}", tr("Pictures removed:"), v.len()) }; self.say(t, false, Some(("Undo", Act::Undo(v)))); } Err(e) => self.say(e, true, None) }
        self.chosen.clear(); self.stale = true;
    }

    // ---- showing ----

    /// Draws a picture into a place, with what is there of it so far.
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, p: &Painter, id: &str, r: Rect, uv: Rect, round: f32, alpha: f32, grey: bool, sharp: f32) {
        let k = p.pixels_per_point();
        let Some(i) = self.shelf.get(id) else { return };
        let file = self.shelf.path(i);
        let look = self.looks.all.get(id);
        let tone = look.map_or(theme().raised, |l| { let c = l.tones[0].0; let c = if grey { [crate::pics::gray(c); 3] } else { c }; Color32::from_rgb(c[0], c[1], c[2]) });
        let looks = &self.looks;
        // Along its longer side, when all of it is shown.
        let side = r.width().max(r.height()) / uv.width().abs().min(1.0) * k * sharp;
        let (under, over) = self.pics.get(id, side, grey, |small| if small && look.is_some() { looks.thumb(id).map(Src::Thumb) } else { Some(Src::File(file)) });
        let put = |t, a: f32| { let mut s = egui::epaint::RectShape::filled(r, round, Color32::WHITE.gamma_multiply(a * alpha)); s = s.with_texture(t, uv); p.add(s); };
        let age = over.map_or(0.0, |o| if motion::calm() { 1.0 } else { (o.1 / 0.18).min(1.0) });
        if age < 1.0 { if let Some(u) = under { put(u, 1.0); } else { p.rect_filled(r, round, tone.gamma_multiply(alpha * 0.85)); } if over.is_some() { p.ctx().request_repaint(); } }
        if let Some(o) = over { put(o.0, age); }
    }

    pub fn show(&mut self, ui: &mut Ui, win: &mut Win) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let t = theme();
        self.pics.tick(&ctx);
        if i18n::now() != self.set.lang { i18n::set(self.set.lang); }
        ui.painter().rect_filled(full, 0.0, t.table);
        self.keys(&ctx, win);
        if self.stale { self.sort_out(); }
        let rest = Rect::from_min_max(full.min + vec2(0.0, BAR), full.max);
        if self.table.is_some() { ui::table::show(self, ui, rest, win); } else { self.grid(ui, rest); }
        self.bar(ui, Rect::from_min_size(full.min, vec2(full.width(), BAR)), win);
        if self.table.is_none() { self.tray(&ctx, full); }
        if self.view.is_some() { ui::viewer::show(self, ui, full, win); }
        if self.round.is_some() { ui::practice::show(self, &ctx, full, win); }
        self.pages(&ctx, full);
        self.toasts(&ctx, full);
        if win.dropping {
            let k = motion::enter(&ctx, Id::unique("drop"), 0.0, 0.16);
            let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("drop")));
            p.rect_filled(full, 0.0, t.table.gamma_multiply(0.8 * k));
            icons::DOWNLOAD.paint(&p, full.center() - vec2(0.0, 24.0 + 10.0 * (1.0 - k)), 40.0, false, t.text.gamma_multiply(k));
            p.text(full.center() + vec2(0.0, 24.0), Align2::CENTER_CENTER, tr("Let go to add"), bold(17.0), t.text.gamma_multiply(k));
        }
        if !win.maximized && !win.full { ctx.layer_painter(egui::LayerId::new(Order::Debug, Id::unique("edge"))).rect_stroke(full, 12.0, egui::Stroke::new(1.0, t.line), egui::StrokeKind::Inside); }
    }

    fn keys(&mut self, ctx: &egui::Context, win: &mut Win) {
        use egui::Key as K;
        if self.round.is_some() { self.quit |= ctx.input(|i| i.modifiers.ctrl && i.key_pressed(K::Q)); return; }
        let typing = ctx.egui_wants_keyboard_input();
        let (hit, ctrl) = ctx.input(|i| (i.events.iter().filter_map(|e| match e { egui::Event::Key { key, pressed: true, .. } => Some(*key), _ => None }).collect::<Vec<_>>(), i.modifiers.ctrl));
        for k in hit {
            match (k, ctrl) {
                (K::Q, true) => self.quit = true,
                (K::Comma, true) => self.page = Page::Settings,
                (K::F, true) if self.table.is_none() => { self.view = None; self.focus = true; }
                (K::O, true) => self.choose(),
                (K::Escape, _) => {
                    if self.page != Page::None { self.page = Page::None; } else if let Some(v) = &mut self.view { if v.pick { v.pick = false; } else if !v.leaving { v.leaving = true; v.at = Instant::now(); } } else if let Some(t) = &mut self.table { if t.pick { t.pick = false; } else if !t.sel.is_empty() { t.sel.clear(); } else if !typing { self.table = None; self.stale = true; } } else if !self.chosen.is_empty() { self.chosen.clear(); } else if self.searching() || !self.q.is_empty() { self.clear(); }
                }
                _ if typing || self.page != Page::None || self.view.is_some() || self.table.is_some() => {}
                (K::Delete, _) => { let v = self.list.iter().filter(|i| self.chosen.contains(*i)).cloned().collect(); self.delete(v); }
                (K::A, true) => self.chosen = self.list.iter().take(self.sure).cloned().collect(),
                (K::C, true) => { let id = self.chosen.iter().next().cloned().filter(|_| self.chosen.len() == 1); if let Some(p) = id.and_then(|i| self.shelf.get(&i).map(|i| self.shelf.path(i))).and_then(|p| std::fs::read(p).ok()).and_then(|d| pic::read(&d).ok()) { win.copy = Some(Copied::Picture(p)); self.say(tr("Copied"), false, None); } }
                (K::Plus | K::Equals, true) => self.resize(1.18), (K::Minus, true) => self.resize(1.0 / 1.18),
                (K::Enter, _) => if self.chosen.len() == 1 { let id = self.chosen.iter().next().unwrap().clone(); self.look(&id); },
                _ => {}
            }
        }
        // Any letter starts a search.
        if !typing && self.page == Page::None && self.view.is_none() && self.table.is_none() && !ctrl { let t: String = ctx.input(|i| i.events.iter().filter_map(|e| match e { egui::Event::Text(t) => Some(t.as_str()), _ => None }).collect()); if t.chars().any(|c| c.is_alphanumeric()) { self.q.push_str(&t); self.focus = true; self.typed(); } }
    }
    fn resize(&mut self, k: f32) { let n = (self.tall * k).clamp(90.0, 460.0); if n != self.tall { self.tall = n; self.set.tall = n; self.set_out(true); } }
    pub fn look(&mut self, id: &str) { let start = self.shown.get(id).copied().unwrap_or(Rect::from_center_size(pos2(self.wide / 2.0, 400.0), vec2(60.0, 60.0))); self.view = Some(Viewer { id: id.into(), start, at: Instant::now(), leaving: false, zoom: 1.0, pan: Vec2::ZERO, flip: false, grey: false, grid: 0, pick: false, info: false, slide: 0.0 }); }
    pub fn beside(&self, id: &str, by: i32) -> Option<String> { let i = self.list.iter().position(|l| l == id)? as i32 + by; self.list.get(usize::try_from(i).ok()?).cloned() }
    pub fn place_of(&self, id: &str) -> Option<Rect> { self.shown.get(id).copied() }
    pub fn like(&mut self, id: &str) { self.q.clear(); self.typed(); self.tone = None; self.like = Some(id.into()); self.stale = true; self.top = true; }
    pub fn drop_one(&mut self, id: String) { self.delete(vec![id]); }
    pub fn paint(&mut self, p: &Painter, id: &str, r: Rect, uv: Rect, round: f32, alpha: f32, grey: bool, sharp: f32) { self.draw(p, id, r, uv, round, alpha, grey, sharp); }
    /// The small window before a timed round, and what it draws from: what is chosen, found, or on the board.
    pub fn practise(&mut self, from: &egui::Response) {
        if !egui::Popup::is_id_open(&from.ctx, egui::Popup::default_response_id(from)) && !from.clicked() { return; }
        let (name, ids): (&str, Vec<String>) = if let Some(t) = &self.table { (tr("From this board"), t.b.items.iter().map(|i| i.id.clone()).filter(|i| self.shelf.get(i).is_some()).collect()) }
            else if !self.chosen.is_empty() { (tr("From what is chosen"), self.chosen.iter().cloned().collect()) }
            else if self.searching() && self.sure > 0 { (tr("From what was found"), self.list[..self.sure.min(self.list.len())].to_vec()) }
            else { (tr("From the whole library"), self.shelf.items.iter().map(|i| i.id.clone()).collect()) };
        if popup_at(from, 270.0, egui::RectAlign::BOTTOM_END, |ui| ui::practice::setup(ui, &mut self.set.pace, name, ids.len())) == Some(true) {
            egui::Popup::close_all(&from.ctx);
            self.focus = false;
            from.ctx.memory_mut(|m| m.stop_text_input());
            self.round = Some(ui::practice::Round::new(ids, self.set.pace));
        }
    }
    pub fn put_on_board(&mut self, ui: &mut Ui, ids: &[String]) -> bool {
        let mut done = false;
        for b in self.boards.clone().iter().take(12) { if item(ui, Some(icons::LAYERS), &b.name, &b.items.len().to_string()).clicked() { self.gather(Some(&b.id), ids); done = true; } }
        if !self.boards.is_empty() { rule(ui); }
        if item(ui, Some(icons::PLUS), tr("New board"), "").clicked() { self.view = None; self.gather(None, ids); done = true; }
        if done { egui::Popup::close_all(ui.ctx()); }
        done
    }
    /// The colour at a place in a picture, once it has been read.
    pub fn colour(&mut self, id: &str, at: Vec2) -> Option<Color32> { let f = self.shelf.get(id).map(|i| self.shelf.path(i))?; self.pics.colour(id, at, f) }
    pub fn changed_board(&mut self) { self.save_board(); }

    fn bar(&mut self, ui: &mut Ui, r: Rect, win: &mut Win) {
        let t = theme();
        let ctx = ui.ctx().clone();
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("bar").max_rect(r));
        let ui = &mut ui;
        let hold = ui.interact(r, Id::unique("bar-hold"), Sense::click_and_drag());
        if hold.drag_started_by(egui::PointerButton::Primary) { win.drag = true; }
        if hold.double_clicked() { win.max = true; }
        // A soft edge under which the pictures slide away.
        let mut m = egui::Mesh::default();
        for (y, a) in [(r.top(), 1.0), (r.bottom() - 14.0, 1.0), (r.bottom() + 6.0, 0.0)] { for x in [r.left(), r.right()] { m.colored_vertex(pos2(x, y), t.table.gamma_multiply(a)); } }
        for i in [0, 2] { m.add_triangle(i, i + 1, i + 2); m.add_triangle(i + 1, i + 3, i + 2); }
        ui.painter().add(m);
        let y = r.center().y - 2.0;
        // The window's own buttons.
        let mut x = r.right() - 22.0;
        for (i, tip) in [(icons::X, "Close"), (icons::MAXIMIZE, "Maximize"), (icons::MINUS, "Minimize")] {
            let mut u = ui.new_child(egui::UiBuilder::new().id_salt(tip).max_rect(Rect::from_center_size(pos2(x, y), Vec2::splat(24.0))));
            if small(&mut u, i, false, "").clicked() { match tip { "Close" => win.close = true, "Maximize" => win.max = true, _ => win.min = true } }
            x -= 30.0;
        }
        x -= 10.0;
        let mut spot = |ui: &mut Ui, w: f32, name: &'static str| { let a = Rect::from_min_max(pos2(x - w, y - 17.0), pos2(x, y + 17.0)); x -= w + 6.0; ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(a).layout(egui::Layout::left_to_right(egui::Align::Center))) };
        if self.table.is_some() { let mut u = spot(ui, 170.0, "smock"); u.set_clip_rect(r); if button_w(&mut u, Some(icons::BRUSH), tr("Open in Smock"), true, Some(166.0)).clicked() { self.to_smock(win); } ui::table::bar(self, ui, Rect::from_min_max(pos2(r.left(), r.top()), pos2(x, r.bottom())), y); return; }
        if tool(&mut spot(ui, 34.0, "settings"), icons::SETTINGS, false, 34.0, tr("Settings")).clicked() { self.page = Page::Settings; }
        let add = tool(&mut spot(ui, 34.0, "add"), icons::PLUS, false, 34.0, tr("Add pictures"));
        popup_at(&add, 250.0, egui::RectAlign::BOTTOM_END, |ui| {
            let go = |ui: &mut Ui, i, n, k, f: &mut dyn FnMut()| if item(ui, Some(i), n, k).clicked() { f(); egui::Popup::close_all(ui.ctx()); };
            go(ui, icons::IMAGE, tr("Choose a picture…"), "Ctrl+O", &mut || self.choose());
            go(ui, icons::CROP, tr("Capture a part of the screen"), "", &mut || self.capture());
            go(ui, icons::COPY, tr("Paste"), "Ctrl+V", &mut || win.paste = true);
            rule(ui);
            go(ui, icons::LINK, tr("Save from Chrome…"), "Alt+S", &mut || { self.page = Page::Chrome; });
            note(ui, tr("Files and whole folders can also be dragged into the window."));
        });
        if !self.shelf.items.is_empty() { let time = tool(&mut spot(ui, 34.0, "time"), icons::TIMER, false, 34.0, tr("Timed practice")); self.practise(&time); }
        // The search, in the middle.
        let w = (r.width() * 0.5).clamp(300.0, 620.0).min(x - r.left() - 24.0);
        let c = (r.center().x - w / 2.0).max(r.left() + EDGE).min(x - w - 8.0);
        let f = Rect::from_min_size(pos2(c, y - 20.0), vec2(w, 40.0));
        let on = ctx.memory(|m| m.has_focus(Id::unique("search")));
        let k = motion::ease(&ctx, Id::unique("search-on"), on, 0.16);
        ui.painter().rect_filled(f, 20.0, t.panel.lerp_to_gamma(t.raised, k));
        ui.painter().rect_stroke(f, 20.0, egui::Stroke::new(1.0, t.line.lerp_to_gamma(t.dim, k * 0.6)), egui::StrokeKind::Inside);
        icons::SEARCH.paint(ui.painter(), pos2(f.left() + 21.0, y), 17.0, on, t.dim.lerp_to_gamma(t.text, k));
        let mut left = f.left() + 38.0;
        if let Some(id) = self.like.clone() {
            let a = Rect::from_min_size(pos2(left, y - 14.0), vec2(28.0, 28.0));
            let uv = self.square(&id);
            self.draw(&ui.painter().clone(), &id, a, uv, 8.0, 1.0, false, 1.0);
            left += 36.0;
        }
        if let Some(c) = self.tone { ui.painter().circle_filled(pos2(left + 9.0, y), 9.0, Color32::from_rgb(c[0], c[1], c[2])); left += 26.0; }
        let mut right = f.right() - 8.0;
        let dot = Rect::from_center_size(pos2(right - 15.0, y), Vec2::splat(30.0));
        let pal = tool(&mut ui.new_child(egui::UiBuilder::new().id_salt("tone").max_rect(dot)), icons::PALETTE, self.tone.is_some(), 30.0, tr("Find by colour"));
        right -= 34.0;
        popup_at(&pal, 236.0, egui::RectAlign::BOTTOM_END, |ui| self.tones(ui));
        if self.searching() || !self.q.is_empty() { let a = Rect::from_center_size(pos2(right - 13.0, y), Vec2::splat(24.0)); if small(&mut ui.new_child(egui::UiBuilder::new().id_salt("clear").max_rect(a)), icons::X, false, tr("Clear")).clicked() { self.clear(); } right -= 28.0; }
        let hint = if self.like.is_some() { tr("Pictures like this one") } else if self.tone.is_some() { tr("and what it shows…") } else { tr("Describe it: hand holding a sword") };
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("field").max_rect(Rect::from_min_max(pos2(left, y - 9.5), pos2(right - 4.0, y + 14.0))));
        let e = u.add(egui::TextEdit::singleline(&mut self.q).id(Id::unique("search")).frame(egui::Frame::NONE).font(font(15.0)).desired_width(right - left - 6.0).hint_text(egui::RichText::new(hint).font(font(15.0)).color(t.dim.gamma_multiply(0.8))));
        if std::mem::take(&mut self.focus) { e.request_focus(); if let Some(mut s) = egui::TextEdit::load_state(&ctx, e.id) { let n = self.q.chars().count(); s.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(n)))); s.store(&ctx, e.id); } }
        if e.changed() { self.typed(); }
    }
    fn square(&self, id: &str) -> Rect { let a = self.shelf.get(id).map_or(1.0, |i| i.w as f32 / i.h.max(1) as f32); if a > 1.0 { let d = (1.0 - 1.0 / a) / 2.0; Rect::from_min_max(pos2(d, 0.0), pos2(1.0 - d, 1.0)) } else { let d = (1.0 - a) / 2.0; Rect::from_min_max(pos2(0.0, d * 0.6), pos2(1.0, 1.0 - d * 1.4)) } }
    fn tones(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        let of = |h: f32, s: f32, v: f32| [5.0, 3.0, 1.0f32].map(|n| { let k = (n + h * 6.0) % 6.0; ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8 });
        let mut pick = None;
        ui.horizontal(|ui| { for i in 0..12 { let c = of(i as f32 / 12.0, 0.78, 0.86); if swatch(ui, c, (self.hue * 12.0).round() as i32 == i && self.tone.is_some()).clicked() { self.hue = i as f32 / 12.0; pick = Some(c); } } });
        for row in 0..4 { ui.horizontal(|ui| { for i in 0..12 { let u = i as f32 / 11.0; let c = of(self.hue, (1.0 - u * 0.95) * [1.0, 0.85, 0.7, 0.5][row], [0.95, 0.7, 0.46, 0.24][row]); if swatch(ui, c, self.tone == Some(c)).clicked() { pick = Some(c); } } }); }
        if let Some(c) = pick { self.tone = if self.tone == Some(c) { None } else { Some(c) }; self.stale = true; self.top = true; }
    }

    fn grid(&mut self, ui: &mut Ui, r: Rect) {
        let t = theme();
        let ctx = ui.ctx().clone();
        if self.shelf.items.is_empty() { self.welcome(ui, r); return; }
        let wide = r.width() - EDGE * 2.0;
        if (wide - self.wide).abs() > 0.5 { self.wide = wide; self.set_out(false); }
        if r.contains(ctx.pointer_latest_pos().unwrap_or_default()) && self.view.is_none() && self.page == Page::None { let z = ctx.input(|i| i.zoom_delta()); if z != 1.0 { self.resize(z); } }
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("grid").max_rect(r));
        let mut s = egui::ScrollArea::vertical().id_salt("grid").auto_shrink(false).content_margin(0);
        if std::mem::take(&mut self.top) { s = s.vertical_scroll_offset(0.0); }
        let plain = !self.searching();
        let head = if plain { 172.0 } else { 34.0 };
        let mut open = None;
        let out = s.show_viewport(&mut ui, |ui, view| {
            let o = ui.max_rect().min;
            ui.set_height(head + self.high + 90.0);
            ui.set_width(r.width());
            let base = o + vec2(EDGE, head);
            if plain { self.boards_row(ui, Rect::from_min_size(o + vec2(EDGE, 4.0), vec2(wide, 156.0))); } else { self.heading(ui, o + vec2(EDGE + 2.0, 12.0)); }
            if self.sure < self.list.len() && !plain {
                let y = base.y + self.place.get(self.sure).map_or(0.0, |p| p[1]) - 26.0;
                let g = ui.painter().layout_no_wrap(if self.sure == 0 { tr("Nothing fits well. The closest ones:") } else { tr("Less likely") }.into(), font(13.0), t.dim);
                let w = g.size().x;
                ui.painter().galley(pos2(base.x + 2.0, y - 9.0), g, t.dim);
                ui.painter().hline(base.x + w + 16.0..=base.x + wide, y, egui::Stroke::new(1.0, t.line));
            }
            let k = self.moved.map_or(1.0, |m| (m.elapsed().as_secs_f32() / 0.34).min(1.0));
            let e = 1.0 - (1.0 - k).powi(4);
            if k < 1.0 { ctx.request_repaint(); } else { self.moved = None; self.from.clear(); }
            let clip = ui.clip_rect();
            let p = ui.painter().clone();
            let mut now = HashMap::new();
            // Rows are in order from top to bottom, so the first one in view can be looked up.
            let first = self.place.partition_point(|a| a[1] + a[3] < view.min.y - head - 60.0).saturating_sub(12);
            for n in first..self.list.len().min(self.place.len()) {
                let a = self.place[n];
                if a[1] > view.max.y - head + 60.0 { break; }
                let id = self.list[n].clone();
                let to = Rect::from_min_size(base + vec2(a[0], a[1]), vec2(a[2], a[3]));
                let (mut at, mut alpha) = (to, 1.0);
                if k < 1.0 { match self.from.get(&id) { Some(f) => at = Rect::from_min_max(f.min.lerp(to.min, e), f.max.lerp(to.max, e)), None => { alpha = e; at = to.translate(vec2(0.0, 18.0 * (1.0 - e))); } } }
                now.insert(id.clone(), to);
                if !at.intersects(clip) { continue; }
                let resp = ui.interact(to.intersect(clip), Id::unique(("pic", &id)), Sense::click_and_drag());
                let on = self.chosen.contains(&id);
                let hov = resp.hovered() && self.carry.is_none();
                let h = motion::ease(&ctx, resp.id.with("h"), hov, 0.14);
                let c = motion::ease(&ctx, resp.id.with("c"), on, 0.16);
                let hidden = self.view.as_ref().is_some_and(|v| v.id == id);
                if hidden { continue; }
                let at = at.shrink(c * 5.0);
                self.draw(&p, &id, at, FULL, 7.0, alpha * if self.carry.as_ref().is_some_and(|c| c.contains(&id)) { 0.35 } else { 1.0 }, false, 1.0);
                if n >= self.sure && !plain { p.rect_filled(at, 7.0, t.table.gamma_multiply(0.28 * (1.0 - h) * alpha)); }
                if c > 0.0 { p.rect_stroke(at.expand(3.0), 10.0, egui::Stroke::new(2.5, t.on.gamma_multiply(c)), egui::StrokeKind::Middle); }
                // The place to choose it, in its corner.
                let spot = Rect::from_center_size(at.left_top() + vec2(17.0, 17.0), Vec2::splat(22.0));
                let mark = h.max(c);
                let tick = ui.interact(spot, resp.id.with("tick"), Sense::click());
                if mark > 0.0 || tick.hovered() {
                    let m = mark.max(if tick.hovered() { 1.0 } else { 0.0 });
                    p.circle_filled(spot.center(), 10.0, if on { t.on } else { Color32::from_black_alpha((110.0 * m) as u8) });
                    p.circle_stroke(spot.center(), 10.0, egui::Stroke::new(1.5, Color32::WHITE.gamma_multiply(m * 0.9)));
                    if on { icons::CHECK.paint(&p, spot.center(), 13.0, true, t.on_text); }
                }
                if let Some(s) = self.shelf.get(&id).and_then(|i| i.meta.seconds) { let g = p.layout_no_wrap(clock(s), bold(11.0), Color32::WHITE); let b = Rect::from_min_size(at.right_bottom() - g.size() - vec2(16.0, 12.0), g.size() + vec2(10.0, 5.0)); p.rect_filled(b, 6.0, Color32::from_black_alpha((165.0 * alpha) as u8)); p.galley(b.min + vec2(5.0, 2.5), g, Color32::WHITE); }
                let m = ui.input(|i| i.modifiers);
                if resp.drag_started_by(egui::PointerButton::Primary) { self.carry = Some(if on { self.chosen.iter().cloned().collect() } else { vec![id.clone()] }); }
                let toggle = tick.clicked() || resp.clicked() && (m.ctrl || !self.chosen.is_empty() && !m.shift);
                if resp.clicked() && m.shift && let Some(a) = self.anchor.as_ref().and_then(|a| self.list.iter().position(|l| l == a)) { for i in a.min(n)..=a.max(n) { self.chosen.insert(self.list[i].clone()); } }
                else if toggle { if !self.chosen.remove(&id) { self.chosen.insert(id.clone()); } self.anchor = Some(id.clone()); }
                else if resp.clicked() { self.anchor = Some(id.clone()); open = Some(id.clone()); }
                resp.context_menu(|ui| {
                    ui.set_width(220.0);
                    if item(ui, Some(icons::SPARKLES), tr("Find similar"), "").clicked() { self.like(&id); ui.close(); }
                    if item(ui, Some(icons::FOLDER), tr("Show in folder"), "").clicked() { if let Some(i) = self.shelf.get(&id) { desk::reveal(&self.shelf.path(i)); } ui.close(); }
                    rule(ui);
                    let ids = vec![id.clone()];
                    if !self.boards.is_empty() { note(ui, tr("Add to board")); }
                    self.put_on_board(ui, &ids);
                    rule(ui);
                    if item(ui, Some(icons::TRASH), tr("Remove"), "").clicked() { self.delete(vec![id.clone()]); ui.close(); }
                });
            }
            self.shown = now;
        });
        self.scroll = out.state.clamped_offset().y;
        // While pictures are carried, the ones in hand follow the pointer.
        if let Some(c) = self.carry.clone() {
            if let Some(at) = ctx.pointer_latest_pos() {
                let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("carry")));
                for (n, id) in c.iter().take(3).enumerate().rev() { let a = self.shelf.get(id).map_or(1.0, |i| i.w as f32 / i.h as f32); let s = if a > 1.0 { vec2(110.0, 110.0 / a) } else { vec2(110.0 * a, 110.0) }; self.draw(&p, id, Rect::from_center_size(at + vec2(n as f32 * 7.0, n as f32 * 7.0 + 30.0), s), FULL, 7.0, 0.94, false, 1.0); }
                if c.len() > 1 { let b = at + vec2(56.0, -14.0); p.circle_filled(b, 13.0, t.on); p.text(b, Align2::CENTER_CENTER, c.len(), bold(12.0), t.on_text); }
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if !ctx.input(|i| i.pointer.any_down()) { self.carry = None; }
            ctx.request_repaint();
        }
        if let Some(id) = open { self.look(&id); }
    }
    fn heading(&mut self, ui: &mut Ui, at: Pos2) {
        let t = theme();
        let mut x = at.x;
        let mut put = |ui: &Ui, s: String, f, c| { let g = ui.painter().layout_no_wrap(s, f, c); let w = g.size().x; ui.painter().galley(pos2(x, at.y), g, c); x += w + 7.0; };
        if !self.model && !self.asked.is_empty() { put(ui, tr("Descriptions can't be searched: the search model is missing. Names still work.").into(), font(13.0), t.bad); return; }
        if let Some(r) = &self.reading && !self.asked.is_empty() {
            if !r.english.is_empty() { put(ui, tr("Looking for").into(), font(13.0), t.dim); put(ui, r.english.clone(), bold(13.0), t.text); }
            if !r.unknown.is_empty() { put(ui, format!("{} {}", tr("I don't know this word, try it in English:"), r.unknown.join(", ")), font(13.0), t.bad); }
        }
        if self.busy.0 < self.busy.1 { put(ui, format!("{} {}/{}", tr("Still looking through new pictures:"), self.busy.0, self.busy.1), font(13.0), t.dim); }
    }
    fn boards_row(&mut self, ui: &mut Ui, r: Rect) {
        let t = theme();
        let ctx = ui.ctx().clone();
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("boards").max_rect(r));
        let mut go: Option<Option<String>> = None;
        egui::ScrollArea::horizontal().id_salt("boards").auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut u, |ui| ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for b in self.boards.clone().iter().map(Some).chain([None]) {
                let (a, resp) = ui.allocate_exact_size(vec2(176.0, 148.0), Sense::click());
                let over = resp.contains_pointer() && self.carry.is_some();
                let h = motion::ease(&ctx, resp.id.with("h"), resp.hovered() || over, 0.2);
                let card = Rect::from_min_size(a.min, vec2(176.0, 112.0));
                let p = ui.painter().clone();
                p.rect_filled(card, 14.0, t.panel.lerp_to_gamma(t.raised, h));
                if over { p.rect_stroke(card, 14.0, egui::Stroke::new(2.0, t.on), egui::StrokeKind::Inside); }
                match b {
                    Some(b) => {
                        // Its first pictures as a small fan that opens a little.
                        let some: Vec<_> = b.items.iter().filter(|i| self.shelf.get(&i.id).is_some()).take(3).cloned().collect();
                        let n = some.len() as f32;
                        for (k, i) in some.iter().enumerate().rev() {
                            let ar = (i.width as f32 / i.height.max(1) as f32).clamp(0.6, 1.7);
                            let s = vec2(76.0 * ar.sqrt(), 76.0 / ar.sqrt());
                            let x = (k as f32 - (n - 1.0) / 2.0) * (34.0 + 8.0 * h);
                            let c = card.center() + vec2(x, 2.0 + (k as f32 - (n - 1.0) / 2.0).abs() * 5.0 - 3.0 * h);
                            let q = Rect::from_center_size(c, s);
                            p.rect_filled(q.expand(2.0), 8.0, t.panel.lerp_to_gamma(t.raised, h));
                            self.draw(&p, &i.id, q, FULL, 7.0, 1.0, false, 1.0);
                        }
                        if some.is_empty() { icons::LAYERS.paint(&p, card.center(), 26.0, false, t.dim); }
                        let g = p.layout(b.name.clone(), bold(13.0), t.text, 130.0);
                        p.with_clip_rect(Rect::from_min_size(pos2(a.left(), card.bottom()), vec2(140.0, 26.0))).galley(pos2(a.left() + 4.0, card.bottom() + 7.0), g, t.text);
                        p.text(pos2(a.right() - 4.0, card.bottom() + 16.0), Align2::RIGHT_CENTER, b.items.len(), font(12.0), t.dim);
                    }
                    None => { icons::PLUS.paint(&p, card.center() - vec2(0.0, if self.boards.is_empty() { 10.0 } else { 0.0 }), 24.0, false, t.dim.lerp_to_gamma(t.text, h)); p.text(pos2(a.left() + 4.0, card.bottom() + 16.0), Align2::LEFT_CENTER, tr("New board"), font(13.0), t.dim.lerp_to_gamma(t.text, h)); if self.boards.is_empty() { p.text(card.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, tr("Drag pictures here"), font(12.0), t.dim); } }
                }
                if over && ctx.input(|i| i.pointer.any_released()) && let Some(c) = self.carry.take() { self.gather(b.map(|b| b.id.as_str()), &c); }
                else if resp.clicked() { go = Some(b.map(|b| b.id.clone())); }
            }
        }));
        match go { Some(Some(id)) => self.act(Act::Board(id)), Some(None) => self.gather(None, &[]), None => {} }
    }
    /// What can be done with the chosen pictures.
    fn tray(&mut self, ctx: &egui::Context, full: Rect) {
        let t = theme();
        let on = !self.chosen.is_empty() && self.view.is_none();
        let k = motion::ease(ctx, Id::unique("tray"), on, 0.22);
        if k <= 0.0 { return; }
        egui::Area::new(Id::unique("tray")).order(Order::Foreground).pivot(Align2::CENTER_BOTTOM).fixed_pos(pos2(full.center().x, full.bottom() - 18.0 + 70.0 * (1.0 - k))).show(ctx, |ui| {
            ui.set_opacity(k);
            card().inner_margin(8).corner_radius(18).show(ui, |ui| ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(format!("{} {}", self.chosen.len(), tr("chosen"))).font(bold(13.0)));
                ui.add_space(8.0);
                let ids: Vec<String> = self.chosen.iter().cloned().collect();
                let b = button(ui, Some(icons::LAYERS), tr("Add to board"), true);
                popup_at(&b, 220.0, egui::RectAlign::TOP_START, |ui| self.put_on_board(ui, &ids));
                if ids.len() == 1 && button(ui, Some(icons::SPARKLES), tr("Find similar"), false).clicked() { self.chosen.clear(); self.like(&ids[0]); }
                if tool(ui, icons::TRASH, false, 32.0, tr("Remove")).clicked() { self.delete(ids); }
                if tool(ui, icons::X, false, 32.0, tr("Choose none")).clicked() { self.chosen.clear(); }
            }));
        });
        let _ = t;
    }
    fn welcome(&mut self, ui: &mut Ui, r: Rect) {
        let t = theme();
        let k = motion::enter(ui.ctx(), Id::unique("welcome"), 0.05, 0.45);
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("welcome").max_rect(Rect::from_center_size(r.center() - vec2(0.0, 20.0 - 16.0 * (1.0 - k)), vec2(460.0, 330.0))).layout(egui::Layout::top_down(egui::Align::Center)));
        u.set_opacity(k);
        let u = &mut u;
        u.label(egui::RichText::new(tr("Keep what you want to draw from")).font(bold(24.0)));
        u.add_space(4.0);
        u.label(egui::RichText::new(tr("Your pictures stay in a folder of your own, on this computer.")).font(font(14.0)).color(t.dim));
        u.add_space(24.0);
        let row = |ui: &mut Ui, i, a: &str, b: &str| -> bool {
            let (r, resp) = ui.allocate_exact_size(vec2(440.0, 66.0), Sense::click());
            let h = motion::ease(ui.ctx(), resp.id, resp.hovered(), 0.16);
            ui.painter().rect_filled(r, 16.0, t.panel.lerp_to_gamma(t.raised, h));
            motion::Icon::live(i, ui.painter(), &resp, pos2(r.left() + 34.0, r.center().y), 22.0, false, t.text);
            ui.painter().text(pos2(r.left() + 66.0, r.center().y - 9.0), Align2::LEFT_CENTER, a, bold(14.5), t.text);
            ui.painter().text(pos2(r.left() + 66.0, r.center().y + 11.0), Align2::LEFT_CENTER, b, font(12.5), t.dim);
            icons::RIGHT.paint(ui.painter(), pos2(r.right() - 24.0 + 3.0 * h, r.center().y), 16.0, false, t.dim);
            resp.clicked()
        };
        if row(u, icons::LINK, tr("Save while browsing"), tr("Set up Chrome once, then press Alt+S on any picture or video")) { self.page = Page::Chrome; }
        if row(u, icons::IMAGE, tr("Add pictures you have"), tr("Drag files or a folder into this window, or choose one")) { self.choose(); }
        if row(u, icons::CROP, tr("Capture a part of the screen"), tr("From a game, a film, another app")) { self.capture(); }
    }

    fn pages(&mut self, ctx: &egui::Context, full: Rect) {
        let k = motion::ease(ctx, Id::unique("page"), self.page != Page::None, 0.2);
        if k <= 0.0 { return; }
        let t = theme();
        let last: Page = ctx.data_mut(|d| { let l = d.get_temp_mut_or_insert_with(Id::unique("last-page"), || 0u8); match self.page { Page::Settings => *l = 1, Page::Chrome => *l = 2, _ => {} } if *l == 2 { Page::Chrome } else { Page::Settings } });
        egui::Area::new(Id::unique("page-back")).order(Order::Foreground).fixed_pos(full.min).show(ctx, |ui| { let r = ui.allocate_rect(full, Sense::click()); ui.painter().rect_filled(full, 0.0, Color32::from_black_alpha((120.0 * k) as u8)); if r.clicked() { self.page = Page::None; } });
        egui::Area::new(Id::unique("page")).order(Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(full.center() + vec2(0.0, 14.0 * (1.0 - k))).show(ctx, |ui| {
            ui.set_opacity(k);
            card().inner_margin(24).corner_radius(20).show(ui, |ui| {
                ui.set_width(440.0);
                ui.spacing_mut().item_spacing.y = 10.0;
                if last == Page::Chrome { self.chrome(ui); } else { self.settings(ui); }
            });
        });
        let _ = t;
    }
    fn chrome(&mut self, ui: &mut Ui) {
        let t = theme();
        if self.joined.is_none() { self.joined = Some(Ok((vec![], PathBuf::new()))); let send = self.send(); std::thread::spawn(move || send(News::Joined(put_extension().and_then(|d| host::join().map(|n| (n, d)))))); }
        ui.label(egui::RichText::new(tr("Save from Chrome")).font(bold(19.0)));
        note(ui, tr("Once this is done, press Alt+S on a picture or a playing video."));
        ui.add_space(4.0);
        let dir = match &self.joined { Some(Ok((_, d))) => d.clone(), _ => PathBuf::new() };
        let step = |ui: &mut Ui, n: &str, text: &str, f: &mut dyn FnMut(&mut Ui)| { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(28.0, 30.0), Sense::hover()); ui.painter().circle_filled(r.center(), 12.0, t.raised); ui.painter().text(r.center(), Align2::CENTER_CENTER, n, bold(12.5), t.text); ui.add_space(4.0); ui.vertical(|ui| { ui.set_width(380.0); ui.add_space(6.0); ui.label(egui::RichText::new(text).font(font(14.0))); f(ui); }); }); };
        step(ui, "1", tr("Open this address in Chrome and switch on Developer mode, at the top right."), &mut |ui| { if button(ui, Some(icons::COPY), "chrome://extensions", false).clicked() { ui.ctx().copy_text("chrome://extensions".into()); self.toasts.push(Toast { text: tr("Copied. Paste it into Chrome's address bar").into(), bad: false, act: None, born: Instant::now() }); } });
        step(ui, "2", tr("Press Load unpacked and choose this folder:"), &mut |ui| { if button(ui, Some(icons::FOLDER), tr("Copy the folder's path"), false).clicked() { ui.ctx().copy_text(dir.to_string_lossy().into_owned()); self.toasts.push(Toast { text: tr("Copied. In the window for choosing, press Ctrl+L and paste").into(), bad: false, act: None, born: Instant::now() }); } });
        step(ui, "3", tr("Hover over any picture on a web page and press Alt+S."), &mut |_| {});
        ui.add_space(2.0);
        let (ok, text) = if self.seen_chrome { (true, tr("Chrome has reached this app").to_string()) } else if let Some(Err(e)) = &self.joined { (false, e.clone()) } else if host::boxed() { (false, tr("Your Chrome comes from the software store (Flatpak) and can't reach other apps. Install the .deb from google.com/chrome instead.").into()) } else { (false, tr("Waiting for Chrome…").into()) };
        ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover()); if ok { icons::CHECK.paint(ui.painter(), r.center(), 16.0, true, t.good); } else { ui.painter().circle_filled(r.center(), 4.0, t.dim); } ui.add(egui::Label::new(egui::RichText::new(text).color(if ok { t.good } else { t.dim })).wrap()); });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if button(ui, None, tr("Done"), true).clicked() { self.page = Page::None; });
    }
    fn settings(&mut self, ui: &mut Ui) {
        ui.label(egui::RichText::new(tr("Settings")).font(bold(19.0)));
        ui.add_space(2.0);
        ui.columns(2, |c| { c[0].label(tr("Language")); pick(&mut c[0], &mut self.set.lang, &[(i18n::Lang::En, "English"), (i18n::Lang::Vi, "Tiếng Việt")], 200.0); c[1].label(tr("Look")); pick(&mut c[1], &mut self.set.dark, &[(true, tr("Dark")), (false, tr("Light"))], 200.0); });
        toggle(ui, &mut self.set.large, tr("Larger text and buttons"));
        toggle(ui, &mut self.set.calm, tr("Less motion"));
        rule(ui);
        title(ui, tr("Library"));
        note(ui, &self.shelf.root.to_string_lossy());
        ui.horizontal(|ui| {
            if button(ui, Some(icons::FOLDER), tr("Open the folder"), false).clicked() { desk::reveal(&self.shelf.root); }
            if button(ui, None, tr("Use another folder…"), false).clicked() { let send = self.send(); let a = desk::Ask { title: tr("Save into the folder that should be the library").into(), save: true, kinds: vec![(tr("Library").into(), vec!["library"])], name: "tearsheet.library".into(), dir: Some(self.shelf.root.clone()) }; std::thread::spawn(move || send(News::Library(desk::choose(&a)))); }
        });
        note(ui, tr("Removed pictures are kept for 30 days in the hidden folder .tearsheet/removed."));
        rule(ui);
        ui.horizontal(|ui| { if button(ui, Some(icons::LINK), tr("Connect Chrome"), false).clicked() { self.page = Page::Chrome; } note(ui, if self.seen_chrome { tr("Chrome has reached this app") } else { "" }); });
        ui.add_space(4.0);
        ui.horizontal(|ui| { note(ui, &format!("{} {}", crate::brand::NAME, crate::brand::VERSION)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if button(ui, None, tr("Done"), true).clicked() { self.page = Page::None; }); });
    }
    fn toasts(&mut self, ctx: &egui::Context, full: Rect) {
        let t = theme();
        let mut act = None;
        let mut y = full.bottom() - if self.chosen.is_empty() && self.view.is_none() { 22.0 } else { 84.0 };
        let long = |b: &Toast| if b.bad || b.act.is_some() { 7.0 } else { 3.0 };
        for (i, b) in self.toasts.iter().enumerate().rev() {
            let age = b.born.elapsed().as_secs_f32();
            let a = 1.0 - (1.0 - (age / 0.22).min(1.0)).powi(3);
            let o = ((long(b) - age) / 0.25).clamp(0.0, 1.0);
            if a < 1.0 || o < 1.0 { ctx.request_repaint(); } else { ctx.request_repaint_after(Duration::from_secs_f32((long(b) - 0.25 - age).max(0.01))); }
            let r = egui::Area::new(Id::unique(("toast", i))).order(Order::Tooltip).pivot(Align2::CENTER_BOTTOM).fixed_pos(pos2(full.center().x, y + 14.0 * (1.0 - a))).show(ctx, |ui| {
                ui.set_opacity(a * o);
                egui::Frame::new().fill(t.on).corner_radius(18).inner_margin(egui::Margin { left: 14, right: if b.act.is_some() { 6 } else { 16 }, top: 0, bottom: 0 }).shadow(shadow()).show(ui, |ui| { ui.set_height(36.0); ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 36.0), Sense::hover());
                    if b.bad { icons::WARNING } else { icons::CHECK }.paint(ui.painter(), r.center(), 15.0, true, t.on_text);
                    ui.add(egui::Label::new(egui::RichText::new(&b.text).font(font(13.0)).color(t.on_text)).wrap_mode(egui::TextWrapMode::Extend));
                    if let Some((name, a)) = &b.act {
                        let g = ui.painter().layout_no_wrap(i18n::find(name).into(), bold(12.5), t.on_text);
                        let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 26.0), Sense::click());
                        ui.painter().rect_filled(r, 13.0, t.on_text.gamma_multiply(if resp.hovered() { 0.2 } else { 0.1 }));
                        ui.painter().galley(r.center() - g.size() * 0.5, g, t.on_text);
                        if resp.clicked() { act = Some((i, a.clone())); }
                    }
                }); });
            }).response.rect;
            y -= (r.height() + 8.0) * a;
        }
        if let Some((i, a)) = act { self.toasts.remove(i); self.act(a); }
        self.toasts.retain(|b| b.born.elapsed().as_secs_f32() < long(b));
    }
    pub fn limit(&self) -> u32 { self.max }
}
pub const FULL: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 1.0, y: 1.0 } };
pub fn clock(s: u32) -> String { if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
fn swatch(ui: &mut Ui, c: [u8; 3], on: bool) -> egui::Response { let (r, resp) = ui.allocate_exact_size(Vec2::splat(15.6), Sense::click()); let g = motion::ease(ui.ctx(), resp.id, resp.hovered() || on, 0.12); ui.painter().rect_filled(r.expand(2.0 * g), 4.0 + 2.0 * g, Color32::from_rgb(c[0], c[1], c[2])); if on { ui.painter().rect_stroke(r.expand(2.0), 6.0, egui::Stroke::new(2.0, theme().text), egui::StrokeKind::Outside); } resp }
/// Words for messages made on other threads.
fn i18n_shared(s: &'static str) -> String { i18n::set(i18n::shared()); tr(s).into() }

/// Writes the extension into a folder of its own, from where Chrome loads it.
pub fn put_extension() -> Result<PathBuf, String> {
    let d = desk::data().join("chrome");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let files: [(&str, &[u8]); 7] = [("manifest.json", include_bytes!("../chrome/manifest.json")), ("worker.js", include_bytes!("../chrome/worker.js")), ("page.js", include_bytes!("../chrome/page.js")), ("icon-16.png", include_bytes!("../assets/icon-16.png")), ("icon-32.png", include_bytes!("../assets/icon-32.png")), ("icon-48.png", include_bytes!("../assets/icon-48.png")), ("icon-128.png", include_bytes!("../assets/icon-128.png"))];
    for (n, b) in files { let p = d.join(n); if std::fs::read(&p).ok().as_deref() != Some(b) { std::fs::write(p, b).map_err(|e| e.to_string())?; } }
    Ok(d)
}
impl Table { pub fn name_mut(&mut self) -> &mut String { &mut self.name } }
impl App {
    pub fn open_smock(&mut self, p: PathBuf, board: PathBuf, token: Option<String>) {
        let mut c = std::process::Command::new(p);
        c.arg("--board").arg(board).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        // Lets it come to the front: without this the desktop would keep it behind.
        if let Some(t) = token { c.env("XDG_ACTIVATION_TOKEN", &t).env("DESKTOP_STARTUP_ID", t); }
        match c.spawn() { Ok(mut c) => { std::thread::spawn(move || { let _ = c.wait(); }); } Err(e) => self.say(e.to_string(), true, None) }
    }
    pub fn close_board(&mut self) { self.rename_board(); self.table = None; self.stale = true; }
    pub fn rename_board(&mut self) { let root = self.shelf.root.clone(); if let Some(t) = &mut self.table { let n = t.name.trim().to_string(); if !n.is_empty() && n != t.b.name { if let Err(e) = t.b.rename(&root, &n) { self.say(e, true, None); } self.boards = board::all(&root); } } }
    /// The pictures stay in the library; the board's file waits with the removed ones.
    pub fn delete_board(&mut self) { if let Some(t) = self.table.take() { let to = self.shelf.root.join(".tearsheet/removed").join(format!("{}.refboard", t.b.id)); if let Err(e) = std::fs::rename(&t.b.path, to) { self.say(e.to_string(), true, None); } else { self.say(tr("Board removed. Its pictures stay in the library"), false, None); } self.boards = board::all(&self.shelf.root); self.stale = true; } }
}
