#[cfg(target_os = "linux")]
use log::log;
#[cfg(target_os = "macos")]
use log::log;
#[cfg(target_os = "windows")]
use log::log;

pub fn report() {
    log!(log::Level::Info, "report");
}

pub fn level() -> log::Level {
    log::Level::Info
}
