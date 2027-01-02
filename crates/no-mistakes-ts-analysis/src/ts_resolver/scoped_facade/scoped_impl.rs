impl ImportResolverFacade for ScopedImportResolver<'_> {
    fn possible_custom_conditions(&self, importer: &Path) -> &[String] {
        self.possible_conditions_for(importer)
    }

    fn custom_conditions(&self, importer: &Path) -> &[String] {
        self.conditions_for(importer)
    }

    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        ScopedImportResolver::resolve(self, specifier, importing_file)
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        ScopedImportResolver::resolution_candidates(self, specifier, importing_file)
    }

    fn visit_unresolved_candidates(
        &self,
        importer: &Path,
        imports: &[(&str, ImportKind)],
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        visit: &mut dyn FnMut(&Path),
    ) {
        self.visit_candidates_before_targets(
            importer,
            imports
                .iter()
                .map(|&(specifier, kind)| (specifier, None, kind)),
            workspace,
            visible_files,
            visit,
        );
    }

    fn verbatim_module_syntax(&self, importing_file: &Path) -> bool {
        ScopedImportResolver::verbatim_module_syntax_for(self, importing_file)
    }

    fn compiler_module(&self, importing_file: &Path) -> Option<&str> {
        ScopedImportResolver::compiler_module_for(self, importing_file)
    }

    fn emit_options_for_catalog(
        &self,
        catalog: &super::TsConfigCatalog,
        importing_file: &Path,
    ) -> Option<Option<&super::EmitOptions>> {
        ScopedImportResolver::emit_options_for_catalog(self, catalog, importing_file)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.visible.as_ref().map(ResolverVisible::lookup)
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        ScopedImportResolver::classify_import(
            self,
            specifier,
            importing_file,
            workspace,
            visible_files,
            kind,
        )
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        ScopedImportResolver::matches_paths_alias(self, specifier, importing_file)
    }

    fn matches_only_catchall_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        ScopedImportResolver::matches_only_catchall_paths_alias(self, specifier, importing_file)
    }

    fn mapped_paths(&self, specifier: &str, importing_file: &Path) -> Vec<PathBuf> {
        ScopedImportResolver::mapped_paths(self, specifier, importing_file)
    }

    fn mapped_prefix_paths(&self, prefix: &str, importing_file: &Path) -> Vec<MappedPrefixEntry> {
        ScopedImportResolver::mapped_prefix_paths(self, prefix, importing_file)
    }
}
