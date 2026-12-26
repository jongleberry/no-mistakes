// The same shape as `relayed_type.rs`, for a `Ledger` that `held.rs` declares itself.
use crate::config::Config;
use crate::held::Ledger;

pub fn holding_type(_config: Config) -> u32 {
    Ledger::blank()
}
