//! Escape cause provenance and worklist tracking.

use super::globs::{UnselectedLoad, UnselectedLoadKind};
use super::Key;
use crate::nested_controls::extract::DynamicLoad;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::nested_controls) enum EscapeCause {
    #[default]
    Direct,
    DynamicLoad {
        file: String,
        line: usize,
        has_prefix: bool,
    },
    UnreadGlob {
        file: String,
        line: usize,
    },
}

#[derive(Default)]
pub(super) struct Found {
    pub(super) keys: FxHashMap<Key, EscapeCause>,
    pub(super) pending: Vec<(Key, EscapeCause)>,
    pub(super) modules: FxHashSet<PathBuf>,
    current_cause: EscapeCause,
    /// `(module, name)` already followed: many files hand on the same export.
    pub(super) values: FxHashSet<Key>,
}

impl Found {
    pub(super) fn set_cause(&mut self, cause: EscapeCause) {
        self.current_cause = cause;
    }

    pub(super) fn add(&mut self, key: Option<Key>) {
        let Some(key) = key else { return };
        let cause = self.current_cause.clone();
        match self.keys.entry(key.clone()) {
            Entry::Vacant(entry) => {
                entry.insert(cause.clone());
                self.pending.push((key, cause));
            }
            Entry::Occupied(mut entry) if cause < *entry.get() => {
                entry.insert(cause.clone());
                self.pending.push((key, cause));
            }
            Entry::Occupied(_) => {}
        }
    }
}

pub(super) fn push_unselected_dynamic_loads(
    root: &Path,
    path: &Path,
    loads: &[DynamicLoad],
    out: &mut Vec<UnselectedLoad>,
) {
    let rel = relative_slash_path(root, path);
    for load in loads {
        out.push(UnselectedLoad {
            file: rel.clone(),
            line: load.line,
            path: path.to_path_buf(),
            kind: UnselectedLoadKind::Dynamic(load.prefix.clone()),
        });
    }
}
