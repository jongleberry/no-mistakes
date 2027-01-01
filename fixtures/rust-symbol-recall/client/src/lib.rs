pub fn size(row: &ledger::record::Record) -> usize {
    row.len()
}

pub fn ready() -> bool {
    ledger::record::pending().is_some_and(|entry| entry.approved())
}
