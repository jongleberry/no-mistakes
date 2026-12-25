// The included file holds the imports that share a name with a module.
pub mod clock_posix;
pub mod files_posix;
pub mod paths_posix;
#[cfg(not(windows))]
mod posix;
include!("included.rs");

#[cfg(windows)]
#[path = "files_windows.rs"]
pub mod files;
#[cfg(windows)]
#[path = "timers_windows.rs"]
pub mod timers;
