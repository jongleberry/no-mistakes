// An import and a module share each name. `paths` and `files` pick one of them
// for each platform.
pub mod posix;
#[cfg(not(windows))]
pub use self::posix as paths;
#[cfg(windows)]
#[path = "paths_windows.rs"]
pub mod paths;

pub mod posix_files;
#[cfg(not(windows))]
pub use self::posix_files as files;
include!("windows.rs");

// The import is a function, so it adds nothing to a path through the module.
pub mod clock;
pub use self::clock::clock;
