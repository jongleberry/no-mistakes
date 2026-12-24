#[cfg(windows)]
#[path = "clock_windows.rs"]
pub mod clock;

#[cfg(windows)]
pub mod files {
    pub fn limit() -> u32 {
        512
    }
}

#[cfg(windows)]
pub mod paths {
    pub fn separator() -> char {
        '\\'
    }
}

include!("windows_width.rs");
