#[cfg(not(windows))]
pub use self::paths_posix as paths;
#[cfg(windows)]
#[path = "paths_windows.rs"]
pub mod paths;

#[cfg(not(windows))]
pub use self::clock_posix as clock;
#[cfg(windows)]
pub mod clock {
    pub fn now() -> u32 {
        2
    }
}

#[cfg(not(windows))]
pub use self::files_posix as files;
#[cfg(not(windows))]
pub use self::posix::*;
