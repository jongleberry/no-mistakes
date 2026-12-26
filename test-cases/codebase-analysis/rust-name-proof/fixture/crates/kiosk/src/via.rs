use crate::config::Config;
use facade::Ledger;

pub fn via(_config: Config, ledger: Ledger) -> u32 {
    ledger.limit()
}
