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

    /// A nested baseUrl owns bare-name resolution together with its effective
    /// paths. Paths are tried before baseUrl, including targets outside it.
    /// Preserve child ownership below those projects without enabling unrelated
    /// paths-only runner configs in the ordinary reverse catalog.
    #[doc(hidden)]
    pub fn covering_with_workspace(
        root: &Path,
        visible_paths: &[PathBuf],
        sources: &dyn crate::source_access::SourceAccess,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
    ) -> Self {
        let builder = CatalogBuilder::new(root, &[], visible_paths, Some(sources), Some(workspace))
            .with_visible_covering_ownership();
        let root_dir = builder.root_real.clone();
        builder.build_projected(|configs| {
            // A child can inherit paths without inheriting its parent's baseUrl.
            // Keep it in the normal ownership selection, including include/exclude.
            let projects = configs
                .iter()
                .filter(|owner| {
                    owner.config.base_url.is_some() && owner.matcher.real_dir != root_dir
                })
                .map(|owner| owner.matcher.real_dir.clone())
                .collect::<BTreeSet<_>>();
            configs.retain(|owner| {
                owner.rooted
                    || owner.config.base_url.is_some()
                    || owner
                        .matcher
                        .real_dir
                        .ancestors()
                        .skip(1)
                        .any(|dir| projects.contains(dir))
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
