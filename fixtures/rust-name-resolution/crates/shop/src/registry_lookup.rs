fn lookup(entries: &[Entry]) -> Option<&Item> {
    entries.first().map(|entry| &entry.item)
}
