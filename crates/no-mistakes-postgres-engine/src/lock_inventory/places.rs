use std::collections::{BTreeMap, BTreeSet};

/// For each lock of one reading of a query, in SQL order: its place, from 1,
/// among the locks that share its key, when one of those is in inserted text,
/// and else 0.
///
/// The key is what would make two findings read alike, with the byte offset of
/// the text the lock is in. Lines of inserted text share a source line and that
/// offset, so only their order tells such locks apart. A lock in other text, as
/// in an optional part, has another offset and so does not renumber them.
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
