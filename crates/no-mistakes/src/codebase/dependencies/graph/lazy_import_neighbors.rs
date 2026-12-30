fn import_neighbors(
    path: &Path,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visibility: ImportNeighborVisibility<'_>,
    allowed: Option<&HashSet<EdgeKind>>,
    fact_source: LazyImportFacts<'_>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> (Vec<(NodeId, EdgeKind, ImportRoles)>, Option<TsFileFacts>) {
    if let Some(facts) = fact_source
        .prepared
        .and_then(|facts| facts.get_ts_facts(path))
    {
        return (
            import_neighbors_from_facts(
                path,
                facts,
                resolver,
                workspace,
                visibility,
                allowed,
                session.interner(),
            ),
            None,
        );
    }
    if let Some(cache) = fact_source.live_cache {
        let facts = cache
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                std::sync::Arc::new(collect_lazy_file_facts(path, fact_source, session))
            })
            .clone();
        return (
            import_neighbors_from_facts(
                path,
                facts.as_ref(),
                resolver,
                workspace,
                visibility,
                allowed,
                session.interner(),
            ),
            fact_source.retain_collected.then(|| facts.as_ref().clone()),
        );
    }
    let facts = collect_lazy_file_facts(path, fact_source, session);
    let neighbors = import_neighbors_from_facts(
        path,
        &facts,
        resolver,
        workspace,
        visibility,
        allowed,
        session.interner(),
    );
    (neighbors, Some(facts))
}
fn collect_lazy_file_facts(
    path: &Path,
    fact_source: LazyImportFacts<'_>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> TsFileFacts {
    let source_result = match fact_source.sources {
        Some(sources) => sources.read_source_path(path).map_err(|error| error.to_string()),
        None => session.read_source(path).map_err(|error| error.to_string()),
    };
    let source = match source_result {
        Ok(source) => source,
        Err(error) => {
            return TsFileFacts {
                parse_error: Some(format!("failed to read {}: {error}", path.display())),
                ..TsFileFacts::default()
            };
        }
    };
    let stored = fact_source.collect_plan.source.then(|| Arc::clone(&source));
    let parsed = if let Some(proj) =
        crate::codebase::ts_source::facts::collect::components::script(path, &source)
    {
        let projected = Arc::<str>::from(proj.text);
        session.with_recovered_component_program(path, &projected, proj.jsx, proj.allow_return, |program, parsed, error| {
            let mut facts = crate::codebase::ts_source::facts::collect_file_facts_from_program(
                path, fact_source.collect_plan, fact_source.context, parsed, program, None, stored.clone(),
            );
            if facts.component_resource_gap.is_none() {
                facts.component_resource_gap = proj.gap.or(error);
            }
            facts
        })
    } else {
        session.with_recovered_program_status(path, &source, |program, parsed, error, panicked| {
            let mut facts = crate::codebase::ts_source::facts::collect_file_facts_from_program(
                path, fact_source.collect_plan, fact_source.context, parsed, program, error, stored.clone(),
            );
            facts.fatal_parse_error = panicked;
            facts
        })
    };
    match parsed {
        Ok(facts) => facts,
        Err(error) => TsFileFacts {
            parse_error: Some(error.to_string()),
            ..TsFileFacts::default()
        },
    }
}

fn import_neighbors_from_facts(
    path: &Path,
    file_facts: &TsFileFacts,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visibility: ImportNeighborVisibility<'_>,
    allowed: Option<&HashSet<EdgeKind>>,
    interner: &PathInterner,
) -> Vec<(NodeId, EdgeKind, ImportRoles)> {
    let emit = visibility.graph_files.role_emit(path, visibility.report_roles);
    let reachable = reachable_function_scopes(file_facts);
    let mut neighbors: Vec<(NodeId, EdgeKind, ImportRoles)> = Vec::new();
    for (index, extracted) in module_references(file_facts).enumerate() {
        for_each_import_operation(extracted, |imp| {
            let Some(kind) = graph_edge_kind_for_extracted_import(imp, file_facts, &reachable)
            else {
                return;
            };
            let classification = resolver.classify_import(
                &imp.specifier,
                path,
                workspace,
                visibility.lookup(),
                imp.kind,
            );
            let resolver_target = classification
                .resolver_path()
                .and_then(|target| visibility.visible_path(target));
            let entries = workspace_edge_targets(&classification, resolver, imp, path, false, |_| {
                resolver_target.is_some()
            }).map(|p| p.and_then(|target| visibility.visible_path(target)));
            let workspace_target = &entries[0];
            let target = if classification.typescript_workspace_checked() {
                if keeps_workspace_target(kind, imp.kind) || imp.kind == ImportKind::RequireResolve {
                    classification.workspace_path().and_then(|p| visibility.visible_path(p))
                } else {
                    None
                }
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
