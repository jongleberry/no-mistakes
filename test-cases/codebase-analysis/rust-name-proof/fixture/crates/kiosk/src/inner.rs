// The rename is inside the function that uses it.
pub fn inner() -> u32 {
    use tally::ledger::Ledger as Till;
    Till::blank()
}
