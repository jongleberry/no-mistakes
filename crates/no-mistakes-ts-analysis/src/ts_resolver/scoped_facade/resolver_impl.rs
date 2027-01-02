impl ImportResolverFacade for ImportResolver<'_> {
    fn custom_conditions(&self, _importer: &Path) -> &[String] {
        ImportResolver::custom_conditions(self)
    }

    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        ImportResolver::resolve(self, specifier, importing_file)
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        ImportResolver::resolution_candidates(self, specifier, importing_file)
    }

    fn visit_unresolved_candidates(
        &self,
        importer: &Path,
        imports: &[(&str, ImportKind)],
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        visit: &mut dyn FnMut(&Path),
    ) {
        for &(specifier, kind) in imports {
            ImportResolver::visit_unresolved_candidates(
                self,
                specifier,
                importer,
                workspace,
                visible_files,
                (kind, &[]),
                &mut *visit,
            );
        }
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        ImportResolver::visible_files(self)
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        ImportResolver::classify_import(
            self,
            specifier,
            importing_file,
            workspace,
            visible_files,
            kind,
        )
    }

    fn matches_paths_alias(&self, specifier: &str, _importing_file: &Path) -> bool {
        self.matches_alias(specifier)
    }

    fn matches_only_catchall_paths_alias(&self, specifier: &str, _importing_file: &Path) -> bool {
        self.matches_only_catchall_alias(specifier)
    }

    fn mapped_paths(&self, specifier: &str, _importing_file: &Path) -> Vec<PathBuf> {
        ImportResolver::mapped_paths(self, specifier)
    }

    fn mapped_prefix_paths(&self, prefix: &str, _importing_file: &Path) -> Vec<MappedPrefixEntry> {
        ImportResolver::mapped_prefix_paths(self, prefix)
    }
}
