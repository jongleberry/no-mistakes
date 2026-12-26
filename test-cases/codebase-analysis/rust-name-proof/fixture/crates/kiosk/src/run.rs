use crate::config::Config;
use tally::ledger::Ledger;

pub fn run(_config: Config, ledger: Ledger) -> u32 {
    ledger.limit()
}
