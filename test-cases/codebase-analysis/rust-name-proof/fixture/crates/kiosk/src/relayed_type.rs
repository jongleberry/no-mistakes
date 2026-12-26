// `Ledger` comes through `relay.rs`, a module of this crate.
use crate::config::Config;
use crate::relay::Ledger;

pub fn relayed_type(_config: Config) -> u32 {
    Ledger::blank()
}
