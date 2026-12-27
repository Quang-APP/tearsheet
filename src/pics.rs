//! Pictures on their way to the screen: read by helpers in the background, kept on the graphics card while
//! they are in use, in the size that is needed and no larger.
use crate::{pic, studio::Wake};
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, sync::{Arc, Condvar, Mutex, mpsc}, time::Instant};

/// Which picture, how large at most (its longer side), and whether without colour.
pub type Key = (String, u32, bool);
pub enum From { Thumb(Vec<u8>), File(PathBuf) }
struct Work { list: Mutex<VecDeque<(Key, From)>>, bell: Condvar }
pub struct Tex { pub h: TextureHandle, pub born: Instant, used: u64 }
pub struct Pics { work: Arc<Work>, back: mpsc::Receiver<(Key, Option<ColorImage>)>, pub have: HashMap<Key, Tex>, asked: HashMap<Key, u64>, bad: std::collections::HashSet<Key>, frame: u64, /// Kept in the processor's memory for picking colours: the one that is looked at.
    pub held: Option<(String, Arc<ColorImage>)>, pub hold: Option<String>, waiting: Vec<(Key, ColorImage)> }
pub const SIZES: [u32; 5] = [240, 480, 1024, 2048, 4096];
/// Bytes on the graphics card before the oldest have to go.
const ROOM: usize = 320 << 20;

impl Pics {
    pub fn new(wake: Wake) -> Self {
        let work = Arc::new(Work { list: Default::default(), bell: Condvar::new() });
        let (tell, back) = mpsc::channel();
        for _ in 0..crate::crew::hands().clamp(2, 4) {
            let (w, tell, wake) = (work.clone(), tell.clone(), wake.clone());
            std::thread::spawn(move || loop {
                let (key, from) = { let mut l = w.list.lock().unwrap(); loop { if let Some(k) = l.pop_back() { break k; } l = w.bell.wait(l).unwrap(); } };
                let d = match from { From::Thumb(d) => Some(d), From::File(p) => std::fs::read(p).ok() };
                let img = d.and_then(|d| pic::read(&d).ok()).map(|p| {
                    let (a, b) = pic::fit(p.w, p.h, key.1);
                    let mut p = if (a, b) == (p.w, p.h) { p } else { pic::scale(&p, a, b) };
                    if key.2 { for c in p.px.chunks_exact_mut(4) { let g = gray([c[0], c[1], c[2]]); c[..3].fill(g); } }
                    ColorImage::from_rgba_unmultiplied([p.w as usize, p.h as usize], &p.px)
                });
                if tell.send((key, img)).is_err() { return; }
                wake();
            });
        }
        Self { work, back, have: HashMap::new(), asked: HashMap::new(), bad: Default::default(), frame: 0, held: None, hold: None, waiting: vec![] }
    }
    /// Once for every new picture of the window. Hands a few pictures to the graphics card, lets old ones go.
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        self.waiting.extend(self.back.try_iter().filter_map(|(k, i)| { self.asked.remove(&k); match i { Some(i) => Some((k, i)), None => { self.bad.insert(k); None } } }));
        let mut left = 6 << 20;
        while left > 0 && !self.waiting.is_empty() {
            let (k, i) = self.waiting.remove(0);
            left -= (i.resolution()[0] * i.resolution()[1] * 4) as i64;
            if self.hold.as_ref() == Some(&k.0) && !k.2 && k.1 >= 1024 { self.held = Some((k.0.clone(), Arc::new(i.clone()))); }
            let h = ctx.load_texture(&k.0, i, TextureOptions::LINEAR);
            self.have.insert(k, Tex { h, born: Instant::now(), used: self.frame });
        }
        if !self.waiting.is_empty() { ctx.request_repaint(); }
        let mut size: usize = self.have.values().map(|t| t.h.byte_size()).sum();
        if size > ROOM {
            let mut old: Vec<(u64, Key)> = self.have.iter().filter(|t| t.1.used + 2 < self.frame).map(|t| (t.1.used, t.0.clone())).collect();
            old.sort();
            for (_, k) in old { if size < ROOM * 3 / 4 { break; } if let Some(t) = self.have.remove(&k) { size -= t.h.byte_size(); } }
        }
        // What nobody waits for any more isn't read.
        let f = self.frame;
        let gone: Vec<Key> = self.asked.iter().filter(|a| *a.1 + 3 < f).map(|a| a.0.clone()).collect();
        if !gone.is_empty() { self.work.list.lock().unwrap().retain(|(k, _)| { let drop = gone.contains(k); if drop { self.asked.remove(k); } !drop }); }
    }
    /// A picture shown `px` points of the screen large: another size of it to lie under, and the right one with
    /// its age. Asks for what is missing.
    pub fn get(&mut self, id: &str, px: f32, grey: bool, from: impl FnOnce(bool) -> Option<From>) -> (Option<egui::TextureId>, Option<(egui::TextureId, f32)>) {
        let want = SIZES.into_iter().find(|s| *s as f32 >= px * 0.92).unwrap_or(4096);
        let key = (id.to_string(), want, grey);
        let mut best = None;
        if let Some(t) = self.have.get_mut(&key) { t.used = self.frame; best = Some((t.h.id(), t.born.elapsed().as_secs_f32())); }
        else if let Some(a) = self.asked.get_mut(&key) { *a = self.frame; }
        else if !self.bad.contains(&key) && !self.waiting.iter().any(|w| w.0 == key) && let Some(f) = from(want <= 480) { self.asked.insert(key.clone(), self.frame); self.work.list.lock().unwrap().push_back((key, f)); self.work.bell.notify_one(); }
        let mut under = None;
        if best.is_none_or(|b| b.1 < 0.2) { for s in SIZES.into_iter().rev().filter(|s| *s != want) { if let Some(t) = self.have.get_mut(&(id.to_string(), s, grey)) { t.used = self.frame; under = Some(t.h.id()); break; } } }
        (under, best)
    }
    pub fn forget(&mut self, id: &str) { self.have.retain(|k, _| k.0 != id); self.bad.retain(|k| k.0 != id); }
    pub fn missing(&self, id: &str) -> bool { self.bad.iter().any(|k| k.0 == id) }
    pub fn busy(&self) -> bool { !self.asked.is_empty() || !self.waiting.is_empty() }
}
pub fn gray(c: [u8; 3]) -> u8 { let l = c.map(|v| (v as f32 / 255.0).powf(2.2)); ((0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]).powf(1.0 / 2.2) * 255.0 + 0.5) as u8 }
