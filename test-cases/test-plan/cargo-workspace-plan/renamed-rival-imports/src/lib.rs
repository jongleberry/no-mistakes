// Each rival imports a different item of the crate under the crate's name.
#[cfg(target_os = "linux")]
use log::Level as log;
#[cfg(target_os = "macos")]
use log::LevelFilter as log;
#[cfg(target_os = "windows")]
use log::STATIC_MAX_LEVEL as log;

pub fn level() -> log::Level {
    log::Level::Info
}
