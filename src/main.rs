#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use tearsheet::{board, brand, host, shelf, shell, studio::Settings};
fn main() {
    let a: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let first = a.first().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    // Chrome gives the extension's address as the first word.
    if first.starts_with("chrome-extension://") { if first.contains(host::EXTENSION.trim()) { host::run(); } return; }
    let r = match first.as_str() {
        "--version" => { println!("{} {}", brand::NAME, brand::VERSION); Ok(()) }
        "--work" => shelf::work(&a.get(1).map(Into::into).unwrap_or_else(|| Settings::load().root()), &shelf::model(), &|_, _| {}),
        // Tells the browsers here where this program is, and puts the extension's folder in its place.
        "--join" => tearsheet::app::put_extension().and_then(|d| host::join().map(|t| { println!("{}\n{}", d.display(), t.join(", ")); })),
        "--leave" => { host::leave(); Ok(()) }
        "--boards" => { for b in board::all(&Settings::load().root()) { println!("{}", b.path.display()); } Ok(()) }
        _ => shell::run(a.into_iter().map(Into::into).collect()),
    };
    if let Err(e) = r { eprintln!("{}: {e}", brand::NAME); std::process::exit(1); }
}
