use crate::config::Config;

pub fn factory(_config: Config) -> u32 {
    tally::ledger::make().limit()
}
