use tally::ledger::Ledger;

type Mine = Ledger;

pub fn open() {
    Mine::new();
}
