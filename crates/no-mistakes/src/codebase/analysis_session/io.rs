use super::{normalize_path, AnalysisSession, Arc, Entry, OnceLock, Path, PathBuf};

type SourceReadResult = Result<Arc<str>, SourceReadError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceReadError {
    pub path: PathBuf,
    kind: std::io::ErrorKind,
    detail: Arc<str>,
}

impl SourceReadError {
    pub fn kind(&self) -> std::io::ErrorKind {
        self.kind
    }
}

impl std::fmt::Display for SourceReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.detail)
    }
}

impl std::error::Error for SourceReadError {}

impl AnalysisSession {
    /// An explicitly named source belongs to the selecting project's read
    /// policy even when its path is outside the project inventory.
    pub(crate) fn read_named_source(&self, root: &Path, path: &Path) -> SourceReadResult {
        let path = normalize_path(path);
        let sources = self.dataset(root).sources_for(root);
        Self::read_from(&sources, path)
    }

    /// Read through the canonical store for the most-specific prepared dataset.
    /// This keeps source identity stable when one fact universe spans roots.
    pub fn read_source(&self, path: &Path) -> SourceReadResult {
        let path = normalize_path(path);
        let sources = self.source_store_for_path(&path);
        Self::read_from(&sources, path)
    }

    fn read_from(sources: &super::SourceStore, path: PathBuf) -> SourceReadResult {
        let result = if crate::codebase::dependencies::extract::is_indexable(&path) {
            sources.read_source_path(&path)
        } else {
            sources.read_path(&path)
        };
        result.map_err(|error| SourceReadError {
            path,
            kind: error.kind(),
            detail: Arc::from(error.to_string()),
        })
    }

    /// Return the prepared dataset source store for `root` when discovery has
    /// already run. Missing roots stay `None` so callers can keep a file-list
    /// inventory instead of discovering the whole tree.
    pub fn existing_sources_for(
        &self,
        root: &Path,
    ) -> Option<Arc<crate::codebase::ts_source::SourceStore>> {
        if root.as_os_str().is_empty() {
            return None;
        }
        let root = normalize_path(root);
        self.datasets
            .get(&root)
            .and_then(|cell| cell.get().cloned())
            .map(|dataset| dataset.sources_for(&root))
    }

    /// Lightweight reports historically tolerate a malformed automatic project
    /// file. An explicit selection still requires a valid configuration.
    #[doc(hidden)]
    pub fn prepare_source_config(&self, root: &Path, path: Option<&Path>) -> anyhow::Result<()> {
        let dataset = self.dataset(root);
        if dataset.sources_for(root).has_read_policy() {
            return Ok(());
        }
        if path.is_none() {
            let visible_paths = dataset.paths_for(root);
            if let Err(error) =
                crate::config::v2::effective_v2_config_path_from_visible(root, None, &visible_paths)
            {
                if no_mistakes_config::v2::discover::legacy_guardrails::is_legacy_guardrails_error(
                    &error,
                ) {
                    return Err(error);
                }
            }
        }
        match dataset.source_config(path) {
            Ok(config) => dataset
                .sources_for(root)
                .configure_reads(root, &config.filesystem),
            Err(_) if path.is_none() => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Return the invocation's canonical, memoized configuration.
    #[doc(hidden)]
    pub fn config(
        &self,
        root: &Path,
        config_path: Option<&Path>,
    ) -> anyhow::Result<Arc<crate::config::v2::NoMistakesConfig>> {
        self.dataset(root).config(config_path)
    }

    /// Return the invocation's canonical configuration and selected source path.
    #[doc(hidden)]
    pub fn config_with_path(
        &self,
        root: &Path,
        config_path: Option<&Path>,
    ) -> anyhow::Result<(Arc<crate::config::v2::NoMistakesConfig>, Option<PathBuf>)> {
        self.dataset(root).config_with_path(config_path)
    }

    /// Return the invocation's canonical, memoized TypeScript configuration.
    #[doc(hidden)]
    pub fn tsconfig(
        &self,
        root: &Path,
        tsconfig_path: Option<&Path>,
    ) -> anyhow::Result<Arc<crate::codebase::ts_resolver::TsConfig>> {
        self.dataset(root).tsconfig(tsconfig_path)
    }

    /// Request-scoped filter for `root`. A seeded filter is reused for that root.
    #[doc(hidden)]
    pub fn test_file_filter(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
    ) -> Arc<crate::codebase::testing_analysis::test_filter::TestFileFilter> {
        self.test_file_filter_with_visible(root, config, None)
    }

    pub fn test_file_filter_with_visible(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        visible_paths: Option<&[PathBuf]>,
    ) -> Arc<crate::codebase::testing_analysis::test_filter::TestFileFilter> {
        let root = normalize_path(root);
        let cell = self.test_filter_cell(&root);
        Arc::clone(cell.get_or_init(|| {
            self.increment("test_filter.builds", 1);
            let paths = visible_paths
                .map(<[PathBuf]>::to_vec)
                .unwrap_or_else(|| self.visible_paths(&root).paths_for(&root).as_ref().clone());
            Arc::new(
                crate::codebase::testing_analysis::test_filter::TestFileFilter::from_visible_with_sources(
                    &root, config, &paths, self.existing_sources_for(&root).as_deref(),
                ),
            )
        }))
    }

    /// Seed a filter built from prepared project globs. First writer wins.
    #[doc(hidden)]
    pub fn insert_test_file_filter(
        &self,
        root: &Path,
        filter: crate::codebase::testing_analysis::test_filter::TestFileFilter,
    ) {
        let cell = self.test_filter_cell(&normalize_path(root));
        let _ = cell.get_or_init(|| Arc::new(filter));
    }

    fn test_filter_cell(&self, root: &Path) -> Arc<super::TestFilterCell> {
        match self.test_filters.entry(root.to_path_buf()) {
            Entry::Occupied(entry) => Arc::clone(entry.get()),
            Entry::Vacant(entry) => {
                let cell = Arc::new(OnceLock::new());
                entry.insert(Arc::clone(&cell));
                cell
            }
        }
    }
}
