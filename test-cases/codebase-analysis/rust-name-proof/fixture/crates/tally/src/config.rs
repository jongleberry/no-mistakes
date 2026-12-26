use crate::ledger::Ledger;

impl Ledger {
    pub fn limit(&self) -> u32 {
        7
    }

    pub fn total<T: From<u8>>(&self) -> T {
        T::from(7)
    }

    pub fn blank() -> u32 {
        0
    }

    pub(crate) fn drain(&self) {}

    // `Vec::new()` beside a `&Ledger` is not a call of this.
    pub fn new() -> Self {
        Ledger
    }
}

// `ledger.rs` has a `make` too, and `tally::ledger::make()` leads there.
pub fn make() -> u32 {
    0
}

pub fn cap() -> u32 {
    9
}

pub fn sum() -> u32 {
    1
}

pub(crate) fn collect() {}

// Reached only through `facade`, which is not listed.
pub struct Rate;
