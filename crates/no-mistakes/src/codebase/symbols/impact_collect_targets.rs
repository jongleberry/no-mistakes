pub(super) fn signature_impact_graph_plan() -> GraphBuildPlan {
    let mut plan = GraphBuildPlan::imports_and_workspace();
    plan.tests = true;
    plan.with_symbols(true)
}

fn signature_impact_edges() -> HashSet<EdgeKind> {
    HashSet::from([
        EdgeKind::Import,
        EdgeKind::TypeImport,
        EdgeKind::DynamicImport,
        EdgeKind::Require,
        EdgeKind::WorkspaceImport,
        EdgeKind::WorkspaceTypeImport,
    ])
}

fn signature_target_symbols(
    target_file: &Path,
    target_symbol: &str,
    export_nodes: &BTreeSet<NodeId>,
    visible_files: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    facts: &TsFactMap,
) -> BTreeMap<PathBuf, BTreeSet<String>> {
    let mut target_symbols = BTreeMap::from([(
        target_file.to_path_buf(),
        BTreeSet::from([target_symbol.to_string()]),
    )]);
    let mut changed = true;
    while changed {
        changed = false;
        let known_symbols: BTreeSet<String> = target_symbols.values().flatten().cloned().collect();
        for node in export_nodes {
            match node {
                NodeId::Symbol { file, symbol, .. } => {
                    // The query already names this export. Qualifying it through
                    // itself would narrow a namespace N to the member N.N.
                    if file.as_ref() == target_file && symbol.as_ref() == target_symbol {
                        continue;
                    }
                    let symbol_name = known_symbols
                        .iter()
                        .filter_map(|candidate| {
                            namespace_reexport_target_symbol(
                                facts,
                                file,
                                symbol,
                                candidate,
                                visible_files,
                            )
                        })
                        .max_by_key(|candidate| candidate.matches('.').count())
                        .or_else(|| {
                            (!is_namespace_reexport_symbol(facts, file, symbol))
                                .then(|| symbol.to_string())
                        });
                    if let Some(symbol_name) = symbol_name {
                        if target_symbols
                            .entry(file.to_path_buf())
                            .or_default()
                            .insert(symbol_name)
                        {
                            changed = true;
                        }
                    }
                }
                NodeId::File(file) => {
                    target_symbols.entry(file.to_path_buf()).or_default();
                }
                NodeId::Module(_)
                | NodeId::QueueJob { .. }
                | NodeId::WorkflowJob { .. }
                | NodeId::WorkflowStep { .. }
                | NodeId::TrpcProcedure { .. } => {}
            }
        }
    }
    target_symbols
}

/// Keep the full target set for erased references and uncertain module reads.
fn split_type_targets(
    targets: &mut BTreeMap<PathBuf, BTreeSet<String>>,
    type_paths: BTreeSet<NodeId>,
) -> Option<BTreeMap<PathBuf, BTreeSet<String>>> {
    if type_paths.is_empty() {
        return None;
    }
    let all = targets.clone();
    for node in type_paths {
        if let NodeId::Symbol { file, symbol, .. } = node {
            if let Some(names) = targets.get_mut(file.as_ref()) {
                names.remove(symbol.as_ref());
            }
        }
    }
    Some(all)
}

fn interned_file_root_paths(export_nodes: &BTreeSet<NodeId>, target_file: &Path) -> Vec<PathBuf> {
    let mut file_roots: Vec<PathBuf> = export_nodes
        .iter()
        .filter_map(NodeId::as_file)
        .map(Path::to_path_buf)
        .collect();
    file_roots.push(target_file.to_path_buf());
    file_roots.sort();
    file_roots.dedup();
    file_roots
}

include!("impact_collect_target_helpers.rs");

fn suggested_test_entries(
    graph: &DepGraph,
    entries: &[NodeEntry],
    production_extra_callers: &[CallerEntry],
    root: &Path,
    file_target_symbols: &BTreeMap<String, BTreeSet<String>>,
    facts: &TsFactMap,
    interner: &crate::codebase::analysis_session::PathInterner,
) -> Vec<NodeEntry> {
    let mut suggested_entries = entries.to_vec();
    let test_edges = HashSet::from([EdgeKind::TestOf]);
    let mut production_files: BTreeSet<PathBuf> = BTreeSet::new();
    for entry in entries {
        if has_file_level_import_edge(&entry.via) {
            let Some(file) = entry.node.as_file() else {
                continue;
            };
            let relative_file = relative_slash_path(root, file);
            if file_target_symbols
                .get(relative_file.as_str())
                .is_some_and(|symbols| {
                    file_entry_uses_any_symbol(root, relative_file.as_str(), symbols, facts)
                })
            {
                production_files.insert(file.to_path_buf());
            }
        } else if !entry.via.contains(&EdgeKind::TestOf)
            && matches!(entry.node, NodeId::Symbol { .. })
        {
            if let Some(file) = entry.node.as_file() {
                production_files.insert(file.to_path_buf());
            }
        }
    }
    for caller in production_extra_callers {
        production_files.insert(crate::config::resolve(root, Path::new(&caller.file)));
    }
    for file in production_files {
        let node = NodeId::file_in(interner, file);
        suggested_entries.extend(graph.dependents_of(&[node], None, Some(&test_edges)));
    }
    suggested_entries
}

fn add_file_imports(
    context: &PreparedReportContext<'_>,
    export_nodes: &BTreeSet<NodeId>,
    target_file: &Path,
    targets: &BTreeMap<PathBuf, BTreeSet<String>>,
    entries: &mut Vec<NodeEntry>,
) -> BTreeMap<String, BTreeSet<String>> {
    let interner = context.session.interner();
    let file_import_edges = HashSet::from([EdgeKind::DynamicImport, EdgeKind::Require]);
    let mut file_entry_target_symbols: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for root_path in interned_file_root_paths(export_nodes, target_file) {
        let file_root = NodeId::file_in(interner, &root_path);
        let symbols_for_root = targets.get(&root_path).cloned().unwrap_or_default();
        let file_entries = context.graph.dependents_of(
            std::slice::from_ref(&file_root),
            Some(1),
            Some(&file_import_edges),
        );
        if !symbols_for_root.is_empty() {
            for entry in &file_entries {
                if has_file_level_import_edge(&entry.via) {
                    if let Some(path) = entry.node.as_file() {
                        file_entry_target_symbols
                            .entry(relative_slash_path(context.root, path))
                            .or_default()
                            .extend(symbols_for_root.iter().cloned());
                    }
                }
            }
        }
        entries.extend(file_entries);
    }
    file_entry_target_symbols
}
