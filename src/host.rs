//! What Chrome talks to. Chrome itself starts this program when the extension saves something, lets only our
//! extension speak with it, and it ends right after. Messages: a length (u32), then JSON.
use crate::{board, shelf::{self, Meta, Shelf}, studio::Settings};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{io::{Read, Write}, path::PathBuf};

/// The extension's name in Chrome, which follows from the key in chrome/manifest.json.
pub const EXTENSION: &str = include_str!("../chrome/id.txt");

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Ask {
    Hello,
    /// A part of a picture, in base64. `last` ends it.
    Save { data: String, #[serde(default)] last: bool, #[serde(default)] meta: Meta, #[serde(default)] board: String },
    Undo { id: String },
    Open,
}
pub fn run() {
    let (mut i, mut o) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut data = vec![];
    loop {
        let mut n = [0; 4];
        if i.read_exact(&mut n).is_err() { return; }
        let n = u32::from_ne_bytes(n) as usize;
        // More than Chrome itself lets through.
        if n > 80 << 20 { return; }
        let mut b = vec![0; n];
        if i.read_exact(&mut b).is_err() { return; }
        let mut r = answer(&b, &mut data).unwrap_or_else(|e| json!({ "ok": false, "error": e }));
        r["lang"] = json!(if Settings::load().lang == crate::i18n::Lang::Vi { "vi" } else { "en" });
        let b = serde_json::to_vec(&r).unwrap();
        if o.write_all(&(b.len() as u32).to_ne_bytes()).and_then(|_| o.write_all(&b)).and_then(|_| o.flush()).is_err() { return; }
    }
}
fn answer(b: &[u8], data: &mut Vec<u8>) -> Result<Value, String> {
    let root = Settings::load().root();
    let ask: Ask = serde_json::from_slice(b).map_err(|_| "the extension and the app don't fit together; update both".to_string())?;
    Ok(match ask {
        Ask::Hello => { let s = Shelf::open(&root)?; mark_seen(); json!({ "ok": true, "version": crate::brand::VERSION, "count": s.items.len(), "boards": board::all(&root).iter().map(|b| json!({ "id": b.id, "name": b.name })).collect::<Vec<_>>() }) }
        Ask::Save { data: d, last, meta, board: to } => {
            data.extend(unbase(&d).ok_or("the picture came broken")?);
            if data.len() > 200 << 20 { data.clear(); return Err("the picture is too large".into()); }
            if !last { return Ok(json!({ "ok": true, "more": true })); }
            let d = std::mem::take(data);
            let mut s = Shelf::open(&root)?;
            let meta = Meta { title: clean(&meta.title, 200), artist: clean(&meta.artist, 120), source: Some(meta.source).filter(|s| s.starts_with("http") && s.len() < 2000).unwrap_or_default(), seconds: meta.seconds };
            let a = s.add(&d, meta)?;
            if !to.is_empty() && let Some(mut b) = board::all(&root).into_iter().find(|b| b.id == to) { let i = s.get(&a.id).unwrap().clone(); b.add(&[&i]); b.save(&root)?; }
            mark_seen();
            shelf::start_work(&root);
            json!({ "ok": true, "id": a.id, "twice": a.twice, "count": s.items.len() })
        }
        Ask::Undo { id } => { Shelf::open(&root)?.remove(&[id])?; json!({ "ok": true }) }
        Ask::Open => { if let Ok(me) = std::env::current_exe() { let _ = std::process::Command::new(me).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); } json!({ "ok": true }) }
    })
}
fn clean(s: &str, n: usize) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(n).collect() }
/// The app shows that Chrome has found it.
fn seen_file() -> PathBuf { crate::desk::data().join("chrome-seen") }
fn mark_seen() { let _ = std::fs::create_dir_all(crate::desk::data()); let _ = std::fs::write(seen_file(), b""); }
pub fn seen() -> bool { seen_file().exists() }

pub fn unbase(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut v, mut n) = (0u32, 0);
    for c in s.bytes() {
        let d = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, b'=' => break, _ => return None };
        v = v << 6 | d as u32; n += 6;
        if n >= 8 { n -= 8; out.push((v >> n) as u8); }
    }
    Some(out)
}

/// The browsers on this computer that can use the extension: a name, and the folder for the note that tells
/// them where this program is.
#[cfg(target_os = "linux")]
fn browsers() -> Vec<(&'static str, PathBuf)> {
    let Some(h) = std::env::var_os("HOME").map(PathBuf::from) else { return vec![] };
    let c = h.join(".config");
    [("Chrome", "google-chrome"), ("Chrome Beta", "google-chrome-beta"), ("Chromium", "chromium"), ("Brave", "BraveSoftware/Brave-Browser"), ("Edge", "microsoft-edge"), ("Vivaldi", "vivaldi")].into_iter().map(|(n, d)| (n, c.join(d))).filter(|b| b.1.is_dir()).collect()
}
/// Tells the browsers where this program is. Answers which ones were told.
pub fn join() -> Result<Vec<&'static str>, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let note = |path: &std::path::Path| serde_json::to_vec_pretty(&json!({ "name": crate::brand::HOST, "description": format!("{} takes in saved pictures", crate::brand::NAME), "path": path, "type": "stdio", "allowed_origins": [format!("chrome-extension://{}/", EXTENSION.trim())] })).unwrap();
    let mut told = vec![];
    #[cfg(target_os = "linux")]
    for (n, d) in browsers() { let d = d.join("NativeMessagingHosts"); std::fs::create_dir_all(&d).and_then(|_| std::fs::write(d.join(format!("{}.json", crate::brand::HOST)), note(&me))).map_err(|e| e.to_string())?; told.push(n); }
    #[cfg(windows)]
    {
        let f = crate::desk::data().join(format!("{}.json", crate::brand::HOST));
        std::fs::create_dir_all(crate::desk::data()).and_then(|_| std::fs::write(&f, note(&me))).map_err(|e| e.to_string())?;
        for (n, k) in [("Chrome", "Google\\Chrome"), ("Edge", "Microsoft\\Edge"), ("Brave", "BraveSoftware\\Brave-Browser")] {
            let ok = std::process::Command::new("reg").args(["add", &format!("HKCU\\Software\\{k}\\NativeMessagingHosts\\{}", crate::brand::HOST), "/ve", "/t", "REG_SZ", "/d"]).arg(&f).arg("/f").output().is_ok_and(|o| o.status.success());
            if ok { told.push(n); }
        }
    }
    let _ = &note;
    Ok(told)
}
/// Takes the notes away again, when the app is removed.
pub fn leave() {
    #[cfg(target_os = "linux")]
    for (_, d) in browsers() { let _ = std::fs::remove_file(d.join("NativeMessagingHosts").join(format!("{}.json", crate::brand::HOST))); }
    #[cfg(windows)]
    for k in ["Google\\Chrome", "Microsoft\\Edge", "BraveSoftware\\Brave-Browser"] { let _ = std::process::Command::new("reg").args(["delete", &format!("HKCU\\Software\\{k}\\NativeMessagingHosts\\{}", crate::brand::HOST), "/f"]).output(); }
}
/// Chrome from a software store lives in a box of its own and can't start other programs.
pub fn boxed() -> bool { cfg!(target_os = "linux") && std::env::var_os("HOME").map(PathBuf::from).is_some_and(|h| h.join(".var/app/com.google.Chrome").is_dir() && !h.join(".config/google-chrome").is_dir()) }

