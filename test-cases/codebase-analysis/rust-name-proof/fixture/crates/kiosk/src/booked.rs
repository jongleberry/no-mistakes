// `Book` is `tally`'s `Ledger`, renamed by `shim.rs`.
use crate::config::Config;
use crate::shim::Book;

pub fn booked(_config: Config) -> u32 {
    Book::blank()
}
