use no_mistakes_ts_facts::ast::ParseCountRegistry;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

static REGISTRY: ParseCountRegistry = ParseCountRegistry::new();

#[doc(hidden)]
pub fn begin_parse_count(root: &Path) {
    REGISTRY.begin(root);
}

/// Count only parses on this thread.
///
/// Sequential tests that share fixture files with other lib tests must use this
/// so parallel threads cannot increment the session.
#[doc(hidden)]
pub fn begin_parse_count_this_thread(root: &Path) {
    REGISTRY.begin_this_thread(root);
}

#[doc(hidden)]
pub fn finish_parse_count(root: &Path) -> HashMap<PathBuf, usize> {
    REGISTRY.finish(root)
}

pub(crate) fn record_parse_path(path: &Path) {
    REGISTRY.record(path);
}
