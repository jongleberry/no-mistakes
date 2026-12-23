impl TsConfigCatalog {
    /// Build the nearest-covering catalog used by dependency traversal and
    /// test planning. Unlike the legacy automatic catalog, every valid visible
    /// primary config participates and a file without covering config uses no
    /// project tsconfig.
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
