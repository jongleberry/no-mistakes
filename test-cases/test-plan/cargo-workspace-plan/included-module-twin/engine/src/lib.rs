// `windows.rs` declares each module again for Windows.
#[cfg(not(windows))]
pub mod clock;
#[cfg(not(windows))]
pub mod files;
#[cfg(not(windows))]
pub mod width;

pub mod posix;
#[cfg(not(windows))]
pub use self::posix as paths;

include!("windows.rs");
