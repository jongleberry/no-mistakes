use no_mistakes_ts_facts::extract::ImportKind;

impl ScopedImportResolver<'_> {
    pub fn classify_import(
        &self,
        specifier: &str,
        importing_file: &ScopedPath,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        if let Some(resolver) = self.fixed_resolver_for(importing_file) {
            return resolver.classify_import(
                specifier,
                importing_file,
                workspace,
                visible_files,
                kind,
            );
        }
        self.resolver_for(importing_file).classify_import(
            specifier,
            importing_file,
            workspace,
            visible_files,
            kind,
        )
    }
}
