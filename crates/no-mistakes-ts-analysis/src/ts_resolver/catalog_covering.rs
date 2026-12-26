impl TsConfigCatalog {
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
                // The directory defining paths survives extends, even when
                // the child overrides baseUrl. Keep those rooted mappings.
                let rooted_paths = configs.iter()
                    .filter(|owner| owner.rooted && !owner.config.paths.is_empty())
                    .map(|owner| owner.config.paths_dir.clone())
                    .collect::<BTreeSet<_>>();
                configs.retain_mut(|owner| {
                    if owner.rooted {
                        return true;
                    }
                    if !rooted_paths.contains(&owner.config.paths_dir) {
                        // Nested mappings can shadow an ordinary baseUrl edge,
                        // but cannot introduce runner-only aliases.
                        owner.paths_require_base_url_match = !owner.config.paths.is_empty();
                    }
                    owner.config.base_url.is_some()
                });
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
