fn reachable_callback_argument_scopes(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    reachable: &std::collections::HashSet<crate::codebase::dependencies::extract::CallableId>,
) -> crate::fx::FxHashSet<crate::codebase::dependencies::extract::CallableId> {
    if let Some(precomputed) = &facts.call_demand.import_reachability {
        return precomputed.callback_argument_scopes.clone();
    }
    if !facts.has_function_calls() {
        return crate::fx::fx_set();
    }
    facts
        .function_calls()
        .iter()
        .filter(|call| {
            call.is_callback
                && call.invocation
                    == crate::codebase::dependencies::extract::InvocationKind::Callback
                && facts.callback_arguments.binary_search(&call.offset).is_ok()
                && import_scope_is_reachable(call.caller.as_deref(), call.caller_id, facts, reachable)
        })
        .map(|call| crate::codebase::dependencies::extract::CallableId(call.offset))
        .collect()
}

fn import_file_pass(
    (path, facts, reachable): (
        &Path,
        &crate::codebase::ts_source::facts::TsFileFacts,
        &std::collections::HashSet<crate::codebase::dependencies::extract::CallableId>,
    ),
    plan: GraphBuildPlan,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    template_index: &TemplatePathIndex<'_>,
    interner: &PathInterner,
) -> FileImportPass {
    let graph_files = template_index.graph_files;
    let mut emit = None;
    let mut edges = Vec::new();
    let mut edge_roles = fx_map();
    let mut targets = Vec::new();
    let mut possible_edges = Vec::new();
    let mut template_prefixes = Vec::new();
    let mut callback_argument_scopes = None;
    for (index, extracted) in graph_module_references(facts, plan.jsdoc_imports).enumerate() {
        for_each_import_operation(extracted, |imp| {
            if imp.computed {
                if matches!(imp.kind, ImportKind::Dynamic | ImportKind::Require) {
                    if let Some(prefix) = template_prefix_from_specifier(&imp.specifier) {
                        let target = classify_template_prefix(
                            path,
                            prefix,
                            imp.kind,
                            resolver,
                            workspace,
                            template_index,
                        );
                        for file in template_index.conditioned_template_targets(
                            path, prefix, imp.kind, resolver, workspace,
                        ) {
                            possible_edges.push((
                                NodeId::file_in(interner, path),
                                NodeId::file_in(interner, file),
                                import_kind_edge(imp.kind),
                            ));
                        }
                        template_prefixes.push((prefix.to_owned(), target));
                    }
                }
                return;
            }
            let kind = graph_edge_kind_for_extracted_import(imp, facts, reachable);
            let edge_kind = kind.unwrap_or_else(|| edge_kind_for_import(imp));
            let classification =
                resolver.classify_import(&imp.specifier, path, workspace, graph_files, imp.kind);
            let target_path = resolved_import_path(edge_kind, &classification, imp, graph_files);
            let record_target_path =
                record_import_target_path(target_path, &classification, imp, graph_files);
            let recorded = import_target_for(
                record_target_path,
                &classification,
                resolver,
                path,
                &imp.specifier,
                workspace,
                graph_files,
                interner,
            );
            targets.push((
                imp.specifier.clone(),
                imp.kind,
                !(imp.kind == ImportKind::Type && imp.mixed_type_and_value),
                ImportTargetRecord {
                    literal_require_export: imp.kind == ImportKind::RequireResolve
                        && literal_require_export(workspace, &imp.specifier, &recorded),
                    target: recorded,
                    graph_edges: kind.map_or(0, import_edge_bit),
                    runtime_preference: RuntimePreference::for_import(&classification),
                    workspace_entry: classification
                        .workspace_path()
                        .and_then(|entry| graph_files.visible_path(entry))
                        .filter(|entry| {
                            Some(*entry) != record_target_path
                                && (record_target_path.is_some()
                                    || classification.typescript_workspace_checked())
                        })
                        .map(|entry| FileNode::new(interner.intern_path(entry))),
                    // Deletion checks follow reachable actual helpers, like
                    // the Vitest call pass below, even for unresolved targets.
                    dependency_eligible: kind.is_some_and(|kind| {
                        kind != EdgeKind::ConditionalRequire
                            && !(kind == EdgeKind::ConditionalDynamicImport
                                && facts.is_loader_read(index))
                    })
                        || imp.function_scope_id.is_some_and(|scope_id| {
                            callback_argument_scopes
                                .get_or_insert_with(|| {
                                    reachable_callback_argument_scopes(facts, reachable)
                                })
                                .contains(&scope_id)
                        }),
                },
            ));
            if let Some(kind) = kind {
                if let Some(links) = graph_files.linked_inputs.as_ref().filter(|l| l.has_directory_links()) {
                    links.import_links((path, imp, kind), &classification, workspace, interner, &mut edges);
                }
                if let Some(raw_targets) =
                    resolved_import_edge_targets(edge_kind, &classification, imp, graph_files)
                {
                    for target in raw_targets.into_iter().filter(|t| links_target(kind, t)) {
                        let edge = (NodeId::file_in(interner, path), NodeId::file_in(interner, target), kind);
                        let emit = emit.get_or_insert_with(|| graph_files.role_emit_with(path, plan.import_roles, Some(resolver)));
                        let context = ImportRoleContext::new(path, imp, workspace, facts, index, emit.as_ref());
                        append_import_edge((&mut edges, &mut edge_roles), edge, context, &classification, graph_files, interner);
                    }
                } else {
                    edges.extend(import_edge(interner, path, kind, imp, target_path, &classification));
                }
                for raw in classification.possible_paths() {
                    for target in graph_files.visible_paths(raw).into_iter().filter(|t| links_target(kind, t)) {
                        possible_edges.push((NodeId::file_in(interner, path), NodeId::file_in(interner, target), kind));
                    }
                }
            }
        });
    }
    for call in vitest_import_calls(facts) {
        if call.computed || call.receiver != VitestReceiver::Direct {
            continue;
        }
        let classification = resolver.classify_import(
            call.specifier,
            path,
            workspace,
            graph_files,
            ImportKind::Dynamic,
        );
        let target_path = classification
            .resolver_path()
            .and_then(|target| graph_files.visible_path(target))
            .or_else(|| {
                classification
                    .workspace_path()
                    .and_then(|target| graph_files.visible_path(target))
            });
        let recorded = import_target_for(
            target_path,
            &classification,
            resolver,
            path,
            call.specifier,
            workspace,
            graph_files,
            interner,
        );
        targets.push((
            call.specifier.to_owned(),
            ImportKind::Dynamic,
            true,
            ImportTargetRecord {
                target: recorded,
                workspace_entry: None,
                runtime_preference: RuntimePreference::Resolved,
                literal_require_export: false,
                graph_edges: 0,
                dependency_eligible: import_scope_is_reachable(
                    call.caller,
                    call.caller_id,
                    facts,
                    reachable,
                ),
            },
        ));
    }
    FileImportPass { importer: path.to_path_buf(), edges, edge_roles, possible_edges, targets, template_prefixes }
}

type RecordedImportTarget = (String, ImportKind, bool, ImportTargetRecord);
