#[cfg(windows)]
pub mod files {
    pub mod names {
        pub fn longest() -> u32 {
            260
        }
    }
}

include!("windows_paths.rs");
