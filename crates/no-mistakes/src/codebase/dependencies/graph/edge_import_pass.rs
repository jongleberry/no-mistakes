fn reachable_callback_argument_scopes(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    reachable: &std::collections::HashSet<crate::codebase::dependencies::extract::CallableId>,
) -> crate::fx::FxHashSet<crate::codebase::dependencies::extract::CallableId> {
    facts
        .function_calls
        .iter()
        .filter(|call| {
            call.is_callback
                && call.invocation
                    == crate::codebase::dependencies::extract::InvocationKind::Callback
                && facts.callback_arguments.binary_search(&call.offset).is_ok()
                && import_scope_is_reachable(
                    call.caller.as_deref(),
                    call.caller_id,
                    facts,
                    reachable,
                )
        })
        .map(|call| crate::codebase::dependencies::extract::CallableId(call.offset))
        .collect()
}

fn import_file_pass(
    path: &Path,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    reachable: &std::collections::HashSet<crate::codebase::dependencies::extract::CallableId>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    template_index: &TemplatePathIndex<'_>,
    interner: &PathInterner,
) -> FileImportPass {
    let graph_files = template_index.graph_files;
    let mut edges = Vec::new();
    let mut targets = Vec::new();
    let mut template_prefixes = Vec::new();
    let mut callback_argument_scopes = None;
    for extracted in module_references(facts) {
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
            let recorded = import_target_for(
                target_path,
                &classification,
                resolver,
                path,
                &imp.specifier,
                workspace,
                graph_files,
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
                    workspace_entry: classification
                        .workspace_path()
                        .and_then(|entry| graph_files.visible_path(entry))
                        .filter(|entry| Some(*entry) != target_path && target_path.is_some())
                        .map(|entry| FileNode::new(interner.intern_path(entry))),
                    dependency_eligible: kind
                        .is_some_and(|kind| kind != EdgeKind::ConditionalRequire)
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
                if let Some(edge) =
                    import_edge(interner, path, kind, imp, target_path, &classification)
                {
                    edges.push(edge);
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
        );
        targets.push((
            call.specifier.to_owned(),
            ImportKind::Dynamic,
            true,
            ImportTargetRecord {
                target: recorded,
                workspace_entry: None,
                literal_require_export: false,
                graph_edges: 0,
                dependency_eligible: import_scope_is_reachable(
                    call.site.caller.as_deref(),
                    call.site.caller_id,
                    facts,
                    reachable,
                ),
            },
        ));
    }
    FileImportPass {
        importer: path.to_path_buf(),
        edges,
        targets,
        template_prefixes,
    }
}

type RecordedImportTarget = (String, ImportKind, bool, ImportTargetRecord);

// Graph targets may include fallback conditions or aliases. Only a matching
// literal root export proves a package path for JSON reader exclusion.
fn literal_require_export(
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    specifier: &str,
    target: &ImportTarget,
) -> bool {
    let ImportTarget::File(path) = target else {
        return false;
    };
    let Some(package) = workspace.package_by_name(specifier) else {
        return false;
    };
    let Some(exports) = package.exports.as_ref() else {
        return false;
    };
    let root = exports.get(".").unwrap_or(exports);
    let entry = match root.as_object() {
        // A custom condition before require may win at runtime. Once a
        // literal require wins, later conditions cannot change the result.
        Some(map) => map
            .iter()
            .find(|(key, _)| *key != "import")
            .and_then(|(key, value)| {
                if key == "require" {
                    value.as_str()
                } else {
                    None
                }
            }),
        _ => root.as_str(),
    };
    entry
        .and_then(|s| s.strip_prefix("./"))
        .is_some_and(|relative| {
            !relative.contains(['%', '?', '#', '\\']) && package.dir.join(relative) == *path
        })
}
