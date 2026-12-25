// The included file holds the imports that share a name with a module.
pub mod clock_posix;
pub mod files_posix;
pub mod paths_posix;
#[cfg(not(windows))]
mod posix;
include!("included.rs");

// The included import comes out through a glob, in a file without `include!`.
pub mod hub;
pub mod sensors;

// The included import is used by its bare name.
pub mod storage;

#[cfg(windows)]
#[path = "files_windows.rs"]
pub mod files;
#[cfg(windows)]
#[path = "timers_windows.rs"]
pub mod timers;
