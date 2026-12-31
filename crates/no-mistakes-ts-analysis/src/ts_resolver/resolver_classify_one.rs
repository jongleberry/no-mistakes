impl ImportResolver<'_> {
    fn classify_uncached(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn crate::ts_resolver::VisiblePathLookup,
        load: crate::workspace_resolution::WorkspaceLoadKind,
        kind: ImportKind,
    ) -> ImportClassification {
        let mut resolver_target = self.resolve(specifier, importing_file);
        let workspace_target = workspace.classify_workspace_load(
            specifier,
            importing_file,
            visible_files,
            (load, self.module_resolution),
            self.custom_conditions(),
            || resolver_target.is_some(),
        );
        let workspace_recognized = workspace_target.is_some()
            || workspace.recognizes_specifier_from(specifier, importing_file);
        let mut typescript_workspace_checked = false;
        if resolver_target.is_none()
            && workspace_recognized
            && self.module_resolution != crate::workspace_resolution::TypeScriptResolutionMode::Unconfigured
        {
            typescript_workspace_checked = true;
            resolver_target = workspace.typescript_workspace_target(
                specifier,
                importing_file,
                visible_files,
                crate::workspace_resolution::TypeScriptLoad {
                    kind: crate::ts_resolver::typescript_workspace_load_kind(workspace, importing_file, kind, self.module_resolution),
                    mode: self.module_resolution,
                    conditions: self.custom_conditions(),
                    suffixes: self.module_suffixes.as_deref(),
                    missing: None,
                    runtime: workspace_target.as_deref().filter(|_| kind != ImportKind::Type),
                },
            );
        }
        let local = facade::local_load(importing_file, kind);
        if local == ImportKind::Type && resolver_target.is_none() && workspace_target.is_none() {
            resolver_target = self.type_declaration(specifier, importing_file);
        }
        ImportClassification {
            possible_targets: Vec::new(),
            resolver_target,
            workspace_target,
            workspace_recognized,
            typescript_workspace_checked,
        }
        .with_local_target(self, local)
}
}
