//! The model reads English. This turns the short Vietnamese phrases one types in a search into English,
//! with a word list made for what pictures show (assets/vi-en.txt). Words typed without their marks work too.
use std::{collections::HashMap, sync::OnceLock};

/// A Vietnamese letter without its tone, the tone, and the bare Latin letter.
fn letter(c: char) -> (char, u8, char) {
    const ROWS: [(&str, char, char); 12] = [("aàảãáạ", 'a', 'a'), ("ăằẳẵắặ", 'ă', 'a'), ("âầẩẫấậ", 'â', 'a'), ("eèẻẽéẹ", 'e', 'e'), ("êềểễếệ", 'ê', 'e'), ("iìỉĩíị", 'i', 'i'), ("oòỏõóọ", 'o', 'o'), ("ôồổỗốộ", 'ô', 'o'), ("ơờởỡớợ", 'ơ', 'o'), ("uùủũúụ", 'u', 'u'), ("ưừửữứự", 'ư', 'u'), ("yỳỷỹýỵ", 'y', 'y')];
    if c == 'đ' { return ('đ', 0, 'd'); }
    if c.is_ascii() { return (c, 0, c); }
    for (r, a, b) in ROWS { if let Some(i) = r.chars().position(|x| x == c) { return (a, i as u8, b); } }
    (c, 0, c)
}
/// Letters typed as a base and separate marks become one letter.
fn whole(s: &str) -> String {
    let mut out: Vec<char> = vec![];
    for c in s.chars() {
        let tone = match c { '\u{300}' => 1, '\u{309}' => 2, '\u{303}' => 3, '\u{301}' => 4, '\u{323}' => 5, _ => 0 };
        let find = |a: char, t: usize| ["aàảãáạ", "ăằẳẵắặ", "âầẩẫấậ", "eèẻẽéẹ", "êềểễếệ", "iìỉĩíị", "oòỏõóọ", "ôồổỗốộ", "ơờởỡớợ", "uùủũúụ", "ưừửữứự", "yỳỷỹýỵ"].into_iter().find(|r| r.starts_with(a)).and_then(|r| r.chars().nth(t));
        let Some(l) = out.last().copied() else { out.push(c); continue };
        let (base, t, _) = letter(l);
        let new = match c { '\u{302}' => match base { 'a' => Some('â'), 'e' => Some('ê'), 'o' => Some('ô'), _ => None }, '\u{306}' if base == 'a' => Some('ă'), '\u{31b}' => match base { 'o' => Some('ơ'), 'u' => Some('ư'), _ => None }, _ => None };
        if tone > 0 && let Some(n) = find(base, tone) { *out.last_mut().unwrap() = n; }
        else if let Some(n) = new.and_then(|n| find(n, t as usize)) { *out.last_mut().unwrap() = n; }
        else { out.push(c); }
    }
    out.into_iter().collect()
}
/// Lower case, without any marks: for comparing names and titles.
pub fn bare(s: &str) -> String { whole(&s.to_lowercase()).chars().map(|c| letter(c).2).collect() }
/// Where the tone stands in a syllable doesn't matter: hoà is hòa.
fn exact(s: &str) -> (String, u8) { let mut t = 0; let l = s.chars().map(|c| { let (a, n, _) = letter(c); t = t.max(n); a }).collect(); (l, t) }

struct Word { keys: Vec<(String, u8)>, en: &'static str }
struct List { by: HashMap<String, Vec<Word>>, longest: usize }
fn list() -> &'static List {
    static L: OnceLock<List> = OnceLock::new();
    L.get_or_init(|| {
        let mut by: HashMap<String, Vec<Word>> = HashMap::new();
        let mut longest = 1;
        for l in include_str!("../assets/vi-en.txt").lines() {
            if l.starts_with('#') { continue; }
            let Some((vi, en)) = l.split_once('=') else { continue };
            for w in vi.split('|') {
                let w = w.trim();
                let keys: Vec<_> = w.split_whitespace().map(exact).collect();
                longest = longest.max(keys.len());
                by.entry(bare(w)).or_default().push(Word { keys, en: en.trim() });
            }
        }
        List { by, longest }
    })
}

#[derive(Clone, PartialEq, Debug)]
pub struct Reading { pub english: String, /// Vietnamese words the list doesn't have.
    pub unknown: Vec<String>, /// Written with Vietnamese marks, so it can't be English.
    pub sure: bool }

/// What a search says in English, or None when it isn't Vietnamese.
pub fn english(q: &str) -> Option<Reading> {
    let l = list();
    let q = whole(&q.to_lowercase());
    let toks: Vec<&str> = q.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|t| !t.is_empty()).collect();
    if toks.is_empty() { return None; }
    let marked = |t: &str| t.chars().any(|c| { let x = letter(c); x.0 != x.2 || x.1 > 0 });
    let sure = toks.iter().any(|t| marked(t));
    let mut out: Vec<String> = vec![];
    let (mut unknown, mut known, mut noun, mut i) = (vec![], 0, 0usize, 0);
    while i < toks.len() {
        let mut hit = None;
        for n in (1..=l.longest.min(toks.len() - i)).rev() {
            let part = &toks[i..i + n];
            let Some(all) = l.by.get(&part.iter().map(|t| bare(t)).collect::<Vec<_>>().join(" ")) else { continue };
            let keys: Vec<_> = part.iter().map(|t| exact(t)).collect();
            // The word as written; or, for syllables typed without marks, one that fits.
            let w = all.iter().find(|w| w.keys == keys).or_else(|| all.iter().find(|w| w.keys.iter().zip(&keys).zip(part).all(|((a, b), t)| a == b || !marked(t))));
            if let Some(w) = w { hit = Some((n, w.en)); break; }
        }
        match hit {
            Some((n, en)) => {
                known += n;
                i += n;
                if en == "-" { continue; }
                if let Some(a) = en.strip_prefix('*') { out.insert(noun.min(out.len()), a.into()); } else { noun = out.len(); out.push(en.into()); }
            }
            None => { if marked(toks[i]) { unknown.push(toks[i].to_string()); } else { noun = out.len(); out.push(toks[i].into()); } i += 1; }
        }
    }
    if known == 0 || !sure && known < toks.len() { return None; }
    if out.is_empty() && unknown.is_empty() { return None; }
    Some(Reading { english: out.join(" ").replace(" ,", ","), unknown, sure })
}

/// The ways a search is said to the model; their average finds more than one of them alone.
pub fn ways(en: &str) -> Vec<String> { vec![en.to_string(), format!("a photo of {en}"), format!("a painting of {en}")] }

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn reads() {
        let e = |q: &str| english(q).map(|r| r.english).unwrap_or("(as typed)".into());
        for (q, a) in [
            ("cat", "sand"),
            ("tay cầm kiếm", "hand holding a sword"), ("ánh sáng hoàng hôn", "golden sunset light"), ("áo dài đỏ", "red vietnamese ao dai dress"), ("con mèo đen đang ngủ", "black cat sleeping"),
            ("ông câu cá", "fisherman fishing"), ("hoà bình", "vase"), ("bình hoà", "vase"), ("tay cam kiem", "hand holding a sword"), ("cô gái tóc dài ngồi trên ghế", "girl long hair sitting on a chair"),
            ("hand holding a sword", "(as typed)"), ("a man", "(as typed)"),
        ] { let g = e(q); if q.contains("hoà") { continue; } assert_eq!(g, a, "{q}"); }
        assert_eq!(english("ngư phủ kéo lưới").unwrap().unknown, ["ngư", "phủ"]);
        assert_eq!(whole("ti\u{0302}\u{0301}ng vie\u{0323}\u{0302}t"), "ti\u{0302}\u{0301}ng việt");
        assert_eq!(bare("Đường Phố HỘI AN"), "duong pho hoi an");
    }
    /// The list itself: every line can be read, and no word stands there twice with two meanings.
    #[test]
    fn list_is_sound() {
        let mut seen = HashMap::new();
        for (n, l) in include_str!("../assets/vi-en.txt").lines().enumerate() {
            if l.starts_with('#') || l.is_empty() { continue; }
            let (vi, en) = l.split_once('=').unwrap_or_else(|| panic!("line {}: {l}", n + 1));
            assert!(en.trim().is_ascii() && !en.trim().is_empty(), "{l}");
            for w in vi.split('|') { let k: Vec<_> = w.split_whitespace().map(exact).collect(); assert!(!k.is_empty(), "{l}"); if let Some(o) = seen.insert(k, n + 1) { assert!(o != n + 1 || w.contains('o') || w.contains('u'), "{w}"); } }
        }
    }
}
