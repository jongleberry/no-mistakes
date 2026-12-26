use crate::config::Config;
use tally::Book;

pub fn shelf(_config: Config) -> u32 {
    Book::blank()
}
