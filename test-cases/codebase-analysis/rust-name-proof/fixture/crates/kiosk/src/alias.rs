use tally::ledger::Ledger as Till;

pub fn alias() -> u32 {
    let _ = Till::new;
    Till::blank()
}
