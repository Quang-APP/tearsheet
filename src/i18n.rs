//! English and Vietnamese. The English words are the key, so the code stays readable;
//! a test makes sure that every one of them has its Vietnamese.
use std::{cell::Cell, collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Lang { #[default] En, Vi }

thread_local!(static NOW: Cell<Lang> = const { Cell::new(Lang::En) });
static ALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set(l: Lang) { NOW.set(l); ALL.store(l == Lang::Vi, std::sync::atomic::Ordering::Relaxed); }
/// The language as other threads see it.
pub fn shared() -> Lang { if ALL.load(std::sync::atomic::Ordering::Relaxed) { Lang::Vi } else { Lang::En } }
pub fn now() -> Lang { NOW.get() }

pub fn tr(s: &'static str) -> &'static str {
    if now() == Lang::En { return s; }
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| table().collect()).get(s).copied().unwrap_or(s)
}
/// Pairs from vi.txt: a line of English, a line of Vietnamese, an empty line. `\n` stands for a new line.
pub fn table() -> impl Iterator<Item = (&'static str, &'static str)> {
    fn un(s: &'static str) -> &'static str { if s.contains("\\n") { Box::leak(s.replace("\\n", "\n").into_boxed_str()) } else { s } }
    include_str!("vi.txt").split("\n\n").filter_map(|p| p.trim_matches('\n').split_once('\n')).map(|(a, b)| (un(a), un(b)))
}
/// For words that are not known when the app is built, such as parts of a longer text.
pub fn find(s: &str) -> &str {
    if now() == Lang::En { return s; }
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| table().collect()).get(s).copied().unwrap_or(s)
}

#[cfg(test)]
mod test {
    /// Every text the interface asks for by name has its Vietnamese.
    #[test]
    fn all_there() {
        let have: std::collections::HashSet<_> = super::table().map(|t| t.0).collect();
        let mut missing = vec![];
        let mut dirs = vec![std::path::PathBuf::from("src")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() { dirs.push(p); continue; }
                if p.extension().is_none_or(|e| e != "rs") || p.ends_with("i18n.rs") { continue; }
                let s = std::fs::read_to_string(&p).unwrap();
                for part in s.split("tr(\"").skip(1) { let t = part.split('"').next().unwrap(); if !have.contains(t) { missing.push(t.to_string()); } }
            }
        }
        assert!(missing.iter().all(|m| m == "</w>"), "no Vietnamese for {missing:?}");
    }
}
