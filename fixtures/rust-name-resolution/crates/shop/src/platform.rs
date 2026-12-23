// Each target compiles one of the two files.
#[cfg(unix)]
#[path = "platform_unix.rs"]
mod imp;
#[cfg(not(unix))]
#[path = "platform_other.rs"]
mod imp;

pub use imp::open_drawer;
