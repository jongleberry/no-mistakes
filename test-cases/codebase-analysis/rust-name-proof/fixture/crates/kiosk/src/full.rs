use crate::config::Config;

pub fn full(_config: Config) -> u32 {
    facade::cap()
}
