#[cfg(windows)]
pub mod files;
#[cfg(not(windows))]
pub mod files {
    pub fn limit() -> u32 {
        1024
    }
}

pub fn version() -> u32 {
    1
}
