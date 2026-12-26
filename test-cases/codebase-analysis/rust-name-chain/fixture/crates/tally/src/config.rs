use crate::ledger::Ledger;

impl Ledger {
    pub fn limit(&self) -> u32 {
        vault::open::make().seal()
    }
}
