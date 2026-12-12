fn collect_parsed_imports_from_facts<'a>(
    files: &'a [PathBuf],
    facts: &'a dyn TsFactLookup,
) -> ParsedImports<'a> {
    files
        .par_iter()
        .filter_map(|path| {
            facts.get_ts_facts(path).map(|file_facts| {
                let reachable = reachable_function_scopes(file_facts);
                (path, file_facts, reachable)
            })
        })
        .collect()
}

fn collect_import_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> ImportPass {
    let grouped = parsed_imports
        .par_iter()
        .map(|(path, facts, reachable)| {
            import_file_pass(
                path,
                facts,
                reachable,
                resolver,
                workspace,
                graph_files,
                interner,
            )
        })
        .collect::<Vec<_>>();
    let mut pass = ImportPass::default();
    for (importer, edges, targets) in grouped {
        pass.edges.extend(edges);
        for (specifier, target) in targets {
            merge_import_target(&mut pass.targets, &importer, specifier, target);
        }
    }
    pass
}

include!("edge_import_pass.rs");

fn collect_asset_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> Vec<Edge> {
    parsed_imports
        .par_iter()
        .flat_map_iter(|(path, facts, reachable)| {
            facts
                .imports
                .iter()
                .filter(|imp| import_is_reachable(imp, facts, reachable))
                .filter(|imp| !matches!(imp.kind, ImportKind::Type | ImportKind::RequireResolve))
                .filter(|imp| imp.specifier.starts_with('.') || imp.specifier.starts_with('/'))
                .filter_map(|imp| {
                    resolver.resolve(&imp.specifier, path).and_then(|target| {
                        let target = graph_files.visible_path(&target)?;
                        if is_indexable(target) {
                            return None;
                        }
                        Some((
                            NodeId::file_in(interner, *path),
                            NodeId::file_in(interner, target),
                            EdgeKind::AssetImport,
                        ))
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[derive(Default)]
struct WorkspaceImportPass {
    edges: Vec<Edge>,
    eager: FxHashSet<(FileNode, FileNode)>,
}

fn collect_workspace_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> WorkspaceImportPass {
    if !edge_inputs.plan.workspace {
        return WorkspaceImportPass::default();
    }
    collect_workspace_edges(
        parsed_imports,
        resolver,
        workspace,
        edge_inputs.graph_files,
        &edge_inputs.interner,
        edge_inputs.plan.vitest_barrel_runtime,
    )
}

fn collect_workspace_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    interner: &PathInterner,
    track_eager: bool,
) -> WorkspaceImportPass {
    if workspace.packages.is_empty() {
        return WorkspaceImportPass::default();
    }

    parsed_imports
        .par_iter()
        .flat_map_iter(|(path, facts, reachable)| {
            let evaluation = std::cell::OnceCell::new();
            facts
                .imports
                .iter()
                .enumerate()
                .filter(|(_, imp)| {
                    graph_edge_kind_for_extracted_import(imp, facts, reachable).is_some()
                })
                .filter(|(_, imp)| !matches!(imp.kind, ImportKind::RequireResolve))
                .filter_map(|(index, imp)| {
                    let spec = &imp.specifier;
                    if spec.starts_with('.') {
                        return None;
                    }
                    resolver
                        .classify_import(spec, path, workspace, graph_files)
                        .workspace_path()
                        .and_then(|entry| graph_files.visible_path(entry))
                        .map(|entry| {
                            let kind = match imp.kind {
                                ImportKind::Type => EdgeKind::WorkspaceTypeImport,
                                ImportKind::RequireResolve => EdgeKind::RequireResolve,
                                _ => EdgeKind::WorkspaceImport,
                            };
                            (
                                FileNode::new(interner.intern_path(path)),
                                FileNode::new(interner.intern_path(entry)),
                                kind,
                                // Only calls reached from module evaluation count.
                                // Exported loaders are reachable to consumers too.
                                track_eager
                                    && kind == EdgeKind::WorkspaceImport
                                    && match imp.function_scope_id {
                                        Some(id) => reachable.contains(&id)
                                            && evaluation
                                                .get_or_init(|| import_scopes(facts, ImportRoots::Evaluation))
                                                .contains(&id),
                                        None => facts
                                            .instance_field_imports
                                            .binary_search(&index)
                                            .is_err(),
                                    },
                            )
                        })
                })
                .collect::<Vec<_>>()
        })
        .fold(
            WorkspaceImportPass::default,
            |mut pass, (importer, target, kind, eager)| {
                if eager {
                    pass.eager.insert((importer.clone(), target.clone()));
                }
                pass.edges
                    .push((NodeId::File(importer), NodeId::File(target), kind));
                pass
            },
        )
        .reduce(WorkspaceImportPass::default, |mut left, right| {
            left.edges.extend(right.edges);
            left.eager.extend(right.eager);
            left
        })
}
