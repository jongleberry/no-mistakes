// `cap` comes through `relay.rs`, a module of this crate.
use crate::config::Config;
use crate::relay::cap;

pub fn relayed(_config: Config) -> u32 {
    cap()
}
