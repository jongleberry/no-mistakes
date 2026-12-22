use crate::fx::{fx_map, FxHashMap};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeLocalKind {
    Value { type_name: Option<String> },
    LocalFn { canonical_scope: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeLocalBinding {
    pub block_id: usize,
    pub name: String,
    pub kind: NativeLocalKind,
    pub declared_at: usize,
    pub is_member: bool,
}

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

    pub(crate) fn count_in_block(
        &self,
        block_id: usize,
        name: &str,
        predicate: impl Fn(&T) -> bool,
    ) -> usize {
        self.by_block_name
            .get(&(block_id, name))
            .map_or(0, |b| b.iter().filter(|item| predicate(item)).count())
    }
}
