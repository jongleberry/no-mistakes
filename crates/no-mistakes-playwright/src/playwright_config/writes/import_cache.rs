use super::imported::ImportedSummary;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

/// (importing file, specifier, export, argument check, name-only, depth)
pub(super) type CacheKey = (PathBuf, String, String, Option<(usize, bool)>, bool, usize);

/// Request-scoped: one table per `filter_bindings` call, shared with every
/// nested helper analysis, so a helper called repeatedly is parsed once.
#[derive(Clone, Default)]
pub(super) struct ImportCache(Rc<RefCell<BTreeMap<CacheKey, Option<ImportedSummary>>>>);

impl ImportCache {
    pub(super) fn get(&self, key: &CacheKey) -> Option<Option<ImportedSummary>> {
        self.0.borrow().get(key).cloned()
    }

    pub(super) fn insert(&self, key: CacheKey, summary: Option<ImportedSummary>) {
        self.0.borrow_mut().insert(key, summary);
    }
}
