impl SourceStore {
    pub(crate) fn record_django_launchers(&self, paths: BTreeSet<PathBuf>) {
        self.python_diagnostics
            .django_launchers
            .get_or_init(|| paths);
    }

    #[doc(hidden)]
    pub fn is_django_launcher(&self, path: &Path) -> bool {
        self.python_diagnostics
            .django_launchers
            .get()
            .is_some_and(|paths| paths.contains(path))
    }
}
