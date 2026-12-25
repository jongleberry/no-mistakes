use crate::ledger::Ledger;

impl Ledger {
    pub fn limit(&self) -> u32 {
        7
    }

    pub fn blank() -> u32 {
        0
    }

    pub(crate) fn drain(&self) {}
}

pub fn cap() -> u32 {
    9
}

pub fn sum() -> u32 {
    1
}

pub(crate) fn collect() {}
