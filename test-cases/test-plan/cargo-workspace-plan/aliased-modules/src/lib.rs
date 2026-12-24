pub mod unix;
pub mod windows;

#[cfg(unix)]
pub use unix as sys;
#[cfg(windows)]
pub use windows as sys;
