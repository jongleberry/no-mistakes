use super::{
    bfs_path_find, compile_registry_globset, finish, path_confidence, push_registry_hints,
    push_resource_diagnostics, relative_path, resource_edge_detail, slash_node_name,
    symbol_aware_start_nodes, Confidence, HashMap, HashSet, ImpactArgs, ImpactReason,
    NoMistakesConfig, NodeId, Path, PathBuf, Result, SelectedTest, TestPlan, WarningKey,
};
use crate::tests::{setup_candidates::Trace, storage_candidates, storage_dependents};

/// Project an impact plan from a request-scoped graph prepared by the caller.
/// The caller owns the graph's discovery snapshot, facts, and canonical graph.
pub(crate) fn generate_impact_plan_with_prepared(
    args: &ImpactArgs,
    root: &Path,
    config: &NoMistakesConfig,
    mut impact_graph: crate::tests::impact_graph::ImpactGraph,
) -> Result<TestPlan> {
    impact_graph.graph.link_possible_type_readers();
    super::launch_links::add(root, args, &mut impact_graph);
    let graph = &impact_graph.graph;
    let test_filter = &impact_graph.test_filter;
    let registry_set = compile_registry_globset(&config.tests.impact.registries);
    let mut selected_map: HashMap<PathBuf, SelectedTest> = HashMap::new();
    let mut warnings = std::mem::take(&mut impact_graph.config_warnings);
    let inputs = crate::tests::entrypoint_diagnostics::warnings(
        root,
        &args.entrypoints,
        &args.entrypoint_symbols,
        crate::tests::entrypoint_diagnostics::SymbolScope::Graph(graph),
        None,
    )?;
    crate::tests::push_unique_warnings(&mut warnings, inputs);
    let mut warnings_seen: HashSet<WarningKey> = HashSet::new();
    warnings.extend(super::version_warnings(root, graph));
    let mut registry_seen: HashSet<(String, String)> = HashSet::new();
    let mut inputs = finish::Inputs::default();

    for (index, raw) in args.entrypoints.iter().enumerate() {
        let (raw_file, symbol) = crate::tests::entrypoint_diagnostics::parse(
            raw,
            args.entrypoint_symbols.get(index).and_then(Option::as_ref),
        );
        if symbol.is_some() && !args.include_symbols {
            anyhow::bail!(
                "Entrypoint `{}` uses `#symbol`; pass --symbols to enable symbol traversal.",
                raw
            );
        }
        let file = crate::config::resolve(root, &raw_file);
        let normalized = no_mistakes::codebase::ts_resolver::normalize_path(&file);
        let in_scope = inputs.record(root, config, &impact_graph, &normalized, symbol.is_none());
        let start_nodes =
            symbol_aware_start_nodes(graph, &normalized, symbol.as_ref(), args.include_symbols);
        let rel_changed = symbol
            .as_ref()
            .filter(|_| args.include_symbols)
            .map_or_else(
                || relative_path(root, &normalized),
                |symbol| format!("{}#{}", relative_path(root, &normalized), symbol),
            );

        // A dynamic resource call has no edge but its consumer is still relevant.
        push_resource_diagnostics(graph, root, &normalized, &mut warnings, &mut warnings_seen);

        // A registry hint names a file and can be unrelated to an individual
        // export. Only emit it for whole-file entrypoints.
        if symbol.is_none() {
            storage_candidates::select(root, graph, test_filter, &normalized, &mut selected_map);
            if let Some(registry_set) = registry_set.as_ref() {
                push_registry_hints(
                    graph,
                    &normalized,
                    root,
                    registry_set,
                    &mut warnings,
                    &mut registry_seen,
                );
            }
        }

        if test_filter.is_match(root, &normalized) {
            let rel_test = relative_path(root, &normalized);
            let entry = selected_map
                .entry(normalized.clone())
                .or_insert_with(|| SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file: rel_test,
                    confidence: Confidence::High,
                    targets: Vec::new(),
                    reasons: Vec::new(),
                });
            entry.confidence = Confidence::High;
            let reason = ImpactReason {
                changed_file: rel_changed.clone(),
                path: vec![rel_changed.clone()],
                via: vec!["self".to_string()],
                via_details: Vec::new(),
            };
            if !entry.reasons.contains(&reason) {
                entry.reasons.push(reason);
            }
            if !test_filter.trace_test_consumers(root, &normalized)
                && !graph.is_playwright_prerequisite(&normalized)
            {
                continue;
            }
        }
        for start_node in start_nodes {
            let (reachable_tests, path_parents) =
                bfs_path_find(graph, &start_node, test_filter, root);
            if symbol.is_some() {
                let trace = Trace::from_node(&start_node, &path_parents, &rel_changed);
                trace.merge(root, graph, test_filter, &mut selected_map);
            }

            for (test_node, edge_path) in reachable_tests {
                let NodeId::File(path) = &test_node else {
                    continue;
                };
                let test_path = path.to_path_buf();
                if !in_scope && test_path.extension().is_some_and(|ext| ext == "rs") {
                    continue;
                }
                let rel_test = relative_path(root, &test_path);
                let path_conf = path_confidence(&edge_path);

                let mut node_chain = vec![slash_node_name(&test_node, root)];
                let mut reverse_details = Vec::new();
                let mut curr = test_node;
                while let Some((parent, kind)) = path_parents.get(&curr) {
                    if let Some(file) = curr.as_file() {
                        push_resource_diagnostics(
                            graph,
                            root,
                            file,
                            &mut warnings,
                            &mut warnings_seen,
                        );
                    }
                    node_chain.push(slash_node_name(parent, root));
                    reverse_details.push(resource_edge_detail(graph, &curr, parent, *kind, root));
                    crate::tests::push_edge_warning(
                        root,
                        &curr,
                        parent,
                        *kind,
                        &mut warnings,
                        &mut warnings_seen,
                    );
                    curr = parent.clone();
                }
                if let Some(file) = curr.as_file() {
                    push_resource_diagnostics(graph, root, file, &mut warnings, &mut warnings_seen);
                }
                node_chain.reverse();
                reverse_details.reverse();

                let via_strings: Vec<String> = edge_path
                    .iter()
                    .map(|k| crate::tests::plan::impact_reason_label(*k).to_string())
                    .collect();

                let reason = ImpactReason {
                    changed_file: rel_changed.clone(),
                    path: node_chain,
                    via: via_strings,
                    via_details: reverse_details,
                };

                let entry = selected_map
                    .entry(test_path)
                    .or_insert_with(|| SelectedTest {
                        kind: None,
                        native_scope: Default::default(),
                        test_file: rel_test,
                        confidence: path_conf,
                        targets: Vec::new(),
                        reasons: Vec::new(),
                    });

                if path_conf > entry.confidence {
                    entry.confidence = path_conf;
                }
                if !entry.reasons.contains(&reason) {
                    entry.reasons.push(reason);
                }
            }
        }
    }
    let files = storage_dependents::entry_files(root, &args.entrypoints, &args.entrypoint_symbols);
    storage_dependents::extend(root, graph, test_filter, &mut selected_map, files);
    Ok(finish::finish(
        (root, config),
        &impact_graph,
        &inputs,
        selected_map,
        warnings,
        warnings_seen,
    ))
}
