use super::{ConfigAnchor, ConfigPath, Path, SourceStore};

impl ConfigAnchor {
    /// A committed baseline file, whose rows have their own lines.
    #[doc(hidden)]
    pub fn baseline(root: &Path, file: &str, sources: &SourceStore) -> Self {
        Self {
            file: file.to_string(),
            locations: sources.config_locations(&crate::config::resolve(root, Path::new(file))),
            rule_path: None,
        }
    }

    #[doc(hidden)]
    pub fn row_line(&self, list: &str, index: usize) -> usize {
        self.root_line(&ConfigPath::default().key(list).index(index))
    }

    /// The line of a top-level key.
    #[doc(hidden)]
    pub fn key_line(&self, key: &str) -> usize {
        self.root_line(&ConfigPath::default().key(key))
    }

    fn root_line(&self, path: &ConfigPath) -> usize {
        self.locations
            .as_deref()
            .and_then(|locations| locations.line(path))
            .unwrap_or(1)
    }
}
