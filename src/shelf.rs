//! The library: ordinary picture files in an ordinary folder. What is known about them stands in a list
//! beside them (.tearsheet/list.jsonl), one line for each change, so that nothing is ever half written and
//! the program that Chrome starts can add to it while the app is open.
use crate::{desk, pic::{self, Kind, Res, TONES}};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs::{self, File, OpenOptions}, io::{Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn none<T: Default + PartialEq>(v: &T) -> bool { *v == T::default() }

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Meta {
    #[serde(skip_serializing_if = "none")] pub title: String,
    #[serde(skip_serializing_if = "none")] pub artist: String,
    /// The page it was on.
    #[serde(skip_serializing_if = "none")] pub source: String,
    #[serde(skip_serializing_if = "none")] pub seconds: Option<u32>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Item { pub id: String, pub file: String, pub w: u32, pub h: u32, pub at: u64, #[serde(default)] pub hash: String, #[serde(flatten)] pub meta: Meta }
#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Line { Add(Item), Set(Item), Del { id: String }, Back { id: String }, #[serde(other)] Other }

pub struct Added { pub id: String, pub twice: bool }

pub struct Shelf { pub root: PathBuf, pub items: Vec<Item>, by: HashMap<String, usize>, gone: HashMap<String, Item>, read: u64 }

pub fn new_id() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:016x}", RandomState::new().hash_one((std::process::id(), SystemTime::now())))
}
/// A file name that every system takes.
pub fn plain(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() || "\\/:*?\"<>|#%".contains(c) { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut n = String::new();
    for c in s.chars() { if n.len() + c.len_utf8() > 80 { break; } n.push(c); }
    n.trim_matches(|c: char| c == '.' || c == ' ').to_string()
}

impl Shelf {
    pub fn open(root: &Path) -> Res<Self> {
        let e = |e: std::io::Error| format!("{}: {e}", root.display());
        fs::create_dir_all(root.join(".tearsheet/removed")).map_err(e)?;
        fs::create_dir_all(root.join("Boards")).map_err(e)?;
        let mut s = Self { root: root.into(), items: vec![], by: HashMap::new(), gone: HashMap::new(), read: 0 };
        s.refresh();
        Ok(s)
    }
    fn list(&self) -> PathBuf { self.root.join(".tearsheet/list.jsonl") }
    pub fn path(&self, i: &Item) -> PathBuf { self.root.join(&i.file) }
    pub fn get(&self, id: &str) -> Option<&Item> { self.by.get(id).map(|i| &self.items[*i]) }
    /// Reads what was added to the list since the last time. True when something changed.
    pub fn refresh(&mut self) -> bool {
        let Ok(mut f) = File::open(self.list()) else { return false };
        let len = f.metadata().map_or(0, |m| m.len());
        if len == self.read { return false; }
        if len < self.read { self.items.clear(); self.by.clear(); self.gone.clear(); self.read = 0; }
        let mut b = vec![];
        if f.seek(SeekFrom::Start(self.read)).is_err() || f.read_to_end(&mut b).is_err() { return false; }
        // Only whole lines: the rest is still being written.
        let Some(end) = b.iter().rposition(|c| *c == b'\n') else { return false };
        self.read += end as u64 + 1;
        for l in b[..end].split(|c| *c == b'\n') { if let Ok(l) = serde_json::from_slice(l) { self.take(l); } }
        true
    }
    fn take(&mut self, l: Line) {
        match l {
            Line::Add(i) | Line::Set(i) => { if let Some(n) = self.by.get(&i.id) { self.items[*n] = i; } else { self.by.insert(i.id.clone(), self.items.len()); self.items.push(i); } }
            Line::Del { id } => if let Some(n) = self.by.remove(&id) { let i = self.items.remove(n); for v in self.by.values_mut() { if *v > n { *v -= 1; } } self.gone.insert(id, i); },
            Line::Back { id } => if let Some(i) = self.gone.remove(&id) { self.take(Line::Add(i)); },
            Line::Other => {}
        }
    }
    fn lock(&self) -> Res<File> { let f = OpenOptions::new().create(true).truncate(false).write(true).open(self.root.join(".tearsheet/lock")).map_err(|e| e.to_string())?; f.lock().map_err(|e| e.to_string())?; Ok(f) }
    fn write(&self, l: &[Line]) -> Res<()> {
        let mut t: Vec<u8> = vec![];
        for l in l { serde_json::to_writer(&mut t, l).map_err(|e| e.to_string())?; t.push(b'\n'); }
        let mut f = OpenOptions::new().create(true).append(true).read(true).open(self.list()).map_err(|e| e.to_string())?;
        // A line that was cut off by a crash must not swallow this one.
        if f.seek(SeekFrom::End(-1)).is_ok() { let mut c = [0]; if f.read_exact(&mut c).is_ok() && c[0] != b'\n' { t.insert(0, b'\n'); } }
        f.write_all(&t).and_then(|_| f.sync_data()).map_err(|e| e.to_string())
    }
    /// Puts a picture into the library. The same picture twice stays one.
    pub fn add(&mut self, data: &[u8], meta: Meta) -> Res<Added> {
        let kind = Kind::of(data).ok_or("this isn't a JPEG, PNG, WebP or GIF picture")?;
        let (w, h) = pic::size(data)?;
        let hash = pic::mark(data);
        let _lock = self.lock()?;
        self.refresh();
        if let Some(i) = self.items.iter().find(|i| i.hash == hash) { return Ok(Added { id: i.id.clone(), twice: true }); }
        let (y, m) = month(now());
        let dir = format!("{y}-{m:02}");
        fs::create_dir_all(self.root.join(&dir)).map_err(|e| e.to_string())?;
        let name = Some(plain(&meta.title)).filter(|n| !n.is_empty()).unwrap_or("picture".into());
        let mut n = 1;
        let file = loop { let f = if n == 1 { format!("{dir}/{name}.{}", kind.ext()) } else { format!("{dir}/{name} {n}.{}", kind.ext()) }; if !self.root.join(&f).exists() { break f; } n += 1; };
        let part = self.root.join(".tearsheet").join(format!("{hash}.part"));
        let r = fs::write(&part, data).and_then(|_| fs::rename(&part, self.root.join(&file)));
        if let Err(e) = r { let _ = fs::remove_file(&part); return Err(e.to_string()); }
        let i = Item { id: new_id(), file, w, h, at: now(), hash, meta };
        let id = i.id.clone();
        self.write(&[Line::Add(i)])?;
        self.refresh();
        Ok(Added { id, twice: false })
    }
    pub fn set(&mut self, i: Item) -> Res<()> { let _lock = self.lock()?; self.write(&[Line::Set(i)])?; self.refresh(); Ok(()) }
    fn aside(&self, i: &Item) -> PathBuf { self.root.join(".tearsheet/removed").join(format!("{}.{}", i.id, i.file.rsplit('.').next().unwrap_or(""))) }
    /// Takes pictures out. They wait in .tearsheet/removed for thirty days.
    pub fn remove(&mut self, ids: &[String]) -> Res<()> {
        let _lock = self.lock()?;
        self.refresh();
        let mut l = vec![];
        for i in ids.iter().filter_map(|i| self.get(i)) {
            let to = self.aside(i);
            match fs::rename(self.path(i), &to) { Ok(()) => { let _ = File::options().write(true).open(&to).and_then(|f| f.set_modified(SystemTime::now())); } Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} Err(e) => return Err(e.to_string()) }
            l.push(Line::Del { id: i.id.clone() });
        }
        self.write(&l)?;
        self.refresh();
        Ok(())
    }
    pub fn restore(&mut self, ids: &[String]) -> Res<()> {
        let _lock = self.lock()?;
        self.refresh();
        let mut l = vec![];
        for i in ids.iter().filter_map(|i| self.gone.get(i)) { let p = self.path(i); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } if fs::rename(self.aside(i), p).is_ok() { l.push(Line::Back { id: i.id.clone() }); } }
        self.write(&l)?;
        self.refresh();
        Ok(())
    }
    /// Throws away what was taken out more than thirty days ago.
    pub fn sweep(&self) {
        for e in fs::read_dir(self.root.join(".tearsheet/removed")).into_iter().flatten().flatten() {
            if e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 30 * 86400) { let _ = fs::remove_file(e.path()); }
        }
    }
}
/// Year and month of a time, in UTC.
pub fn month(t: u64) -> (i64, u32) { let z = (t / 86400) as i64 + 719468; let era = z.div_euclid(146097); let d = z.rem_euclid(146097); let y = (d - d / 1460 + d / 36524 - d / 146096) / 365; let n = d - (365 * y + y / 4 - y / 100); let m = (5 * n + 2) / 153; let m = if m < 10 { m + 3 } else { m - 9 }; (y + era * 400 + (m <= 2) as i64, m as u32) }

// ---- what was worked out from the pictures: can be made again at any time ----

pub const DIMS: usize = 640;
pub const THUMB: u32 = 480;
#[derive(Clone)]
pub struct Look { pub at: u64, pub len: u32, pub w: u16, pub h: u16, pub tones: [([u8; 3], u8); TONES], /// How the search model sees it; empty until it has.
    pub seen: Option<Box<([i8; DIMS], f32)>> }
pub struct Looks { dir: PathBuf, pub all: HashMap<String, Look>, read: u64, thumbs: Option<memmap2::Mmap> }
const REC: usize = 16 + 8 + 4 + 2 + 2 + TONES * 4 + 4 + DIMS;

impl Looks {
    /// Each library has its own.
    pub fn open(root: &Path) -> Self { let dir = desk::data().join("looks").join(&pic::mark(root.to_string_lossy().as_bytes())[..12]); let _ = fs::create_dir_all(&dir); let mut s = Self { dir, all: HashMap::new(), read: 0, thumbs: None }; s.refresh(); s }
    pub fn refresh(&mut self) -> bool {
        let Ok(mut f) = File::open(self.dir.join("looks.bin")) else { return false };
        let len = f.metadata().map_or(0, |m| m.len()) / REC as u64 * REC as u64;
        if len == self.read { return false; }
        if len < self.read { self.all.clear(); self.read = 0; }
        let mut b = vec![0; (len - self.read) as usize];
        if f.seek(SeekFrom::Start(self.read)).and_then(|_| f.read_exact(&mut b)).is_err() { return false; }
        self.read = len;
        for r in b.chunks_exact(REC) {
            let n = |a: usize, l: usize| r[a..a + l].iter().rev().fold(0u64, |v, b| v << 8 | *b as u64);
            let mut tones = [([0; 3], 0); TONES];
            for (t, c) in tones.iter_mut().zip(r[32..].chunks_exact(4)) { *t = ([c[0], c[1], c[2]], c[3]); }
            let s = 32 + TONES * 4;
            let k = f32::from_bits(n(s, 4) as u32);
            let seen = (k > 0.0).then(|| Box::new((bytemuck::cast_slice(&r[s + 4..]).try_into().unwrap(), k)));
            self.all.insert(String::from_utf8_lossy(&r[..16]).into_owned(), Look { at: n(16, 8), len: n(24, 4) as u32, w: n(28, 2) as u16, h: n(30, 2) as u16, tones, seen });
        }
        self.thumbs = File::open(self.dir.join("thumbs.bin")).ok().and_then(|f| unsafe { memmap2::Mmap::map(&f) }.ok());
        true
    }
    pub fn thumb(&self, id: &str) -> Option<Vec<u8>> { let l = self.all.get(id)?; self.thumbs.as_ref()?.get(l.at as usize..l.at as usize + l.len as usize).map(|b| b.to_vec()) }
    fn write(&mut self, id: &str, l: &Look) -> std::io::Result<()> {
        let mut r = Vec::with_capacity(REC);
        r.extend(id.as_bytes()); r.resize(16, b' ');
        r.extend(l.at.to_le_bytes()); r.extend(l.len.to_le_bytes()); r.extend(l.w.to_le_bytes()); r.extend(l.h.to_le_bytes());
        for (c, s) in l.tones { r.extend(c); r.push(s); }
        match &l.seen { Some(b) => { r.extend(b.1.to_le_bytes()); r.extend(bytemuck::cast_slice::<i8, u8>(&b.0)); } None => r.resize(REC, 0) }
        OpenOptions::new().create(true).append(true).open(self.dir.join("looks.bin"))?.write_all(&r)
    }
}

/// Works through every picture that has no thumbnail yet or that the model hasn't seen, then ends.
pub fn work(root: &Path, model: &Path, tell: &dyn Fn(usize, usize)) -> Res<()> {
    let first = Looks::open(root);
    loop {
        let lock = OpenOptions::new().create(true).truncate(false).write(true).open(first.dir.join("lock")).map_err(|e| e.to_string())?;
        // Another one is at it already, and will find the new pictures as well.
        if lock.try_lock().is_err() { return Ok(()); }
        let mut looks = Looks::open(root);
        let mut bad = std::collections::HashSet::new();
        let eyes = crate::eyes::Eyes::open(model).ok().filter(|e| e.dims() == DIMS);
        let left = |looks: &Looks, bad: &std::collections::HashSet<String>| -> Res<Vec<(String, PathBuf, bool)>> {
            let s = Shelf::open(root)?;
            Ok(s.items.iter().rev().filter(|i| !bad.contains(&i.id)).filter_map(|i| { let l = looks.all.get(&i.id); (l.is_none() || eyes.is_some() && l.unwrap().seen.is_none()).then(|| (i.id.clone(), s.path(i), l.is_some())) }).collect())
        };
        let mut done = 0;
        loop {
            looks.refresh();
            let todo = left(&looks, &bad)?;
            if todo.is_empty() { break; }
            tell(done, done + todo.len());
            // Thumbnails first: they are quick, and the app waits for them.
            let new: Vec<_> = todo.iter().filter(|t| !t.2).take(24).collect();
            if !new.is_empty() {
                let made = crate::crew::map(new.len(), |i| fs::read(&new[i].1).ok().and_then(|d| pic::read(&d).ok()).map(|p| { let (w, h) = pic::fit(p.w, p.h, THUMB); let t = pic::scale(&p, w, h); (pic::palette(&t), w, h, pic::jpeg(&t, 84)) }));
                let mut f = OpenOptions::new().create(true).append(true).open(looks.dir.join("thumbs.bin")).map_err(|e| e.to_string())?;
                let mut at = f.metadata().map_or(0, |m| m.len());
                for (t, m) in new.iter().zip(made) {
                    let Some((tones, w, h, j)) = m else { bad.insert(t.0.clone()); continue };
                    f.write_all(&j).map_err(|e| e.to_string())?;
                    looks.write(&t.0, &Look { at, len: j.len() as u32, w: w as u16, h: h as u16, tones, seen: None }).map_err(|e| e.to_string())?;
                    at += j.len() as u64;
                }
                continue;
            }
            let Some(eyes) = &eyes else { break };
            // Half of the processor, so that drawing goes on undisturbed.
            let some: Vec<_> = todo.into_iter().take((crate::crew::hands() / 2).max(1)).collect();
            let side = eyes.side() as u32;
            let pics: Vec<Option<Vec<u8>>> = some.iter().map(|t| looks.thumb(&t.0).and_then(|d| pic::read(&d).ok()).map(|p| pic::solid(&pic::scale(&p, side, side)))).collect();
            for (t, p) in some.iter().zip(&pics) { if p.is_none() { bad.insert(t.0.clone()); } }
            let ids: Vec<&String> = some.iter().zip(&pics).filter(|x| x.1.is_some()).map(|x| &x.0.0).collect();
            let seen = eyes.see(&pics.into_iter().flatten().collect::<Vec<_>>());
            done += ids.len();
            for (id, v) in ids.into_iter().zip(seen) { let l = Look { seen: Some(Box::new(small(&v))), ..looks.all[id].clone() }; looks.write(id, &l).map_err(|e| e.to_string())?; }
        }
        drop(lock);
        // Something may have come in between the last look and letting go.
        looks.refresh();
        if left(&looks, &bad)?.is_empty() || eyes.is_none() { return Ok(()); }
    }
}
fn small(v: &[f32]) -> ([i8; DIMS], f32) { let m = v.iter().fold(1e-9f32, |a, b| a.max(b.abs())) / 127.0; let mut o = [0; DIMS]; for (o, v) in o.iter_mut().zip(v) { *o = (v / m).round() as i8; } (o, m) }
pub fn near(a: &([i8; DIMS], f32), q: &[f32]) -> f32 { a.0.chunks_exact(16).zip(q.chunks_exact(16)).map(|(a, q)| { let mut s = 0.0; for i in 0..16 { s += a[i] as f32 * q[i]; } s }).sum::<f32>() * a.1 }
pub fn large(a: &([i8; DIMS], f32)) -> Vec<f32> { a.0.iter().map(|v| *v as f32 * a.1).collect() }

/// Starts the worker as a program of its own that outlives this one.
pub fn start_work(root: &Path) {
    let Ok(me) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(me);
    c.arg("--work").arg(root).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; unsafe { c.pre_exec(|| { libc::setsid(); libc::nice(10); Ok(()) }); } }
    // Below normal, without a window, and out of the group that Chrome ends.
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0100_0000 | 0x0800_0000 | 0x4000); }
    if let Ok(mut c) = c.spawn() { std::thread::spawn(move || { let _ = c.wait(); }); }
}
/// Where the search model lies: beside the app, or with its data.
pub fn model() -> PathBuf {
    const N: &str = "tearsheet-model-1.bin";
    if let Some(p) = std::env::var_os("TEARSHEET_MODEL") { return p.into(); }
    let own = desk::data().join(N);
    if own.exists() { return own; }
    std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(N))).filter(|p| p.exists()).unwrap_or(own)
}

#[cfg(test)]
mod test {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("tearsheet-{n}-{}", new_id())); fs::create_dir_all(&d).unwrap(); d }
    fn some(c: u8) -> Vec<u8> { pic::png(&pic::Pic { w: 40, h: 30, px: [c, 90, 200, 255].repeat(1200) }) }
    #[test]
    fn library() {
        let d = dir("lib");
        let mut a = Shelf::open(&d).unwrap();
        let mut b = Shelf::open(&d).unwrap();
        let m = |t: &str| Meta { title: t.into(), source: "https://example.com/x".into(), ..Default::default() };
        let one = a.add(&some(1), m("Ngư dân / kéo: lưới?")).unwrap();
        assert!(b.refresh() && !b.refresh());
        assert!(b.add(&some(1), m("again")).unwrap().twice);
        let two = b.add(&some(2), m("Ngư dân kéo lưới")).unwrap();
        a.refresh();
        assert_eq!(a.items, b.items);
        assert!(a.items[1].file.ends_with("Ngư dân kéo lưới 2.png"), "{}", a.items[1].file);
        a.remove(&[one.id.clone()]).unwrap();
        b.refresh();
        assert_eq!((b.items.len(), &b.items[0].id), (1, &two.id));
        assert!(!a.root.join(format!("{}", b.items[0].file.replace(" 2", ""))).exists());
        b.restore(&[one.id.clone()]).unwrap();
        a.refresh();
        assert_eq!(a.items.len(), 2);
        assert!(a.path(a.get(&one.id).unwrap()).exists());
        // A line that was cut off, and one from a newer version.
        OpenOptions::new().append(true).open(a.list()).unwrap().write_all(b"{\"op\":\"new\",\"x\":1}\n{\"op\":\"add\",\"id\":\"zz").unwrap();
        a.add(&some(3), m("")).unwrap();
        assert_eq!(Shelf::open(&d).unwrap().items.len(), 3);
        assert!(a.add(b"nonsense", m("")).is_err());
        fs::remove_dir_all(d).unwrap();
        assert_eq!((month(0), month(1_798_300_000)), ((1970, 1), (2026, 12)));
        assert_eq!(plain("  a/b\\c:  ..x.. "), "a b c ..x");
    }
    /// Many programs at once, as when several pictures are saved quickly.
    #[test]
    fn together() {
        let d = dir("many");
        std::thread::scope(|s| for t in 0..8u8 { let d = &d; s.spawn(move || for i in 0..5u8 { Shelf::open(d).unwrap().add(&some(t * 5 + i), Meta::default()).unwrap(); }); });
        assert_eq!(Shelf::open(&d).unwrap().items.len(), 40);
        fs::remove_dir_all(d).unwrap();
    }
}
