impl ScopedImportResolver<'_> {
    fn classify_target(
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
                let local = facade::local_load(importing_file, kind);
                let kind = workspace_import_kind(self, workspace, importing_file, kind);
                let suffixes = self.suffixes_for(importing_file);
                let runtime_only = kind == ImportKind::RequireResolve && suffixes.is_some();
                let resolver_target = if runtime_only {
                    self.resolver_for(importing_file).with_module_suffix_list(None)
                        .resolve(specifier, importing_file)
                } else {
                    self.resolve(specifier, importing_file)
                };
                let workspace_target = workspace.classify_workspace_load(
                    specifier,
                    importing_file,
                    visible_files,
                    (kind.into(), self.typescript_resolution_mode_for(importing_file)),
                    conditions,
                    || resolver_target.is_some(),
                );
                let workspace_recognized = workspace_target.is_some()
                    || workspace.recognizes_specifier_from(specifier, importing_file);
                let mut typescript_workspace_checked = false;
                let mut resolver_target = resolver_target;
                if resolver_target.is_none() && workspace_recognized {
                    typescript_workspace_checked = true;
                    let mode = self.typescript_resolution_mode_for(importing_file);
                    resolver_target = workspace.typescript_workspace_target(
                        specifier,
                        importing_file,
                        visible_files,
                        crate::workspace_resolution::TypeScriptLoad {
                            kind: typescript_workspace_load_kind(workspace, importing_file, kind, mode),
                            mode,
                            conditions,
                            suffixes: if runtime_only { None } else { suffixes },
                            missing: None,
                            runtime: workspace_target.as_deref().filter(|_| kind != ImportKind::Type),
                        },
                    );
                }
                let resolver_target = resolver_target.or_else(|| {
                    (local == ImportKind::Type && workspace_target.is_none())
                        .then(|| self.type_declaration(specifier, importing_file))
                        .flatten()
                });
                return ImportClassification {
                    possible_targets: Vec::new(),
                    resolver_target,
                    workspace_recognized,
                    workspace_target,
                    typescript_workspace_checked,
                }
                .with_local_target(self, local);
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
