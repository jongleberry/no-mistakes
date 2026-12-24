use std::collections::{BTreeMap, BTreeSet};

/// For each lock of one reading of a query, in SQL order: its place, from 1,
/// among the locks that share its key, when one of those is in inserted text,
/// and else 0.
///
/// The key is what would make two findings read alike. Lines of inserted text
/// share a source line and can share a byte offset, so only this order tells
/// such locks apart. Unlike a line counted from the start of the inserted
/// text, it does not move when an optional part elsewhere changes.
pub fn places<K: Ord>(locks: &[(K, bool)]) -> Vec<usize> {
    let inserted: BTreeSet<&K> = locks
        .iter()
        .filter(|(_, inserted)| *inserted)
        .map(|(key, _)| key)
        .collect();
    let mut seen = BTreeMap::new();
    locks
        .iter()
        .map(|(key, _)| {
            if !inserted.contains(key) {
                return 0;
            }
            let place = seen.entry(key).or_insert(0);
            *place += 1;
            *place
        })
        .collect()
}
