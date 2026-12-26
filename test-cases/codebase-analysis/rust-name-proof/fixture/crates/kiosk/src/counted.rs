// A turbofish call inside a macro, on a value whose type is not written.
use crate::config::Config;

pub fn counted(_config: Config) {
    assert_eq!(tally::ledger::make().total::<u32>(), 7);
}
