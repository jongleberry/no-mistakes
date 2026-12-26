impl TsConfigCatalog {
    /// A runner can use aliases that an ordinary reverse query cannot,
    /// even when both selected the same effective compiler options.
    #[doc(hidden)]
    pub fn same_reverse_scope(&self, other: &Self, file: &Path) -> bool {
        self.reverse_scope(file) == other.reverse_scope(file)
    }

    fn reverse_scope(&self, file: &Path) -> (&TsConfig, bool) {
        self.selection(file).map_or((&self.empty, false), |index| {
            let owner = &self.configs[index];
            (&owner.config, owner.paths_require_base_url_match)
        })
    }

    /// Build the nearest-covering catalog used by dependency traversal and
    /// test planning. Unlike the legacy automatic catalog, every valid visible
    /// primary config participates; when no config covers a file, ownership
    /// falls back to the nearest valid config above it.
    #[doc(hidden)]
    pub fn from_visible_and_sources_covering(
        root: &Path,
        candidate_roots: &[PathBuf],
        visible_paths: &[PathBuf],
        sources: &dyn crate::source_access::SourceAccess,
    ) -> Self {
        CatalogBuilder::new(root, candidate_roots, visible_paths, Some(sources), None)
            .with_visible_covering_ownership()
            .build()
    }

    /// Keep ordinary reverse aliases scoped to root and workspace projects.
    /// A nested base URL can resolve bare names without enabling runner aliases.
    #[doc(hidden)]
    pub fn covering_with_workspace(
        root: &Path,
        visible_paths: &[PathBuf],
        sources: &dyn crate::source_access::SourceAccess,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
    ) -> Self {
        CatalogBuilder::new(root, &[], visible_paths, Some(sources), Some(workspace))
            .with_visible_covering_ownership()
            .build_projected(|configs| {
                // Sibling configs can define different paths in the same
                // directory. Only inherit the actual rooted mappings.
                configs.retain(|owner| owner.rooted || owner.config.base_url.is_some());
                let mappings = |owner: &CatalogConfig| {
                    (owner.config.paths_dir.clone(), owner.config.paths.clone())
                };
                let rooted_paths = configs.iter()
                    .filter(|owner| owner.rooted && !owner.config.paths.is_empty())
                    .map(mappings)
                    .collect::<BTreeSet<_>>();
                for owner in configs.iter_mut().filter(|owner| !owner.rooted) {
                    owner.paths_require_base_url_match = !owner.config.paths.is_empty()
                        && !rooted_paths.contains(&mappings(owner));
                }
            })
    }

    /// Source-independent form of [`Self::from_visible_and_sources_covering`].
    #[doc(hidden)]
    pub fn from_visible_covering(
        root: &Path,
        candidate_roots: &[PathBuf],
        visible_paths: &[PathBuf],
    ) -> Self {
        CatalogBuilder::new(root, candidate_roots, visible_paths, None, None)
            .with_visible_covering_ownership()
            .build()
    }
}
