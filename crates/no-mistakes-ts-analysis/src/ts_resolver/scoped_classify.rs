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
        if !specifier.starts_with('.') && self.has_custom_conditions {
            if let Some(index) = self.importer_selection(importing_file) {
                let conditions = &self.catalog.configs[index].custom_conditions;
                if !conditions.is_empty() {
                    let workspace_target = workspace.resolve_with_conditions(
                        specifier, importing_file, visible_files, kind.into(), conditions,
                    );
                    return ImportClassification {
                        resolver_target: self.resolve(specifier, importing_file),
                        workspace_recognized: workspace_target.is_some()
                            || workspace.recognizes_specifier_from(specifier, importing_file),
                        workspace_target,
                    };
                }
            }
        }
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
