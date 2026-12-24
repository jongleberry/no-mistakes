// A default file, and another one on Windows.
#[cfg_attr(windows, path = "clock_windows.rs")]
pub mod clock;

// One declaration for each platform.
#[cfg(not(windows))]
pub mod files;
#[cfg(windows)]
#[path = "files_windows.rs"]
pub mod files;

// Only this package's own tests take the second file.
#[cfg_attr(test, path = "random_fixed.rs")]
pub mod random;

// Other packages see only what the glob brings out.
#[cfg_attr(windows, path = "width_windows.rs")]
mod width;
pub use width::*;
