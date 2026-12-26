use tally::ledger::Ledger;

trait Make {
    fn make(ledger: &Ledger);
}

impl Make for Ledger {
    fn make(_: &Ledger) {
        Self::new();
    }
}
