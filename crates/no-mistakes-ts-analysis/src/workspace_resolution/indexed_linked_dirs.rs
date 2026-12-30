impl IndexedWorkspaceMap {
    #[doc(hidden)]
    pub fn with_linked_package_dirs(
        mut self,
        dirs: std::collections::BTreeMap<PathBuf, Vec<PathBuf>>,
    ) -> Self {
        if !dirs.is_empty() {
            self.linked_package_dirs = std::sync::Arc::new(dirs);
        }
        self
    }

    pub fn has_linked_package_dirs(&self) -> bool {
        !self.linked_package_dirs.is_empty()
    }

    pub fn linked_package_links(&self, package_dir: &Path) -> &[PathBuf] {
        self.linked_package_dirs
            .get(&normalize_path(package_dir))
            .map_or(&[], Vec::as_slice)
    }

    /// Directory links traversed when matching a workspace glob for `target`.
    pub fn linked_package_links_for_target(&self, target: &Path) -> &[PathBuf] {
        if self.linked_package_dirs.is_empty() {
            return &[];
        }
        let target = normalize_path(target);
        target
            .ancestors()
            .find_map(|dir| self.linked_package_dirs.get(dir))
            .map_or(&[], Vec::as_slice)
    }
}
