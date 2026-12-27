//! Reads pictures and words into the same kind of list of numbers, so that a description finds the pictures
//! it fits. The model is OpenCLIP's ViT-B-16-plus-240 in 8 bits (tools/model.py). Everything runs here, on the
//! processor: the file is mapped, one layer at a time is unpacked, and nothing stays behind afterwards.
use memmap2::Mmap;
use serde::Deserialize;
use std::{collections::HashMap, path::Path, sync::OnceLock};

#[derive(Deserialize)]
struct Entry { at: usize, shape: Vec<usize>, kind: String, #[serde(default)] data: usize }
#[derive(Deserialize)]
struct Head { format: String, version: u32, side: usize, patch: usize, width: usize, layers: usize, heads: usize, text_width: usize, text_layers: usize, text_heads: usize, dims: usize, scale: f32, mean: [f32; 3], std: [f32; 3], tensors: HashMap<String, Entry> }

pub struct Eyes { map: Mmap, base: usize, h: Head, bpe: OnceLock<Bpe> }

/// Numbers of one matrix or list, unpacked.
type Row = Vec<f32>;

impl Eyes {
    pub fn open(p: &Path) -> Result<Self, String> {
        let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
        let map = unsafe { Mmap::map(&f) }.map_err(|e| e.to_string())?;
        let bad = || "the search model is damaged".to_string();
        if map.len() < 16 || &map[..8] != b"TEARMODL" { return Err(bad()); }
        let n = u32::from_le_bytes(map[12..16].try_into().unwrap()) as usize;
        let h: Head = serde_json::from_slice(map.get(16..16 + n).ok_or_else(bad)?).map_err(|_| bad())?;
        if h.format != "tearsheet-model" || h.version != 1 { return Err(bad()); }
        let base = 16 + n;
        for e in h.tensors.values() {
            let size: usize = e.shape.iter().product();
            let end = match e.kind.as_str() { "f32" => e.at + size * 4, "i8" => e.data + size, _ => e.at + size };
            if base + end > map.len() { return Err(bad()); }
        }
        Ok(Self { map, base, h, bpe: OnceLock::new() })
    }
    pub fn dims(&self) -> usize { self.h.dims }
    pub fn side(&self) -> usize { self.h.side }
    pub fn scale(&self) -> f32 { self.h.scale }

    fn list(&self, name: &str) -> Row {
        let e = &self.h.tensors[name];
        let n: usize = e.shape.iter().product();
        let b = &self.map[self.base + e.at..][..n * 4];
        b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
    }
    /// A matrix as it is used: rows by columns.
    fn matrix(&self, name: &str, out: &mut Row) {
        let e = &self.h.tensors[name];
        let (r, c) = (e.shape[0], e.shape[1]);
        let s = &self.map[self.base + e.at..][..r * 4];
        let d: &[i8] = bytemuck::cast_slice(&self.map[self.base + e.data..][..r * c]);
        out.clear();
        out.reserve(r * c);
        for (row, s) in d.chunks_exact(c).zip(s.chunks_exact(4)) { let s = f32::from_le_bytes(s.try_into().unwrap()); out.extend(row.iter().map(|v| *v as f32 * s)); }
    }
    /// One row of a matrix, for the list of words.
    fn row(&self, name: &str, i: usize) -> Row {
        let e = &self.h.tensors[name];
        let c = e.shape[1];
        let s = f32::from_le_bytes(self.map[self.base + e.at + i * 4..][..4].try_into().unwrap());
        let d: &[i8] = bytemuck::cast_slice(&self.map[self.base + e.data + i * c..][..c]);
        d.iter().map(|v| *v as f32 * s).collect()
    }

    /// Runs one tower over several inputs at once; each has its own thread, all share the unpacked layer.
    fn tower(&self, pre: &str, layers: usize, heads: usize, width: usize, all: &mut [Row], causal: bool) {
        let mut l = Layer::default();
        for i in 0..layers {
            let n = |m: &str| format!("{pre}.{i}.{m}");
            self.matrix(&n("qkv"), &mut l.qkv); self.matrix(&n("out"), &mut l.out); self.matrix(&n("up"), &mut l.up); self.matrix(&n("down"), &mut l.down);
            l.qkv_b = self.list(&n("qkv.b")); l.out_b = self.list(&n("out.b")); l.up_b = self.list(&n("up.b")); l.down_b = self.list(&n("down.b"));
            l.n1 = [self.list(&n("n1")), self.list(&n("n1.b"))]; l.n2 = [self.list(&n("n2")), self.list(&n("n2.b"))];
            let l = &l;
            if all.len() == 1 { l.run(&mut all[0], width, heads, causal); } else { std::thread::scope(|s| for x in all.iter_mut() { s.spawn(move || l.run(x, width, heads, causal)); }); }
        }
    }

    /// Pictures of `side` by `side`, three bytes for each point, into lists of length one.
    pub fn see(&self, pics: &[Vec<u8>]) -> Vec<Row> {
        let (h, w) = (&self.h, self.h.width);
        let n = h.side / h.patch;
        let mut m = vec![]; self.matrix("v.patch", &mut m);
        let (class, place) = (self.list("v.class"), self.list("v.place"));
        let (pre, pre_b) = (self.list("v.pre"), self.list("v.pre.b"));
        let mut all: Vec<Row> = pics.iter().map(|px| {
            assert_eq!(px.len(), h.side * h.side * 3);
            let p = h.patch;
            let size = p * p * 3;
            let mut cut = vec![0f32; n * n * size];
            for y in 0..h.side { for x in 0..h.side { for c in 0..3 {
                let v = (px[(y * h.side + x) * 3 + c] as f32 / 255.0 - h.mean[c]) / h.std[c];
                cut[(y / p * n + x / p) * size + c * p * p + (y % p) * p + x % p] = v;
            } } }
            let mut t = vec![0f32; (n * n + 1) * w];
            t[..w].copy_from_slice(&class);
            mul(n * n, size, w, &cut, &m, &mut t[w..]);
            for (a, b) in t.iter_mut().zip(&place) { *a += b; }
            norm(&mut t, &pre, &pre_b);
            t
        }).collect();
        self.tower("v", h.layers, h.heads, w, &mut all, false);
        let (post, post_b, proj) = (self.list("v.norm"), self.list("v.norm.b"), self.list("v.proj"));
        all.into_iter().map(|t| { let mut c = t[..w].to_vec(); norm(&mut c, &post, &post_b); self.done(&c, &proj) }).collect()
    }
    fn done(&self, x: &[f32], proj: &[f32]) -> Row { let mut o = vec![0f32; self.h.dims]; mul(1, x.len(), self.h.dims, x, proj, &mut o); unit(&mut o); o }

    /// English words into lists of length one.
    pub fn read(&self, texts: &[String]) -> Vec<Row> {
        let (h, w) = (&self.h, self.h.text_width);
        let place = self.list("t.place");
        let max = place.len() / w;
        let bpe = self.bpe.get_or_init(|| { let e = &h.tensors["merges"]; Bpe::new(&String::from_utf8_lossy(&self.map[self.base + e.at..][..e.shape[0]])) });
        let mut all: Vec<Row> = texts.iter().map(|t| {
            let mut ids = bpe.ids(t);
            ids.truncate(max - 2);
            // What follows the end sign can't change it, so nothing follows.
            let ids = std::iter::once(bpe.start).chain(ids).chain([bpe.start + 1]);
            let mut x: Row = ids.flat_map(|i| self.row("t.words", i as usize)).collect();
            for (a, b) in x.iter_mut().zip(&place) { *a += b; }
            x
        }).collect();
        self.tower("t", h.text_layers, h.text_heads, w, &mut all, true);
        let (post, post_b, proj) = (self.list("t.norm"), self.list("t.norm.b"), self.list("t.proj"));
        all.into_iter().map(|t| { let mut c = t[t.len() - w..].to_vec(); norm(&mut c, &post, &post_b); self.done(&c, &proj) }).collect()
    }
}

pub fn unit(v: &mut [f32]) { let l = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9); for x in v { *x /= l; } }

/// `n` rows of `a` (each `k` long) times the matrix `m` (kept as `out` rows of `k`): `n` rows of `out`.
fn mul(n: usize, k: usize, out: usize, a: &[f32], m: &[f32], to: &mut [f32]) {
    assert!(a.len() >= n * k && m.len() >= out * k && to.len() >= n * out);
    // SAFETY: the sizes were checked just above.
    unsafe { matrixmultiply::sgemm(n, k, out, 1.0, a.as_ptr(), k as isize, 1, m.as_ptr(), 1, k as isize, 0.0, to.as_mut_ptr(), out as isize, 1) }
}
fn norm(x: &mut [f32], w: &[f32], b: &[f32]) {
    for r in x.chunks_exact_mut(w.len()) {
        let n = w.len() as f32;
        let mean = r.iter().sum::<f32>() / n;
        let var = r.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n;
        let s = 1.0 / (var + 1e-5).sqrt();
        for ((v, w), b) in r.iter_mut().zip(w).zip(b) { *v = (*v - mean) * s * w + b; }
    }
}
/// The bent line between two layers: x times the share of a bell curve left of x.
fn gelu(x: &mut [f32]) {
    for v in x {
        // Abramowitz and Stegun 7.1.26, good to 1.5e-7.
        let z = *v * std::f32::consts::FRAC_1_SQRT_2;
        let a = z.abs();
        let t = 1.0 / (1.0 + 0.3275911 * a);
        let e = 1.0 - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-a * a).exp();
        *v *= 0.5 * (1.0 + e.copysign(z));
    }
}
#[derive(Default)]
struct Layer { qkv: Row, out: Row, up: Row, down: Row, qkv_b: Row, out_b: Row, up_b: Row, down_b: Row, n1: [Row; 2], n2: [Row; 2] }
impl Layer {
    fn run(&self, x: &mut [f32], w: usize, heads: usize, causal: bool) {
        let n = x.len() / w;
        let d = w / heads;
        let add = |t: &mut [f32], b: &[f32]| for r in t.chunks_exact_mut(b.len()) { for (v, b) in r.iter_mut().zip(b) { *v += b; } };
        let mut y = x.to_vec();
        norm(&mut y, &self.n1[0], &self.n1[1]);
        let mut q = vec![0f32; n * w * 3];
        mul(n, w, w * 3, &y, &self.qkv, &mut q);
        add(&mut q, &self.qkv_b);
        let scale = 1.0 / (d as f32).sqrt();
        let mut near = vec![0f32; n * n];
        for h in 0..heads {
            // SAFETY: every step stays inside q (n rows of 3w), near (n by n) and y (n rows of w).
            unsafe {
                let s = (w * 3) as isize;
                let at = |k: usize| q.as_ptr().add(k * w + h * d);
                matrixmultiply::sgemm(n, d, n, scale, at(0), s, 1, at(1), 1, s, 0.0, near.as_mut_ptr(), n as isize, 1);
                for (i, r) in near.chunks_exact_mut(n).enumerate() {
                    let r = if causal { r[i + 1..].fill(0.0); &mut r[..=i] } else { r };
                    let top = r.iter().fold(f32::MIN, |a, b| a.max(*b));
                    let mut sum = 0.0;
                    for v in r.iter_mut() { *v = (*v - top).exp(); sum += *v; }
                    for v in r { *v /= sum; }
                }
                matrixmultiply::sgemm(n, n, d, 1.0, near.as_ptr(), n as isize, 1, at(2), s, 1, 0.0, y.as_mut_ptr().add(h * d), w as isize, 1);
            }
        }
        let mut o = vec![0f32; n * w];
        mul(n, w, w, &y, &self.out, &mut o);
        add(&mut o, &self.out_b);
        for (a, b) in x.iter_mut().zip(&o) { *a += b; }
        y.copy_from_slice(x);
        norm(&mut y, &self.n2[0], &self.n2[1]);
        let k = self.up_b.len();
        let mut u = vec![0f32; n * k];
        mul(n, w, k, &y, &self.up, &mut u);
        add(&mut u, &self.up_b);
        gelu(&mut u);
        mul(n, k, w, &u, &self.down, &mut o);
        add(&mut o, &self.down_b);
        for (a, b) in x.iter_mut().zip(&o) { *a += b; }
    }
}

/// Cuts words into the pieces the model knows.
struct Bpe { ids: HashMap<String, u32>, ranks: HashMap<(String, String), u32>, letters: [char; 256], start: u32 }
impl Bpe {
    fn new(merges: &str) -> Self {
        let mut letters = ['\0'; 256];
        let mut order = vec![];
        let plain = |b: u32| (33..=126).contains(&b) || (161..=172).contains(&b) || (174..=255).contains(&b);
        for b in (0..256).filter(|b| plain(*b)) { letters[b as usize] = char::from_u32(b).unwrap(); order.push(letters[b as usize].to_string()); }
        for (n, b) in (0..256).filter(|b| !plain(*b)).enumerate() { letters[b as usize] = char::from_u32(256 + n as u32).unwrap(); order.push(letters[b as usize].to_string()); }
        let ends: Vec<String> = order.iter().map(|c| format!("{c}</w>")).collect();
        order.extend(ends);
        let mut ranks = HashMap::new();
        for (i, l) in merges.lines().enumerate() { if let Some((a, b)) = l.split_once(' ') { order.push(format!("{a}{b}")); ranks.insert((a.to_string(), b.to_string()), i as u32); } }
        let start = order.len() as u32;
        Self { ids: order.into_iter().enumerate().map(|(i, s)| (s, i as u32)).collect(), ranks, letters, start }
    }
    fn ids(&self, text: &str) -> Vec<u32> {
        let mut out = vec![];
        for w in pieces(&text.to_lowercase()) {
            let mut p: Vec<String> = w.bytes().map(|b| self.letters[b as usize].to_string()).collect();
            if let Some(l) = p.last_mut() { l.push_str("</w>"); }
            while let Some((r, _)) = p.windows(2).enumerate().filter_map(|(i, w)| Some((i, *self.ranks.get(&(w[0].clone(), w[1].clone()))?))).min_by_key(|x| x.1) {
                let pair = (p[r].clone(), p[r + 1].clone());
                let mut next = Vec::with_capacity(p.len());
                let mut i = 0;
                while i < p.len() { if i + 1 < p.len() && p[i] == pair.0 && p[i + 1] == pair.1 { next.push(format!("{}{}", p[i], p[i + 1])); i += 2; } else { next.push(std::mem::take(&mut p[i])); i += 1; } }
                p = next;
            }
            out.extend(p.iter().filter_map(|p| self.ids.get(p)));
        }
        out
    }
}
/// Runs of letters, single digits, and runs of other signs; the short English endings stand alone.
fn pieces(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(c) = s[at..].chars().next() {
        let rest = &s[at..];
        if c.is_whitespace() { at += c.len_utf8(); continue; }
        if c == '\'' && let Some(e) = ["'s", "'t", "'re", "'ve", "'m", "'ll", "'d"].into_iter().find(|e| rest.starts_with(e)) { out.push(&rest[..e.len()]); at += e.len(); continue; }
        let kind = |c: char| if c.is_alphabetic() { 0 } else if c.is_numeric() { 1 } else if c.is_whitespace() { 3 } else { 2 };
        let k = kind(c);
        let n = if k == 1 { c.len_utf8() } else { rest.char_indices().find(|(_, d)| kind(*d) != k).map_or(rest.len(), |x| x.0) };
        out.push(&rest[..n]);
        at += n;
    }
    out
}
