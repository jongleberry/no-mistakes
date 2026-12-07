use crate::codebase::rules::changed_lines::ChangedLines;
use crate::codebase::ts_resolver::normalize_path;
use dashmap::DashMap;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ChangedLinesKey {
    root: PathBuf,
    base: String,
    head: Option<String>,
    ignore_whitespace_eol: bool,
    paths: Vec<PathBuf>,
}

impl ChangedLinesKey {
    pub(crate) fn new(
        root: &Path,
        base: &str,
        head: Option<&str>,
        ignore_whitespace_eol: bool,
        paths: &[PathBuf],
    ) -> Self {
        let mut normalized: Vec<PathBuf> = paths.iter().map(|path| normalize_path(path)).collect();
        normalized.sort();
        normalized.dedup();
        Self {
            root: normalize_path(root),
            base: base.to_owned(),
            head: head.map(str::to_owned),
            ignore_whitespace_eol,
            paths: normalized,
        }
    }
}

pub(super) type ChangedLinesCache = DashMap<ChangedLinesKey, Arc<BTreeMap<String, ChangedLines>>>;

impl super::AnalysisSession {
    pub(crate) fn cached_changed_lines(
        &self,
        key: &ChangedLinesKey,
    ) -> Option<Arc<BTreeMap<String, ChangedLines>>> {
        let found = self.changed_lines.get(key).map(|entry| Arc::clone(&entry));
        if found.is_some() {
            self.increment("changed_lines.cache_hits", 1);
        }
        found
    }

    pub(crate) fn store_changed_lines(
        &self,
        key: ChangedLinesKey,
        changed: Arc<BTreeMap<String, ChangedLines>>,
    ) {
        self.changed_lines.insert(key, changed);
    }
}
