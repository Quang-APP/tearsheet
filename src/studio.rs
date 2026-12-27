use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings { pub dark: bool, pub calm: bool, pub large: bool, pub lang: crate::i18n::Lang, pub window: Option<[u32; 2]>, pub tall: f32, pub library: Option<PathBuf>, pub pace: Pace }
/// Timed practice: seconds for each picture, how many (0: all), without colour, some of them flipped.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Pace { pub secs: u32, pub count: u32, pub grey: bool, pub turn: bool }
impl Default for Pace { fn default() -> Self { Self { secs: 60, count: 10, grey: false, turn: false } } }
impl Default for Settings { fn default() -> Self { Self { dark: true, calm: false, large: false, lang: Default::default(), window: None, tall: 210.0, library: None, pace: Pace::default() } } }
impl Settings {
    fn file() -> PathBuf { crate::desk::config().join("settings.json") }
    pub fn load() -> Self { std::fs::read(Self::file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default() }
    pub fn save(&self) { let f = Self::file(); let _ = std::fs::create_dir_all(f.parent().unwrap()); let p = f.with_extension("part"); let _ = std::fs::write(&p, serde_json::to_vec_pretty(self).unwrap()).and_then(|_| std::fs::rename(&p, &f)); }
    /// The library's folder.
    pub fn root(&self) -> PathBuf { self.library.clone().unwrap_or_else(|| crate::desk::pictures().join(crate::brand::NAME)) }
}
/// Wakes the window from another thread.
pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;
