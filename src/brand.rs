//! The app's name, in one place. "Tearsheet" is a working name: to change it, change NAME and ID here,
//! `name` in Cargo.toml, chrome/ and the files in packaging/.
pub const NAME: &str = "Tearsheet";
pub const ID: &str = "tearsheet";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What Chrome calls the program that takes in saved pictures. Letters, digits, dots and underscores only.
pub const HOST: &str = "app.tearsheet.host";
