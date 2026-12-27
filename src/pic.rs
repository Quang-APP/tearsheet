//! Pictures: reading them, making them small, their colours.
use crate::crew;

pub type Res<T> = Result<T, String>;
#[derive(Clone)]
pub struct Pic { pub w: u32, pub h: u32, pub px: Vec<u8> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Jpeg, Png, Webp, Gif }
impl Kind {
    pub fn of(d: &[u8]) -> Option<Self> {
        if d.starts_with(&[0xff, 0xd8, 0xff]) { Some(Kind::Jpeg) } else if d.starts_with(b"\x89PNG\r\n\x1a\n") { Some(Kind::Png) } else if d.len() > 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" { Some(Kind::Webp) } else if d.starts_with(b"GIF8") { Some(Kind::Gif) } else { None }
    }
    pub fn ext(self) -> &'static str { match self { Kind::Jpeg => "jpg", Kind::Png => "png", Kind::Webp => "webp", Kind::Gif => "gif" } }
}
pub const ENDINGS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];
const MOST: u64 = 220_000_000;

/// How a camera held the picture: 1 is upright, up to 8.
fn turn_of(d: &[u8]) -> u8 {
    let mut i = 2;
    while i + 4 < d.len() && d[i] == 0xff {
        let (m, n) = (d[i + 1], u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize);
        if m == 0xda { break; }
        let Some(b) = d.get(i + 4..i + 2 + n.max(2)) else { break };
        if m == 0xe1 && b.starts_with(b"Exif\0\0") {
            let t = &b[6..];
            let le = t.starts_with(b"II");
            let u16_ = |a: usize| t.get(a..a + 2).map(|x| if le { u16::from_le_bytes([x[0], x[1]]) } else { u16::from_be_bytes([x[0], x[1]]) });
            let u32_ = |a: usize| t.get(a..a + 4).map(|x| { let x = [x[0], x[1], x[2], x[3]]; if le { u32::from_le_bytes(x) } else { u32::from_be_bytes(x) } } as usize);
            let Some(ifd) = u32_(4) else { return 1 };
            for k in 0..u16_(ifd).unwrap_or(0) as usize { let e = ifd + 2 + k * 12; if u16_(e) == Some(0x112) { return u16_(e + 8).unwrap_or(1).clamp(1, 8) as u8; } }
            return 1;
        }
        i += 2 + n;
    }
    1
}
fn turned(p: Pic, t: u8) -> Pic {
    if t < 2 { return p; }
    let (w, h) = (p.w as usize, p.h as usize);
    let (nw, nh) = if t > 4 { (h, w) } else { (w, h) };
    let mut px = vec![0; p.px.len()];
    crew::rows(&mut px, nw * 4, |y, r| for x in 0..nw {
        let (a, b) = match t { 2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y), 5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) };
        r[x * 4..x * 4 + 4].copy_from_slice(&p.px[(b * w + a) * 4..][..4]);
    });
    Pic { w: nw as u32, h: nh as u32, px }
}

/// Width and height as shown, without reading the whole picture.
pub fn size(d: &[u8]) -> Res<(u32, u32)> {
    let e = |x: &dyn std::fmt::Display| x.to_string();
    let (w, h) = match Kind::of(d).ok_or("not a picture this app can read")? {
        Kind::Jpeg => { let mut j = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(d)); j.decode_headers().map_err(|x| e(&x))?; let (w, h) = j.dimensions().ok_or("no size")?; if turn_of(d) > 4 { (h as u32, w as u32) } else { (w as u32, h as u32) } }
        Kind::Png => { let r = png::Decoder::new(std::io::Cursor::new(d)).read_info().map_err(|x| e(&x))?; (r.info().width, r.info().height) }
        Kind::Webp => image_webp::WebPDecoder::new(std::io::Cursor::new(d)).map_err(|x| e(&x))?.dimensions(),
        Kind::Gif => { let r = gif::DecodeOptions::new().read_info(d).map_err(|x| e(&x))?; (r.width() as u32, r.height() as u32) }
    };
    if w == 0 || h == 0 || w as u64 * h as u64 > MOST { return Err("the picture is too large".into()); }
    Ok((w, h))
}
pub fn read(d: &[u8]) -> Res<Pic> {
    size(d)?;
    let e = |x: &dyn std::fmt::Display| x.to_string();
    match Kind::of(d).unwrap() {
        Kind::Jpeg => {
            use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};
            let o = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA).set_max_width(65535).set_max_height(65535).set_strict_mode(false);
            let mut j = zune_jpeg::JpegDecoder::new_with_options(std::io::Cursor::new(d), o);
            let px = j.decode().map_err(|x| e(&x))?;
            let (w, h) = j.dimensions().ok_or("no size")?;
            if px.len() != w * h * 4 { return Err("this kind of JPEG can't be read".into()); }
            Ok(turned(Pic { w: w as u32, h: h as u32, px }, turn_of(d)))
        }
        Kind::Png => {
            let mut p = png::Decoder::new(std::io::Cursor::new(d));
            p.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
            let mut r = p.read_info().map_err(|x| e(&x))?;
            let mut b = vec![0; r.output_buffer_size().ok_or("the picture is too large")?];
            let i = r.next_frame(&mut b).map_err(|x| e(&x))?;
            b.truncate(i.buffer_size());
            let px = match i.color_type { png::ColorType::Rgba => b, png::ColorType::GrayscaleAlpha => b.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(), _ => return Err("this kind of PNG can't be read".into()) };
            Ok(Pic { w: i.width, h: i.height, px })
        }
        Kind::Webp => {
            let mut r = image_webp::WebPDecoder::new(std::io::Cursor::new(d)).map_err(|x| e(&x))?;
            let (w, h) = r.dimensions();
            let mut b = vec![0; r.output_buffer_size().ok_or("the picture is too large")?];
            r.read_image(&mut b).map_err(|x| e(&x))?;
            Ok(Pic { w, h, px: if r.has_alpha() { b } else { b.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect() } })
        }
        Kind::Gif => {
            let mut o = gif::DecodeOptions::new();
            o.set_color_output(gif::ColorOutput::RGBA);
            let mut r = o.read_info(d).map_err(|x| e(&x))?;
            let (w, h) = (r.width() as usize, r.height() as usize);
            let f = r.read_next_frame().map_err(|x| e(&x))?.ok_or("an empty GIF")?;
            let mut px = vec![0; w * h * 4];
            for y in 0..f.height as usize { for x in 0..f.width as usize { let (a, b) = (x + f.left as usize, y + f.top as usize); if a < w && b < h { px[(b * w + a) * 4..][..4].copy_from_slice(&f.buffer[(y * f.width as usize + x) * 4..][..4]); } } }
            Ok(Pic { w: w as u32, h: h as u32, px })
        }
    }
}

/// Makes it smaller by averaging, or larger by blending. See-through parts keep their colour out of it.
pub fn scale(p: &Pic, w: u32, h: u32) -> Pic {
    let (w, h) = (w.max(1), h.max(1));
    if (w, h) == (p.w, p.h) { return p.clone(); }
    // For each new point: the first old one, and how much each of them counts.
    let marks = |n: u32, m: u32| -> Vec<(usize, Vec<f32>)> {
        let k = n as f32 / m as f32;
        let reach = k.max(1.0);
        (0..m).map(|i| {
            let c = (i as f32 + 0.5) * k - 0.5;
            let a = (c - reach).ceil().max(0.0) as usize;
            let b = ((c + reach).floor() as usize).min(n as usize - 1);
            let mut v: Vec<f32> = (a..=b).map(|j| (1.0 - (j as f32 - c).abs() / reach).max(0.0)).collect();
            let s: f32 = v.iter().sum();
            if s > 0.0 { for x in &mut v { *x /= s; } } else { v = vec![1.0]; }
            (a, v)
        }).collect()
    };
    let (mx, my) = (marks(p.w, w), marks(p.h, h));
    let mut mid = vec![0f32; w as usize * p.h as usize * 4];
    let (pw, ww) = (p.w as usize, w as usize);
    crew::each(mid.chunks_mut(ww * 4 * 32).enumerate().collect(), |(k, c)| for (i, r) in c.chunks_mut(ww * 4).enumerate() {
        let row = &p.px[(k * 32 + i) * pw * 4..][..pw * 4];
        for (o, (a, v)) in r.chunks_exact_mut(4).zip(&mx) { for (s, q) in row[a * 4..].chunks_exact(4).zip(v) { let al = s[3] as f32 * q; o[0] += s[0] as f32 * al; o[1] += s[1] as f32 * al; o[2] += s[2] as f32 * al; o[3] += al; } }
    });
    let mut px = vec![0u8; ww * h as usize * 4];
    crew::rows(&mut px, ww * 4, |y, r| {
        let mut sum = vec![0f32; ww * 4];
        let (a, v) = &my[y];
        for (j, q) in v.iter().enumerate() { for (s, m) in sum.iter_mut().zip(&mid[(a + j) * ww * 4..][..ww * 4]) { *s += m * q; } }
        for (o, s) in r.chunks_exact_mut(4).zip(sum.chunks_exact(4)) { let al = s[3]; let d = 1.0 / al.max(1e-3); o[0] = (s[0] * d + 0.5) as u8; o[1] = (s[1] * d + 0.5) as u8; o[2] = (s[2] * d + 0.5) as u8; o[3] = (al + 0.5) as u8; }
    });
    Pic { w, h, px }
}
/// Its size when it has to fit into a square.
pub fn fit(w: u32, h: u32, side: u32) -> (u32, u32) { let k = (side as f32 / w.max(h) as f32).min(1.0); (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1)) }
/// On a light grey, without see-through parts.
pub fn solid(p: &Pic) -> Vec<u8> { p.px.chunks_exact(4).flat_map(|c| { let a = c[3] as u32; let f = |v: u8| ((v as u32 * a + 236 * (255 - a)) / 255) as u8; [f(c[0]), f(c[1]), f(c[2])] }).collect() }
pub fn jpeg(p: &Pic, quality: u8) -> Vec<u8> { let mut o = vec![]; let _ = jpeg_encoder::Encoder::new(&mut o, quality).encode(&solid(p), p.w as u16, p.h as u16, jpeg_encoder::ColorType::Rgb); o }
pub fn png(p: &Pic) -> Vec<u8> { let mut o = vec![]; { let mut e = png::Encoder::new(&mut o, p.w, p.h); e.set_color(png::ColorType::Rgba); e.set_compression(png::Compression::Fast); if let Ok(mut w) = e.write_header() { let _ = w.write_image_data(&p.px); } } o }

/// A colour where equal steps look equally far apart: lightness, green to red, blue to yellow; each about -100..100.
pub fn lab(c: [u8; 3]) -> [f32; 3] {
    let l = c.map(|v| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } });
    let a = (0.41222147 * l[0] + 0.53633254 * l[1] + 0.051445995 * l[2]).cbrt();
    let b = (0.2119035 * l[0] + 0.6806995 * l[1] + 0.10739696 * l[2]).cbrt();
    let d = (0.08830246 * l[0] + 0.28171884 * l[1] + 0.6299787 * l[2]).cbrt();
    [100.0 * (0.21045426 * a + 0.7936178 * b - 0.004072047 * d), 250.0 * (1.9779985 * a - 2.4285922 * b + 0.4505937 * d), 250.0 * (0.025904037 * a + 0.78277177 * b - 0.80867577 * d)]
}
pub const TONES: usize = 5;
/// Its main colours, largest first, and the share of each (of 255).
pub fn palette(p: &Pic) -> [([u8; 3], u8); TONES] {
    let (w, h) = fit(p.w, p.h, 72);
    let s = solid(&scale(p, w, h));
    let pts: Vec<([f32; 3], [u8; 3])> = s.chunks_exact(3).map(|c| (lab([c[0], c[1], c[2]]), [c[0], c[1], c[2]])).collect();
    let far = |a: &[f32; 3], b: &[f32; 3]| (a[0] - b[0]).powi(2) * 0.6 + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
    const N: usize = 9;
    // Starts far apart, then settles.
    let mut mid = vec![pts[pts.len() / 2].0];
    while mid.len() < N { let f = pts.iter().step_by(3).map(|q| mid.iter().map(|m| far(m, &q.0)).fold(f32::MAX, f32::min)); let i = f.enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0 * 3; mid.push(pts[i].0); }
    let mut n = [0usize; N];
    let mut rgb = [[0f32; 3]; N];
    for _ in 0..8 {
        let mut sum = [[0f32; 3]; N]; n = [0; N]; rgb = [[0.0; 3]; N];
        for (q, c) in &pts { let i = (0..N).min_by(|a, b| far(&mid[*a], q).total_cmp(&far(&mid[*b], q))).unwrap(); n[i] += 1; for k in 0..3 { sum[i][k] += q[k]; rgb[i][k] += c[k] as f32; } }
        for i in 0..N { if n[i] > 0 { mid[i] = sum[i].map(|v| v / n[i] as f32); } }
    }
    // Colours that look alike count as one; a strong colour counts even when small.
    let mut all: Vec<([f32; 3], f32, f32, [f32; 3])> = (0..N).filter(|i| n[*i] > 0).map(|i| { let share = n[i] as f32 / pts.len() as f32; (mid[i], share, share * (1.0 + (mid[i][1].hypot(mid[i][2]) / 22.0)), rgb[i].map(|v| v / n[i] as f32)) }).collect();
    all.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut out: Vec<([f32; 3], f32, [f32; 3])> = vec![];
    for (m, s, _, c) in all { if let Some(o) = out.iter_mut().find(|o| far(&o.0, &m) < 60.0) { o.1 += s; } else if out.len() < TONES { out.push((m, s, c)); } }
    let mut r = [([0; 3], 0); TONES];
    for (r, o) in r.iter_mut().zip(out) { *r = (o.2.map(|v| v.round() as u8), (o.1 * 255.0).clamp(1.0, 255.0) as u8); }
    r
}
/// A number that is the same for the same bytes and no others.
pub fn mark(d: &[u8]) -> String {
    let (mut a, mut b) = (0x9e3779b97f4a7c15u64 ^ d.len() as u64, 0xc2b2ae3d27d4eb4fu64);
    let mix = |mut x: u64| { x ^= x >> 32; x = x.wrapping_mul(0xd6e8feb86659fd93); x ^= x >> 32; x = x.wrapping_mul(0xd6e8feb86659fd93); x ^ x >> 32 };
    for c in d.chunks(8) { let mut w = [0; 8]; w[..c.len()].copy_from_slice(c); let v = u64::from_le_bytes(w); a = mix(a ^ v).wrapping_add(b); b = mix(b.rotate_left(23) ^ v.wrapping_mul(0xa0761d6478bd642f)); }
    format!("{:016x}{:016x}", mix(a), mix(b ^ a))
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn there_and_back() {
        let (w, h) = (90, 60);
        let p = Pic { w, h, px: (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); if x < 60 { [200, 30, 20, 255] } else if y < 30 { [20, 40, 190, 255] } else { [240, 240, 240, 255] } }).collect() };
        for d in [png(&p), jpeg(&p, 95)] { let q = read(&d).unwrap(); assert_eq!(((q.w, q.h), size(&d).unwrap()), ((w, h), (w, h))); assert!(q.px.iter().zip(&p.px).filter(|(a, b)| a.abs_diff(**b) > 24).count() < 900); }
        let t = palette(&p);
        assert!(t[0].0[0] > 180 && t[0].0[2] < 50 && t[0].1.abs_diff(170) < 12, "{t:?}");
        assert!(t.iter().any(|c| c.0[2] > 170 && c.0[0] < 60));
        let s = scale(&p, 9, 6);
        assert_eq!(&s.px[..4], &[200, 30, 20, 255]);
        let q = turned(p.clone(), 6);
        assert_eq!((q.w, q.h, &q.px[..3]), (60, 90, &[200u8, 30, 20][..]));
        assert_eq!(turned(q, 8).px, p.px);
        assert_ne!(mark(b"a"), mark(b"b")); assert_eq!(mark(b"abc").len(), 32);
        for junk in [&b"\xff\xd8\xff\xe1"[..], b"RIFF1234WEBPxxxx", b"GIF89a", b"\x89PNG\r\n\x1a\nzzzz", b"", b"hello"] { assert!(read(junk).is_err()); }
    }
}
