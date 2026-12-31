impl SourceStore {
    pub(crate) fn record_django_fallbacks(&self, paths: BTreeSet<PathBuf>) {
        self.python_diagnostics
            .django_fallbacks
            .get_or_init(|| paths);
    }

    #[doc(hidden)]
    pub fn requires_django_fallback(&self, path: &Path) -> bool {
        self.python_diagnostics
            .django_fallbacks
            .get()
            .is_some_and(|paths| paths.contains(path))
    }
}
