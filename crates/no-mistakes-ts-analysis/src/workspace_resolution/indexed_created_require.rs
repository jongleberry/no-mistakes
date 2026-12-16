impl IndexedWorkspaceMap {
    pub fn with_require_entries(
        mut self,
        entries: std::collections::BTreeMap<PathBuf, PathBuf>,
    ) -> Self {
        self.require_entries = std::sync::Arc::new(
            entries
                .into_iter()
                .map(|(dir, entry)| (normalize_path(&dir), normalize_path(&entry)))
                .collect(),
        );
        self
    }

    /// Resolve a package redirect loaded through `createRequire` with Node's
    /// strict require semantics. Local `./...` imports mappings and TypeScript
    /// paths aliases are intentionally outside this projection.
    pub fn resolve_created_require_redirect_from_file_visible(
        &self,
        specifier: &str,
        importing_file: &Path,
        visible_files: &dyn VisiblePathLookup,
    ) -> Option<PathBuf> {
        if !specifier.starts_with('#') {
            return None;
        }
        let importing_package = self.nearest_package(importing_file)?;
        let redirect = importing_package.strict_require_import_target(specifier)?;
        if redirect.starts_with("./") {
            return None;
        }
        let (name, subpath) = package_name_and_subpath(&redirect)?;
        let package = self.package_by_name(&name)?;
        let base = match subpath {
            Some(subpath) => package.strict_require_subpath_base(&subpath)?,
            None => package.strict_require_root_base(
                self.require_entries
                    .get(&normalize_path(&package.dir))
                    .map(PathBuf::as_path),
            )?,
        };
        if package.exports.is_some() {
            resolve_exact_workspace_path(&base, Some(visible_files))
        } else {
            resolve_require_workspace_path(&base, Some(visible_files))
        }
    }
}
