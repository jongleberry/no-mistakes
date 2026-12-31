use crate::codebase::ts_resolver::EmitOptions;

fn path_matches_classification_target(
    target: &Path,
    candidate: Option<&Path>,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) -> bool {
    candidate.is_some_and(|path| path == target || visible.visible_alias(path).as_deref() == Some(target))
}

fn is_json_path(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

struct RoleConfigs {
    // The import and workspace passes share this request's catalog and visible paths.
    by_importer: dashmap::DashMap<PathBuf, EmitOptions, rustc_hash::FxBuildHasher>,
    dataset: Arc<crate::codebase::analysis_dataset::AnalysisDataset>,
    catalog: Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    explicit: Option<EmitOptions>,
    visible: crate::fx::PathSet,
}

impl GraphFiles {
    pub(super) fn prepare_role_configs(
        &mut self,
        dataset: Arc<crate::codebase::analysis_dataset::AnalysisDataset>,
        explicit: Option<&Path>,
        paths: &[PathBuf],
        catalog: Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    ) -> Result<()> {
        let explicit = explicit.map(|path| dataset.tsconfig_with_emit(Some(path)))
            .transpose()?.map(|config| config.1.clone());
        let visible = paths.iter()
            .filter(|path| matches!(path.file_name().and_then(|s| s.to_str()), Some("tsconfig.json" | "jsconfig.json")))
            .cloned().collect();
        self.role_configs = Some(Arc::new(RoleConfigs { dataset, explicit, visible, catalog, by_importer: Default::default() }));
        Ok(())
    }

    // Shared files may have options prepared for a different report.
    #[cfg(test)] fn role_emit(&self, path: &Path, report: bool) -> Option<EmitOptions> { self.role_emit_with(path, report, None) }

    fn role_emit_with(&self, path: &Path, report: bool, resolver: Option<&dyn ImportResolution>) -> Option<EmitOptions> {
        if !report { return None; }
        let emit = self.role_configs.as_ref().map(|configs| {
            configs.explicit.clone().unwrap_or_else(|| {
                let catalog_emit = resolver.and_then(|r| r.emit_options_for_catalog(&configs.catalog, path));
                if let Some(Some(emit)) = catalog_emit { return emit.clone(); }
                if let Some(emit) = configs.by_importer.get(path) { return emit.clone(); }
                let computed = match catalog_emit {
                    Some(None) => configs.dataset.nearest_config(path, &configs.visible).1,
                    _ => configs.catalog.emit_for(path).cloned()
                        .unwrap_or_else(|| configs.dataset.nearest_config(path, &configs.visible).1),
                };
                configs.by_importer.insert(path.to_owned(), computed.clone());
                computed
            })
        });
        Some(emit.unwrap_or_default())
    }
}

struct ImportRoleContext<'a> {
    compiler_reference: bool,
    report: bool,
    erased: bool,
    resolves_json: bool,
    importer: &'a Path,
    import: &'a ExtractedImport,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
}

impl<'a> ImportRoleContext<'a> {
    fn new(
        importer: &'a Path,
        import: &'a ExtractedImport,
        workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        facts: &TsFileFacts,
        index: usize,
        emit: Option<&EmitOptions>,
    ) -> Self {
        let erased = if let Some(emit) = emit {
            facts.module_reference_is_erased(importer, import, index, emit)
        } else {
            import.kind == ImportKind::Type || is_declaration_path(importer)
        };
        let resolves_json = emit.is_some_and(EmitOptions::resolves_json);
        Self { importer, import, workspace, erased, resolves_json,
            compiler_reference: facts.compiler_reference(importer, import.kind, index),
            report: emit.is_some(),
        }
    }
}

/// Shared role classifier for both canonical graph construction and lazy import
/// walks so `dependencies`, `dependents`, and `dependencies --relationship import`
/// emit identical `roles`.
fn edge_roles_for_target(
    context: ImportRoleContext<'_>,
    target: &Path,
    classification: &ImportClassification,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    matches_target: impl Fn(Option<&Path>) -> bool,
    add_compiler: impl FnOnce(&Path),
) -> Option<ImportRoles> {
    let ImportRoleContext { importer, import, workspace, erased, resolves_json, compiler_reference, report } = context;
    let specifier = &import.specifier;
    let import_kind = import.kind;
    if !compiler_reference {
        // A workspace can offer distinct type and runtime entries. A plain
        // TypeScript require reads only the runtime entry.
        if report && import_kind == ImportKind::Require && classification.typescript_workspace_checked()
            && !matches_target(classification.workspace_path()) {
            return None;
        }
        return Some(if erased || is_declaration_path(target) { ImportRoles::EMPTY } else { ImportRoles::RUNTIME });
    }
    // A legacy fallback can keep a dependency visible without establishing
    // which declaration an unknown TypeScript version would select.
    if is_declaration_path(target)
        && workspace.version_candidates(importer, specifier).iter().any(|path| path == target)
    {
        return Some(ImportRoles::EMPTY);
    }
    if classification.typescript_workspace_checked() {
        let mut roles = ImportRoles::EMPTY;
        let compiler_match = matches_target(classification.resolver_path()) && !crate::codebase::ts_resolver::is_stripped_query_or_fragment(specifier, target);
        if compiler_match && (!is_json_path(target) || resolves_json) {
            roles = roles.union(ImportRoles::COMPILER);
        }
        let runtime_match = !erased
            && !is_declaration_path(target)
            && matches_target(classification.workspace_path());
        if runtime_match {
            roles = roles.union(ImportRoles::RUNTIME);
        }
        return Some(roles);
    }
    if matches_target(classification.resolver_path()) {
        if crate::codebase::ts_resolver::is_stripped_query_or_fragment(specifier, target) {
            return Some(ImportRoles::EMPTY);
        }
        if is_json_path(target) {
            return Some(json_import_roles(erased, resolves_json));
        }
        if !is_indexable(target) {
            return Some(ImportRoles::EMPTY);
        }
        if let Some(sibling) = report.then(|| classification.local_compiler_sibling(specifier, import_kind, visible)).flatten() {
            add_compiler(&sibling);
            return Some(if erased { ImportRoles::EMPTY } else { ImportRoles::RUNTIME });
        }
        return Some(if erased || is_declaration_path(target) {
            ImportRoles::COMPILER
        } else {
            ImportRoles::BOTH
        });
    }
    Some(if erased {
        ImportRoles::COMPILER
    } else if !is_declaration_path(target) {
        ImportRoles::RUNTIME
    } else {
        ImportRoles::EMPTY
    })
}

fn json_import_roles(erased: bool, resolves_json: bool) -> ImportRoles {
    match (erased, resolves_json) {
        (true, false) => ImportRoles::EMPTY,
        (true, true) => ImportRoles::COMPILER,
        (false, false) => ImportRoles::RUNTIME,
        (false, true) => ImportRoles::BOTH,
    }
}

fn append_import_edge(
    (edges, roles): (&mut Vec<Edge>, &mut EdgeRoles),
    edge: Edge,
    context: ImportRoleContext<'_>,
    classification: &ImportClassification,
    files: &GraphFiles,
    interner: &PathInterner,
) {
    if let Some(target) = edge.1.as_file() {
        let matches = |candidate: Option<&Path>| candidate.is_some_and(|path| {
            path == target || files.visible_paths(path).contains(&target)
        });
        let Some(role) = edge_roles_for_target(context, target, classification, files, matches, |sibling| {
            let node = NodeId::file_in(interner, sibling);
            merge_edge_role(roles, &edge.0, &node, edge.2, ImportRoles::COMPILER);
            edges.push((edge.0.clone(), node, edge.2));
        }) else { return };
        merge_edge_role(roles, &edge.0, &edge.1, edge.2, role);
    }
    edges.push(edge);
}
