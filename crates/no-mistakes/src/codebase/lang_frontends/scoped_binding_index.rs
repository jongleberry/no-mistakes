use crate::fx::{fx_map, FxHashMap};

/// Per-file `(block_id, name)` index over lexically scoped bindings so lookups
/// walk only the enclosing block chain in O(depth) instead of scanning every
/// binding in the file on every call.
pub(crate) struct ScopedBindingIndex<'a, T> {
    by_block_name: FxHashMap<(usize, &'a str), Vec<&'a T>>,
}

impl<'a, T> ScopedBindingIndex<'a, T> {
    pub(crate) fn build(items: &'a [T], key: impl Fn(&'a T) -> Option<(usize, &'a str)>) -> Self {
        let mut by_block_name: FxHashMap<(usize, &'a str), Vec<&'a T>> = fx_map();
        for item in items {
            if let Some(k) = key(item) {
                by_block_name.entry(k).or_default().push(item);
            }
        }
        Self { by_block_name }
    }

    pub(crate) fn lookup(
        &self,
        block_parents: &[Option<usize>],
        start_block: usize,
        name: &str,
        predicate: impl Fn(&T) -> bool,
    ) -> Option<&'a T> {
        let mut block = Some(start_block);
        while let Some(id) = block {
            if let Some(bucket) = self.by_block_name.get(&(id, name)) {
                if let Some(found) = bucket.iter().rev().copied().find(|b| predicate(b)) {
                    return Some(found);
                }
            }
            block = block_parents.get(id).copied().flatten();
        }
        None
    }
}
