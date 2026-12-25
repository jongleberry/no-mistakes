// The import and the module reach `Limit` through the same file.
pub mod common;
pub mod limits_posix;
#[cfg(not(windows))]
pub use self::limits_posix as limits;
#[cfg(windows)]
#[path = "limits_windows.rs"]
pub mod limits;

// So do the two files of one module.
#[cfg(not(windows))]
#[path = "sizes_posix.rs"]
pub mod sizes;
#[cfg(windows)]
#[path = "sizes_windows.rs"]
pub mod sizes;

// Each import goes through the module of its own name.
pub mod clock;
#[cfg(target_os = "linux")]
pub use self::clock::linux::clock;
#[cfg(windows)]
pub use self::clock::windows::clock;
#[cfg(not(any(target_os = "linux", windows)))]
pub use self::clock::other::clock;

// The same with two imports.
pub mod sleep;
#[cfg(unix)]
pub use self::sleep::unix::sleep;
#[cfg(windows)]
pub use self::sleep::windows::sleep;

// Not followed yet: a glob import brings in the module of another build.
#[cfg(not(windows))]
mod unix;
#[cfg(not(windows))]
pub use self::unix::*;
#[cfg(windows)]
#[path = "paths_windows.rs"]
pub mod paths;

// The import is a function, so a path through the module does not use `api.rs`.
mod api;
pub mod timer;
pub use self::api::timer;
