impl IndexedWorkspaceMap {
    #[doc(hidden)]
    pub fn with_package_types(
        mut self,
        package_types: std::collections::BTreeMap<PathBuf, Option<String>>,
    ) -> Self {
        self.package_types = std::sync::Arc::new(
            package_types
                .into_iter()
                .map(|(path, package_type)| (normalize_path(&path), package_type))
                .collect(),
        );
        self
    }

    /// Nearest package manifest `type` for a source file. A nearer manifest
    /// without `type` correctly shadows an outer `type: module` manifest.
    #[doc(hidden)]
    pub fn package_type_for_file(&self, importing_file: &Path) -> Option<&str> {
        normalize_path(importing_file)
            .ancestors()
            .find_map(|dir| self.package_types.get(dir))
            .and_then(|package_type| package_type.as_deref())
    }
}
