use tally::ledger::Ledger;

trait Make {
    fn make(ledger: &Ledger);
}

impl Make for Vec<u8> {
    fn make(_: &Ledger) {
        Self::new();
    }
}
