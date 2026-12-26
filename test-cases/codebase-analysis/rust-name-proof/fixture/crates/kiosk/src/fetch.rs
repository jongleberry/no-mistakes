use crate::config::Config;
use facade::cap;

pub fn fetch(_config: Config) -> u32 {
    cap()
}
