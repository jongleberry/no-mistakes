use std::collections::{BTreeMap, BTreeSet};

/// For each lock or lock helper call of one reading of a query, in SQL order:
/// its place, from 1, among those that share its key, when the key is to be
/// numbered, and else 0. The flag beside each key says so: it is
/// [`Positions::numbers_places`](super::Positions::numbers_places).
///
/// The key is what would make two findings read alike, with the byte offset of
/// the text the lock is in. An inventory helper call written in this file has
/// its SQL column instead.
/// Lines of inserted text share a source line and that offset, so only their
/// order tells such locks apart. A lock in other text, as in an optional part,
/// has another offset and so does not renumber them.
pub fn places<K: Ord>(locks: &[(K, bool)]) -> Vec<usize> {
    let numbered: BTreeSet<&K> = locks
        .iter()
        .filter(|(_, numbered)| *numbered)
        .map(|(key, _)| key)
        .collect();
    let mut seen = BTreeMap::new();
    locks
        .iter()
        .map(|(key, _)| {
            if !numbered.contains(key) {
                return 0;
            }
            let place = seen.entry(key).or_insert(0);
            *place += 1;
            *place
        })
        .collect()
}
