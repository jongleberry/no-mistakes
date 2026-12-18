impl IndexedWorkspaceMap {
    /// Overlay nearest-package format metadata without changing workspace
    /// package selection. Manifest-only sibling views can contribute package
    /// types while the ordinary workspace map still owns dependency resolution.
    #[doc(hidden)]
    pub fn with_package_type_overlay(
        &self,
        overlay: std::collections::BTreeMap<PathBuf, Option<String>>,
    ) -> Self {
        let mut package_types = self.package_types.as_ref().clone();
        package_types.extend(overlay);
        self.clone().with_package_types(package_types)
    }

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
