impl WorkspaceMap {
    pub fn with_manifest_dirs(mut self, dirs: impl IntoIterator<Item = PathBuf>) -> Self {
        self.manifest_dirs = dirs.into_iter().map(|dir| normalize_path(&dir)).collect();
        self
    }

    fn self_referencing_package(
        &self,
        name: &str,
        importing_file: Option<&Path>,
    ) -> Option<&WorkspacePackage> {
        let package = self.nearest_package(importing_file?)?;
        (!package.name.is_empty() && package.name == name && package.exports.is_some())
            .then_some(package)
    }

    pub fn nearest_package(&self, importing_file: &Path) -> Option<&WorkspacePackage> {
        for candidate in normalize_path(importing_file).ancestors() {
            if let Some(package) = self.package_by_dir(candidate) {
                return Some(package);
            }
            if let Some(root) = self
                .root_package
                .as_ref()
                .filter(|root| normalize_path(&root.dir) == candidate)
            {
                return Some(root);
            }
            if self.manifest_dirs.contains(candidate) {
                return None;
            }
        }
        None
    }
}
