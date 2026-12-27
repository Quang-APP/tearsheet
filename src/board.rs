//! Boards: pictures gathered on a surface. Each is a file of its own in the library's folder `Boards`; the
//! format is written down in BOARD-FORMAT.md, and Smock reads it.
use crate::{pic::Res, shelf::{Item, new_id, plain}};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn no(b: &bool) -> bool { !b }
fn zero(v: &f32) -> bool { *v == 0.0 }
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Placed {
    pub id: String, pub file: String, pub width: u32, pub height: u32, pub x: f32, pub y: f32, pub w: f32,
    #[serde(default, skip_serializing_if = "zero")] pub turn: f32,
    #[serde(default, skip_serializing_if = "no")] pub flip: bool,
    #[serde(default, skip_serializing_if = "no")] pub gray: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub crop: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub artist: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub seconds: Option<u32>,
    #[serde(flatten)] pub more: serde_json::Map<String, serde_json::Value>,
}
impl Placed { pub fn h(&self) -> f32 { self.w * self.height as f32 / self.width.max(1) as f32 } }
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Board {
    pub format: String, pub version: u32, pub id: String, pub name: String, #[serde(default)] pub changed: String, #[serde(default)] pub app: String, pub items: Vec<Placed>,
    #[serde(flatten)] pub more: serde_json::Map<String, serde_json::Value>,
    #[serde(skip)] pub path: PathBuf,
}
pub fn dir(root: &Path) -> PathBuf { root.join("Boards") }
pub fn all(root: &Path) -> Vec<Board> {
    let mut v: Vec<(std::time::SystemTime, Board)> = std::fs::read_dir(dir(root)).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "refboard")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, read(&e.path()).ok()?))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|b| b.1).collect()
}
pub fn read(p: &Path) -> Res<Board> {
    let mut b: Board = serde_json::from_slice(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if b.format != "refboard" || b.version != 1 { return Err("a newer kind of board".into()); }
    b.path = p.into();
    Ok(b)
}
impl Board {
    pub fn new(root: &Path, name: &str) -> Self {
        let mut b = Self { format: "refboard".into(), version: 1, id: new_id(), name: name.into(), changed: String::new(), app: String::new(), items: vec![], more: Default::default(), path: PathBuf::new() };
        b.path = b.free(root);
        b
    }
    fn free(&self, root: &Path) -> PathBuf {
        let n = Some(plain(&self.name)).filter(|n| !n.is_empty()).unwrap_or("Board".into());
        let mut i = 1;
        loop { let p = dir(root).join(if i == 1 { format!("{n}.refboard") } else { format!("{n} {i}.refboard") }); if p == self.path || !p.exists() { return p; } i += 1; }
    }
    pub fn save(&mut self, root: &Path) -> Res<()> {
        self.changed = stamp(crate::shelf::now());
        self.app = format!("{} {}", crate::brand::NAME, crate::brand::VERSION);
        let e = |e: std::io::Error| e.to_string();
        std::fs::create_dir_all(dir(root)).map_err(e)?;
        let part = self.path.with_extension("part");
        std::fs::write(&part, serde_json::to_vec_pretty(self).unwrap()).and_then(|_| std::fs::rename(&part, &self.path)).map_err(e)
    }
    pub fn rename(&mut self, root: &Path, name: &str) -> Res<()> { self.name = name.into(); let old = self.path.clone(); self.path = self.free(root); self.save(root)?; if old != self.path { let _ = std::fs::remove_file(old); } Ok(()) }
    /// The room its pictures take: left, top, right, bottom.
    pub fn bounds(&self) -> Option<[f32; 4]> { self.items.iter().map(|i| [i.x - i.w / 2.0, i.y - i.h() / 2.0, i.x + i.w / 2.0, i.y + i.h() / 2.0]).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) }
    /// New pictures come in rows below the ones that are there.
    pub fn add(&mut self, new: &[&Item]) {
        let start = self.items.len();
        for i in new.iter().filter(|i| !self.items.iter().any(|p| p.id == i.id)).map(|i| (*i).clone()).collect::<Vec<_>>() {
            self.items.push(Placed { id: i.id, file: format!("../{}", i.file), width: i.w, height: i.h, x: 0.0, y: 0.0, w: 300.0, turn: 0.0, flip: false, gray: false, crop: None, title: i.meta.title, artist: i.meta.artist, source: i.meta.source, seconds: i.meta.seconds, more: Default::default() });
        }
        if start == 0 { self.tidy(); return; }
        let mut old = self.clone();
        old.items.truncate(start);
        let b = old.bounds().unwrap_or_default();
        let rows = rows(&self.items[start..], (b[2] - b[0]).max(600.0));
        for (p, r) in self.items[start..].iter_mut().zip(rows) { p.x = b[0] + r[0] + r[2] / 2.0; p.y = b[3] + GAP + r[1] + r[3] / 2.0; p.w = r[2]; }
    }
    /// Everything in even rows, in the order it has.
    pub fn tidy(&mut self) {
        let area: f32 = self.items.iter().map(|i| 220.0 * 220.0 * i.width as f32 / i.height.max(1) as f32).sum();
        let r = rows(&self.items, (area * 1.5).sqrt().max(420.0));
        for (p, r) in self.items.iter_mut().zip(&r) { p.x = r[0] + r[2] / 2.0; p.y = r[1] + r[3] / 2.0; p.w = r[2]; p.turn = 0.0; }
    }
}
pub const GAP: f32 = 12.0;
fn rows(v: &[Placed], width: f32) -> Vec<[f32; 4]> { justify(&v.iter().map(|i| i.width as f32 / i.height.max(1) as f32).collect::<Vec<_>>(), width, 220.0, GAP).0 }
/// Sets pictures in rows of about one height that end flush, as words on a page: left, top, width, height of each, and the whole height.
pub fn justify(shape: &[f32], width: f32, tall: f32, gap: f32) -> (Vec<[f32; 4]>, f32) {
    let mut out = Vec::with_capacity(shape.len());
    let (mut y, mut from) = (0.0, 0);
    while from < shape.len() {
        let (mut sum, mut to) = (0.0, from);
        while to < shape.len() {
            let a = shape[to].clamp(0.2, 6.0);
            let room = |s: f32, n: usize| (width - gap * (n as f32 - 1.0)) / s;
            // Stop before the picture that would make the row lower than wanted by more than it is too high now.
            if to > from && room(sum + a, to - from + 1) < tall && tall / room(sum + a, to - from + 1) > room(sum, to - from) / tall { break; }
            sum += a; to += 1;
            if room(sum, to - from) <= tall { break; }
        }
        let n = to - from;
        let full = (width - gap * (n as f32 - 1.0)) / sum;
        let h = if to == shape.len() { full.min(tall * 1.12) } else { full };
        let mut x = 0.0;
        for a in &shape[from..to] { let w = a.clamp(0.2, 6.0) * h; out.push([x, y, w, h]); x += w + gap; }
        y += h + gap;
        from = to;
    }
    (out, (y - gap).max(0.0))
}
fn stamp(t: u64) -> String { let (y, m) = crate::shelf::month(t); let mut d = 1; while crate::shelf::month(t - d * 86400) == (y, m) { d += 1; } format!("{y}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", t / 3600 % 24, t / 60 % 60, t % 60) }

/// Smock, if it is here and knows boards.
pub fn smock() -> Result<PathBuf, bool> {
    let exe = if cfg!(windows) { "smock.exe" } else { "smock" };
    let mut all: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).map(|d| d.join(exe)).collect()).unwrap_or_default();
    if let Some(h) = std::env::var_os("HOME") { all.push(PathBuf::from(h).join(".local/bin").join(exe)); }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") { all.push(PathBuf::from(l).join("Programs/Smock").join(exe)); }
    let mut old = false;
    for p in all.into_iter().filter(|p| p.is_file()) {
        let v = std::process::Command::new(&p).arg("--version").stdin(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let n: Vec<u32> = v.split_whitespace().last().unwrap_or("").split('.').filter_map(|n| n.parse().ok()).collect();
        if n >= vec![0, 2] { return Ok(p); }
        old = true;
    }
    Err(old)
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn rows_are_flush() {
        let s: Vec<f32> = (0..57).map(|i| [1.5, 0.7, 1.0, 1.78, 0.5][i % 5]).collect();
        for w in [300.0, 900.0, 1700.0] {
            let (r, h) = justify(&s, w, 200.0, 8.0);
            assert_eq!(r.len(), 57);
            for (i, a) in r.iter().enumerate() { assert!(a[0] + a[2] < w + 0.1 && a[3] > 90.0 && a[1] + a[3] <= h + 0.1); if r.get(i + 1).is_some_and(|b| b[1] > a[1]) { assert!((a[0] + a[2] - w).abs() < 0.1); } }
        }
        assert_eq!(justify(&[], 500.0, 200.0, 8.0).1, 0.0);
    }
    #[test]
    fn sample_and_back() {
        let d = std::env::temp_dir().join(new_id());
        let b: Board = serde_json::from_str(include_str!("../assets/sample.refboard")).unwrap();
        assert_eq!((b.items.len(), b.items[2].turn, b.items[3].seconds), (6, -4.0, Some(83)));
        let mut n = Board::new(&d, "Ông câu cá: 1/2");
        let it = |i: u32| Item { id: format!("p{i}"), file: format!("2026-12/{i}.jpg"), w: 300 + i * 50, h: 300, at: 0, hash: String::new(), meta: Default::default() };
        let v: Vec<Item> = (0..7).map(it).collect();
        n.add(&v.iter().take(4).collect::<Vec<_>>());
        n.add(&v.iter().collect::<Vec<_>>());
        assert_eq!(n.items.len(), 7);
        for a in 0..7 { for b in 0..a { let (a, b) = (&n.items[a], &n.items[b]); assert!((a.x - b.x).abs() + 0.1 >= (a.w + b.w) / 2.0 || (a.y - b.y).abs() + 0.1 >= (a.h() + b.h()) / 2.0); } }
        n.save(&d).unwrap();
        assert_eq!(all(&d)[0], n);
        n.rename(&d, "Khác").unwrap();
        assert_eq!((all(&d).len(), all(&d)[0].name.as_str()), (1, "Khác"));
        assert!(stamp(1_798_387_200).starts_with("2026-12-"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
