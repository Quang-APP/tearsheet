//! What the app asks of the desktop: folders, file windows, opening a folder.
#[cfg(target_os = "linux")]
pub mod dbus;
use std::path::PathBuf;

fn env(k: &str) -> Option<PathBuf> { std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute()) }
fn home() -> PathBuf { env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_else(std::env::temp_dir) }
/// Settings.
pub fn config() -> PathBuf { if cfg!(windows) { env("APPDATA").unwrap_or_else(home) } else { env("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")) }.join(crate::brand::ID) }
/// Stickers and patterns of one's own, and what is needed after a crash.
pub fn data() -> PathBuf { if cfg!(windows) { env("LOCALAPPDATA").unwrap_or_else(home) } else { env("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")) }.join(crate::brand::ID) }

#[derive(Clone, Debug)]
pub struct Ask { pub title: String, pub save: bool, /// What to call them, and the endings.
    pub kinds: Vec<(String, Vec<&'static str>)>, pub name: String, pub dir: Option<PathBuf> }

/// Shows the desktop's own window for choosing a file, and waits for it. Call it on a thread of its own.
pub fn choose(a: &Ask) -> Option<PathBuf> {
    // For tests: the answer is given beforehand.
    if let Some(p) = std::env::var_os("TEARSHEET_CHOOSE") { return Some(PathBuf::from(p)); }
    let p = ask(a)?;
    if a.save && p.extension().is_none() { return Some(p.with_extension(a.kinds.first()?.1.first()?)); }
    Some(p)
}

#[cfg(target_os = "linux")]
fn ask(a: &Ask) -> Option<PathBuf> { portal(a).unwrap_or_else(|_| zenity(a)) }

#[cfg(target_os = "linux")]
fn portal(a: &Ask) -> std::io::Result<Option<PathBuf>> {
    use dbus::{Bus, Value as V};
    use std::{io::Error, os::unix::ffi::{OsStrExt, OsStringExt}, time::Duration};
    let mut bus = Bus::session()?;
    let token = format!("{}{}", crate::brand::ID, std::process::id());
    bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", &[V::text("type='signal',interface='org.freedesktop.portal.Request',member='Response'")])?;
    let bytes = |p: &std::path::Path| { let mut b: Vec<V> = p.as_os_str().as_bytes().iter().map(|b| V::Byte(*b)).collect(); b.push(V::Byte(0)); V::Array("y".into(), b) };
    let filters = V::Array("(sa(us))".into(), a.kinds.iter().map(|(n, e)| V::Struct(vec![V::text(n.clone()), V::Array("(us)".into(), e.iter().flat_map(|e| [e.to_lowercase(), e.to_uppercase()]).map(|e| V::Struct(vec![V::U32(0), V::text(format!("*.{e}"))])).collect())])).collect());
    let mut o = vec![("handle_token", V::text(token)), ("modal", V::Bool(true)), ("filters", filters)];
    if a.save { o.push(("current_name", V::text(a.name.clone()))); }
    if let Some(d) = &a.dir { o.push(("current_folder", bytes(d))); }
    let r = bus.call("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser", if a.save { "SaveFile" } else { "OpenFile" }, &[V::text(""), V::text(a.title.clone()), V::table(o)])?;
    let handle = match r.first() { Some(V::Path(p)) => p.clone(), _ => return Err(Error::other("no answer")) };
    loop {
        let Some(m) = bus.next(Duration::from_secs(3600))? else { return Ok(None) };
        if m.member != "Response" || m.path != handle { continue; }
        if !matches!(m.body.first(), Some(V::U32(0))) { return Ok(None); }
        let uri = m.body.get(1).and_then(|r| r.get("uris")).and_then(|u| u.inner().items().first()).and_then(|u| u.as_str()).map(str::to_string);
        return Ok(uri.and_then(|u| file_of(&u)).map(|b| PathBuf::from(std::ffi::OsString::from_vec(b))));
    }
}
#[cfg(target_os = "linux")]
fn zenity(a: &Ask) -> Option<PathBuf> {
    let mut c = std::process::Command::new("zenity");
    c.arg("--file-selection").arg(format!("--title={}", a.title));
    if a.save { c.arg("--save"); }
    let dir = a.dir.clone().unwrap_or_else(home);
    c.arg(format!("--filename={}/{}", dir.display(), if a.save { &a.name } else { "" }));
    for (n, e) in &a.kinds { c.arg(format!("--file-filter={n} | {}", e.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(" "))); }
    let o = c.output().ok()?;
    let s = String::from_utf8(o.stdout).ok()?;
    let s = s.trim_end_matches('\n');
    (!s.is_empty()).then(|| PathBuf::from(s))
}

#[cfg(windows)]
fn ask(a: &Ask) -> Option<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let wide = |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain([0]).collect() };
    let mut filter: Vec<u16> = vec![];
    for (n, e) in &a.kinds { filter.extend(n.encode_utf16()); filter.push(0); filter.extend(e.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";").encode_utf16()); filter.push(0); }
    filter.push(0);
    let mut buf = vec![0u16; 4096];
    for (b, c) in buf.iter_mut().zip(a.name.encode_utf16()) { *b = c; }
    let title = wide(a.title.as_ref());
    let dir = a.dir.as_ref().map(|d| wide(d.as_os_str()));
    let ext: Vec<u16> = a.kinds.first().and_then(|k| k.1.first()).unwrap_or(&"").encode_utf16().chain([0]).collect();
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    // The window in front owns the dialog, so that it can't get lost behind it.
    o.hwndOwner = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    o.lpstrFilter = filter.as_ptr();
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.lpstrTitle = title.as_ptr();
    o.lpstrInitialDir = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
    o.lpstrDefExt = ext.as_ptr();
    o.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_PATHMUSTEXIST | if a.save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    let ok = unsafe { if a.save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } };
    if ok == 0 { return None; }
    let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])))
}

/// The bytes of the path behind a file: address.
pub fn file_of(uri: &str) -> Option<Vec<u8>> {
    let s = uri.trim().strip_prefix("file://")?;
    let s = &s[s.find('/')?..];
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(v); i += 3; } else { out.push(b[i]); i += 1; }
    }
    if cfg!(windows) { out.remove(0); }
    Some(out)
}
pub fn path_of(uri: &str) -> Option<PathBuf> { file_of(uri).and_then(|b| String::from_utf8(b).ok()).map(PathBuf::from) }

/// Shows a file in the desktop's own file window.
pub fn reveal(p: &std::path::Path) {
    let dir = if p.is_dir() { p } else { p.parent().unwrap_or(p) };
    let mut c = if cfg!(windows) { std::process::Command::new("explorer") } else { std::process::Command::new("xdg-open") };
    let _ = c.arg(dir).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}
/// The person's own folder for pictures.
pub fn pictures() -> PathBuf {
    if !cfg!(windows) && let Ok(t) = std::fs::read_to_string(env("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join("user-dirs.dirs")) && let Some(v) = t.lines().find_map(|l| l.trim().strip_prefix("XDG_PICTURES_DIR=")) {
        let p = PathBuf::from(v.trim_matches('"').replace("$HOME", &home().to_string_lossy()));
        if p.is_absolute() && p != home() { return p; }
    }
    home().join("Pictures")
}
fn quiet(c: &mut std::process::Command) { if let Ok(mut c) = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() { std::thread::spawn(move || { let _ = c.wait(); }); } }
/// Opens a web page in the person's browser.
pub fn browse(url: &str) { if !(url.starts_with("https://") || url.starts_with("http://")) { return; } if cfg!(windows) { quiet(std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url])); } else { quiet(std::process::Command::new("xdg-open").arg(url)); } }
/// Lets the person mark a part of the screen, with the desktop's own tool. None when they changed their mind.
#[cfg(target_os = "linux")]
pub fn capture() -> Result<Option<PathBuf>, String> {
    use dbus::{Bus, Value as V};
    let e = |e: std::io::Error| e.to_string();
    let mut bus = Bus::session().map_err(e)?;
    bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", &[V::text("type='signal',interface='org.freedesktop.portal.Request',member='Response'")]).map_err(e)?;
    let o = V::table(vec![("handle_token", V::text(format!("{}c{}", crate::brand::ID, std::process::id()))), ("interactive", V::Bool(true))]);
    let r = bus.call("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Screenshot", "Screenshot", &[V::text(""), o]).map_err(e)?;
    let Some(V::Path(handle)) = r.first().cloned() else { return Err("no answer".into()) };
    loop {
        let Some(m) = bus.next(std::time::Duration::from_secs(600)).map_err(e)? else { return Ok(None) };
        if m.member != "Response" || m.path != handle { continue; }
        if !matches!(m.body.first(), Some(V::U32(0))) { return Ok(None); }
        return Ok(m.body.get(1).and_then(|r| r.get("uri")).and_then(|u| u.as_str()).and_then(path_of));
    }
}
#[cfg(not(target_os = "linux"))]
pub fn capture() -> Result<Option<PathBuf>, String> { let _ = std::process::Command::new("explorer").arg("ms-screenclip:").spawn(); Ok(None) }
