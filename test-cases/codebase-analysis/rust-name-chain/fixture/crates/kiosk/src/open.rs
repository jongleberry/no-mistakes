use crate::config::Config;

pub fn open(_config: Config) -> u32 {
    tally::ledger::make().limit()
}
