impl ImportResolver<'_> {
    pub(super) fn emitted_workspace_load(
        &self,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        kind: ImportKind,
    ) -> crate::workspace_resolution::WorkspaceLoadKind {
        let emitted = if kind == ImportKind::Static
            && matches!(
                self.module_resolution,
                crate::workspace_resolution::TypeScriptResolutionMode::Node16
                    | crate::workspace_resolution::TypeScriptResolutionMode::NodeNext
            ) {
            crate::ts_resolver::node_static_import_kind(workspace, importing_file)
        } else {
            kind
        };
        crate::workspace_resolution::WorkspaceLoadKind::from(emitted)
    }

    fn resolve_key(&self, specifier: &str, importing_file: &Path) -> ResolveKey {
        let importing_file = match &self.interner {
            Some(interner) => interner.intern_path(importing_file),
            None => Arc::<Path>::from(normalize_path(importing_file)),
        };
        let specifier = match &self.interner {
            Some(interner) => interner.intern_str(specifier),
            None => Arc::from(specifier),
        };
        ResolveKey {
            module_suffixes: self.module_suffixes.clone(),
            importing_file,
            specifier,
        }
    }

    fn classification_key(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        load: crate::workspace_resolution::WorkspaceLoadKind,
        local_types: bool,
    ) -> ClassificationKey {
        let ResolveKey {
            module_suffixes,
            importing_file,
            specifier,
        } = self.resolve_key(specifier, importing_file);
        let policy = match self.policy {
            ImportResolutionPolicy::Standard => ClassificationPolicy::Standard,
            ImportResolutionPolicy::QueueCompatibility { root } => ClassificationPolicy::Queue {
                root: match &self.interner {
                    Some(interner) => interner.intern_path(root),
                    None => Arc::from(normalize_path(root)),
                },
            },
        };
        ClassificationKey {
            module_suffixes,
            importing_file,
            specifier,
            policy,
            load,
            local_types,
            conditions: self.custom_conditions.clone(),
            workspace: workspace.projection_key(),
        }
    }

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
            && self.module_resolution
                != crate::workspace_resolution::TypeScriptResolutionMode::Unconfigured
        {
            typescript_workspace_checked = true;
            resolver_target = workspace.typescript_workspace_target(
                specifier,
                importing_file,
                visible_files,
                crate::workspace_resolution::TypeScriptLoad {
                    kind: crate::ts_resolver::typescript_workspace_load_kind(
                        workspace,
                        importing_file,
                        kind,
                        self.module_resolution,
                    ),
                    mode: self.module_resolution,
                    conditions: self.custom_conditions(),
                    suffixes: self.module_suffixes.as_deref(),
                    missing: None,
                    runtime: workspace_target
                        .as_deref()
                        .filter(|_| kind != ImportKind::Type),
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
