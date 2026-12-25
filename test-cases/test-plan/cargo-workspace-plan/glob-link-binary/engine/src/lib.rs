// Only the glob leads from `engine::paths` to `unix/paths.rs`.
#[cfg(not(windows))]
mod unix;
#[cfg(not(windows))]
pub use self::unix::*;
#[cfg(windows)]
#[path = "paths_windows.rs"]
pub mod paths;

// No module stands beside this glob.
mod palette;
pub use self::palette::*;

#[cfg(not(windows))]
pub fn run() -> i32 {
    unix::paths::separator() + palette::colors::red()
}

#[cfg(windows)]
pub fn run() -> i32 {
    paths::separator() + palette::colors::red()
}
