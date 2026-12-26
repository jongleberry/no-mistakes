use crate::config::Config;

pub fn quiet(_config: Config) {
    tally::ledger::make();
}
