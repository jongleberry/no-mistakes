use super::{EmbeddedSqlOptions, ProfileMap};
use std::path::Path;

impl<T> ProfileMap<T> {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[test]
fn batches_merge_by_profile_and_keep_every_file() {
    let profile = |name| EmbeddedSqlOptions::configured(name, &[]);
    let (a, b) = (profile("@db/a"), profile("@db/b"));
    let (first, second) = (Path::new("first.ts"), Path::new("second.ts"));
    let mut merged = ProfileMap::default();
    merged.insert(first, &a, 1);
    let mut batch = ProfileMap::default();
    batch.insert(second, &a, 2);
    batch.insert(first, &b, 3);
    merged.extend(batch);
    assert_eq!(merged.0.len(), 2);
    assert_eq!(merged.get(first, &a), Some(&1));
    assert_eq!(merged.get(second, &a), Some(&2));
    assert_eq!(merged.get(first, &b), Some(&3));
    assert_eq!(merged.get(second, &b), None);
}
