impl ImportResolver<'_> {
    /// Erased import-equals declarations use require mode with the types
    /// condition enabled. Keep this distinct from both runtime and ESM loads.
    pub fn classify_type_require(
        &self,
        specifier: &str,
        file: &Path,
        conditions: &[String],
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible: &dyn VisiblePathLookup,
    ) -> ImportClassification {
        let local = self.resolve(specifier, file);
        let workspace_target = self.with_conditions(conditions, |combined| {
            workspace.classify_workspace_load(
                specifier, file, visible,
                (crate::workspace_resolution::WorkspaceLoadKind::Require, self.module_resolution),
                combined, || local.is_some(),
            )
        });
        let workspace_recognized = workspace.recognizes_specifier_from(specifier, file);
        let mut typescript_workspace_checked = false;
        let mut resolver_target = local;
        if resolver_target.is_none()
            && workspace_recognized
            && self.module_resolution != crate::workspace_resolution::TypeScriptResolutionMode::Unconfigured
        {
            typescript_workspace_checked = true;
            resolver_target = self.with_conditions(conditions, |combined| {
                workspace.typescript_workspace_target(
                    specifier,
                    file,
                    visible,
                    crate::workspace_resolution::TypeScriptLoad {
                        kind: crate::workspace_resolution::WorkspaceLoadKind::Require,
                        mode: self.module_resolution,
                        conditions: combined,
                        suffixes: self.module_suffixes.as_deref(),
                        missing: None,
                        runtime: None,
                    },
                )
            });
        }
        let resolver_target = resolver_target.or_else(|| self.type_declaration(specifier, file));
        ImportClassification {
            possible_targets: Vec::new(),
            resolver_target,
            workspace_recognized,
            workspace_target,
            typescript_workspace_checked,
        }
        .with_local_target(self, ImportKind::Type)
    }

}
