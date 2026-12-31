fn import_neighbors(
    path: &Path,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visibility: ImportNeighborVisibility<'_>,
    allowed: Option<&HashSet<EdgeKind>>,
    fact_source: LazyImportFacts<'_>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> (Vec<(NodeId, EdgeKind, ImportRoles)>, Option<TsFileFacts>) {
    let inventory = visibility.graph_files;
    let resolve = |facts: &TsFileFacts| {
        builder_core_components::Scripts::resolve(&fact_source.context.root, path, facts, inventory, resolver)
    };
    let neighbors = |facts: &TsFileFacts, scripts: Option<builder_core_components::Scripts>| {
        let mut edges = import_neighbors_from_facts(
            path, facts, resolver, workspace, visibility, allowed, session.interner(),
        );
        if !facts.component_scripts.is_empty() && allowed.is_none_or(|a| a.contains(&EdgeKind::Import)) {
            for target in scripts.unwrap_or_else(|| resolve(facts)).resolved {
                edges.push((NodeId::file_in(session.interner(), &target), EdgeKind::Import, ImportRoles::RUNTIME));
            }
            edges.sort_by_cached_key(|(node, kind, _)| (cached_node_sort_key(node), kind.sort_key()));
            edges.dedup();
        }
        edges
    };
    if let Some(facts) = fact_source.prepared.and_then(|facts| facts.get_ts_facts(path)) {
        return (neighbors(facts, None), None);
    }
    // The first walk retains real source gaps for diagnostics and reuses the
    // same resolution for edges. Cached facts keep their original specifiers.
    let mut scripts = None;
    let mut collect = || {
        let mut facts = collect_lazy_file_facts(path, fact_source, session);
        if !facts.component_scripts.is_empty() {
            let targets = resolve(&facts);
            if let Some((_, reason)) = targets.missing.first() {
                facts.component_resource_gap.get_or_insert_with(|| reason.clone());
            }
            scripts = Some(targets);
        }
        facts
    };
    if let Some(cache) = fact_source.live_cache {
        let facts = cache.entry(path.to_path_buf())
            .or_insert_with(|| Arc::new(collect()))
            .clone();
        return (neighbors(&facts, scripts), fact_source.retain_collected.then(|| facts.as_ref().clone()));
    }
    let facts = collect();
    (neighbors(&facts, scripts), Some(facts))
}

include!("lazy_import_facts.rs");

fn import_neighbors_from_facts(
    path: &Path,
    file_facts: &TsFileFacts,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visibility: ImportNeighborVisibility<'_>,
    allowed: Option<&HashSet<EdgeKind>>,
    interner: &PathInterner,
) -> Vec<(NodeId, EdgeKind, ImportRoles)> {
    let emit = visibility.graph_files.role_emit_with(path, visibility.report_roles, Some(resolver));
    let reachable = reachable_function_scopes(file_facts);
    let mut neighbors = Vec::new();
    let wants_type = allowed.is_none_or(|k| {
        k.contains(&EdgeKind::TypeImport) || k.contains(&EdgeKind::WorkspaceTypeImport)
    });
    if let Some(catalog) = visibility.catalog.filter(|_| wants_type) {
        for gap in &file_facts.jsdoc.gaps {
            push_jsdoc_diag(catalog, path, gap.line, &gap.text);
        }
    }
    let refs = module_references(file_facts)
        .map(|imp| (imp, false))
        .chain(file_facts.jsdoc.imports.iter().map(|imp| (imp, true)));
    for (index, (extracted, is_jsdoc)) in refs.enumerate() {
        for_each_import_operation(extracted, |imp| {
            let Some(kind) = graph_edge_kind_for_extracted_import(imp, file_facts, &reachable)
            else {
                return;
            };
            let classification = resolver.classify_import(
                &imp.specifier, path, workspace, visibility.lookup(), imp.kind,
            );
            let resolver_target = classification
                .resolver_path()
                .and_then(|target| visibility.visible_path(target));
            let entries = workspace_edge_targets(&classification, resolver, workspace, imp, path, false, |_| {
                resolver_target.is_some()
            }).map(|p| p.and_then(|target| visibility.visible_path(target)));
            let workspace_target = &entries[0];
            let target = if classification.typescript_workspace_checked() {
                (keeps_workspace_target(kind, imp.kind) || imp.kind == ImportKind::RequireResolve)
                    .then(|| classification.workspace_path().and_then(|p| visibility.visible_path(p)))
                    .flatten()
            } else {
                resolver_target.or_else(|| {
                    (keeps_workspace_target(kind, imp.kind)
                        || (imp.kind == ImportKind::RequireResolve
                            && classification.resolver_path().is_none()))
                    .then(|| workspace_target.clone())
                    .flatten()
                })
            };
            let push_neighbor = |neighbors: &mut Vec<(NodeId, EdgeKind, ImportRoles)>,
                                 node: NodeId,
                                 edge_kind: EdgeKind,
                                 target: Option<&Path>| {
                let role = target.map_or(Some(ImportRoles::EMPTY), |target| {
                    edge_roles_for_target(
                        ImportRoleContext::new(path, imp, workspace, file_facts, index, emit.as_ref()),
                        target,
                        &classification,
                        visibility.lookup(),
                        |candidate| path_matches_classification_target(target, candidate, visibility.lookup()),
                        |sibling| neighbors.push((NodeId::file_in(interner, sibling), edge_kind, ImportRoles::COMPILER)),
                    )
                });
                if let Some(role) = role { neighbors.push((node, edge_kind, role)); }
            };
            if is_jsdoc && wants_type && target.is_none() && entries.iter().all(Option::is_none)
                && specifier_is_project(resolver, path, &imp.specifier, &classification, workspace)
            {
                if let Some(catalog) = visibility.catalog {
                    push_jsdoc_diag(catalog, path, imp.line, &imp.specifier);
                }
            }
            if classification.additional_runtime_path(imp.kind).is_some() {
                for entry in entries.iter().flatten().filter(|entry| links_target(kind, entry)) {
                    push_neighbor(&mut neighbors, NodeId::file_in(interner, entry), kind, Some(entry));
                }
            } else if let Some(target) = target {
                if links_target(kind, &target) {
                    push_neighbor(&mut neighbors, NodeId::file_in(interner, &target), kind, Some(&target));
                }
            } else if classification.is_unresolved_external() {
                if let Some(module) = bare_module_node_in(interner, &imp.specifier) {
                    push_neighbor(&mut neighbors, module, kind, None);
                }
            }
            if imp.kind != ImportKind::RequireResolve && kind != EdgeKind::ConditionalRequire {
                for target in entries.into_iter().flatten() {
                    let workspace_kind = if imp.kind == ImportKind::Type {
                        EdgeKind::WorkspaceTypeImport
                    } else {
                        EdgeKind::WorkspaceImport
                    };
                    push_neighbor(&mut neighbors, NodeId::file_in(interner, &target), workspace_kind, Some(&target));
                }
            }
        });
    }
    neighbors.retain(|(_, kind, _)| allowed.is_none_or(|a| a.contains(kind)));
    neighbors.sort_by_cached_key(|(node, kind, _)| (cached_node_sort_key(node), kind.sort_key()));
    neighbors
}

fn push_jsdoc_diag(catalog: &TsConfigCatalog, path: &Path, line: u32, text: &str) {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    catalog.push_diagnostic(TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::JsdocImport,
        config: None, file: Some(path.to_owned()), line: Some(line),
        detail: format!("Incomplete JSDoc type import: {text}"), candidates: Vec::new(),
    });
}
