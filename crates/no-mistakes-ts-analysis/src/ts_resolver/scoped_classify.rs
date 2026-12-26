use no_mistakes_ts_facts::extract::ImportKind;

impl ScopedImportResolver<'_> {
    fn conditions_for(&self, importer: &ScopedPath) -> &[String] {
        if !self.has_custom_conditions {
            return &[];
        }
        self.importer_selection(importer).map_or(&[], |index| {
            self.catalog.configs[index].custom_conditions.as_slice()
        })
    }

    pub fn classify_import(
        &self,
        specifier: &str,
        importing_file: &ScopedPath,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        if !specifier.starts_with('.') {
            let conditions = self.conditions_for(importing_file);
            if !conditions.is_empty() {
                let resolver_target = self.resolve(specifier, importing_file);
                let workspace_target = workspace.classify_workspace_load(
                    specifier,
                    importing_file,
                    visible_files,
                    kind.into(),
                    conditions,
                    || {
                        resolver_target.is_some()
                            || self.matches_paths_alias(specifier, importing_file)
                    },
                );
                let resolver_target = resolver_target.or_else(|| {
                    (kind == ImportKind::Type && workspace_target.is_none())
                        .then(|| self.type_declaration(specifier, importing_file))
                        .flatten()
                });
                return ImportClassification {
                    resolver_target,
                    workspace_recognized: workspace_target.is_some()
                        || workspace.recognizes_specifier_from(specifier, importing_file),
                    workspace_target,
                };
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
