// The same shape as `relayed.rs`, for a `cap` that `held.rs` declares itself.
use crate::config::Config;
use crate::held::cap;

pub fn holding(_config: Config) -> u32 {
    cap()
}
