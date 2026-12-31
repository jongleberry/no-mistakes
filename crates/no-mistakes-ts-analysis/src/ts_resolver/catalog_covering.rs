impl TsConfigCatalog {
    /// Reuse the owning project's inherited options without loading it again.
    pub fn emit_for(&self, importer: &Path) -> Option<&EmitOptions> {
        self.emit_at(self.selection(importer))
    }

    pub(crate) fn emit_at(&self, selection: Option<usize>) -> Option<&EmitOptions> {
        selection.map(|index| &self.configs[index].emit)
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

impl<'a> CatalogBuilder<'a> {
    /// Seed only projects above the requested files. References may cross
    /// directories, so validate those against the original inventory.
    #[doc(hidden)]
    pub fn competing_importer_projects<'f>(
        root: &Path,
        files: impl Iterator<Item = &'f Path>,
        visible: &'a crate::fx::PathSet,
        sources: &'a dyn crate::source_access::SourceAccess,
        workspace: &'a crate::workspace_resolution::IndexedWorkspaceMap,
    ) -> Option<TsConfigCatalog> {
        let mut builder = Self::new(root, &[], &[], Some(sources), Some(workspace))
            .with_visible_covering_ownership();
        let mut dirs = BTreeSet::new();
        let mut aliased = false;
        for file in files {
            let real = real_path(file);
            aliased |= real.as_deref().is_some_and(|path| path != file);
            for path in std::iter::once(file).chain(real.as_deref()) {
                dirs.extend(path.ancestors().skip(1).map(Path::to_owned));
            }
        }
        builder.candidate_roots.retain(|dir| dirs.contains(dir));
        builder.visible = dirs.iter().filter_map(|dir| {
            project_config_candidate(dir, |path| visible.contains(path))
        }).collect();
        // A sole primary without references is also the nearest fallback,
        // even if its include/exclude rules do not cover the importer.
        // Avoid compiling matchers when there is no choice to make.
        if !aliased && builder.visible.len() <= 1 {
            let path = builder.visible.iter().next()?.clone();
            if builder.load_effective(&path).ok()?.references.is_empty() {
                return None;
            }
        }
        builder.reference_visibility = Some(visible);
        Some(builder.build())
    }
}
