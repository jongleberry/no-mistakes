use super::{ConfigAnchor, ConfigPath, Path, SourceStore};
use no_mistakes_rules_quality::complexity::BaselineRows;
use std::sync::Arc;

/// The row lines of a committed baseline file, for a rule crate that cannot read them.
pub(crate) fn baseline_rows(
    root: &Path,
    file: Option<&str>,
    sources: &SourceStore,
) -> Option<BaselineRows> {
    let anchor = ConfigAnchor::baseline(root, file?, sources);
    Some(Arc::new(move |list, index| anchor.row_line(list, index)))
}

impl ConfigAnchor {
    /// A committed baseline file, whose rows have their own lines.
    pub(crate) fn baseline(root: &Path, file: &str, sources: &SourceStore) -> Self {
        Self {
            file: file.to_string(),
            locations: sources.config_locations(&crate::config::resolve(root, Path::new(file))),
            rule_path: None,
        }
    }

    pub(crate) fn row_line(&self, list: &str, index: usize) -> usize {
        self.root_line(&ConfigPath::default().key(list).index(index))
    }

    /// The line of a top-level key.
    pub(crate) fn key_line(&self, key: &str) -> usize {
        self.root_line(&ConfigPath::default().key(key))
    }

    fn root_line(&self, path: &ConfigPath) -> usize {
        self.locations
            .as_deref()
            .and_then(|locations| locations.line(path))
            .unwrap_or(1)
    }
}
