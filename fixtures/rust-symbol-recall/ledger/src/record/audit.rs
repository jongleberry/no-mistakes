use super::{Record, Validate};

pub fn check(row: &Record) -> bool {
    row.valid() && row.inspect().is_ascii()
}
