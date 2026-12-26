use crate::tests::configured_plan_candidates::traverse_playwright_spec;

pub(crate) fn trace_entrypoints(
    entrypoints: &[String],
    entrypoint_symbols: &[Option<String>],
    graph: &DepGraph,
    test_filter: &TestFileFilter,
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    include_symbols: bool,
) -> Result<()> {
    for (index, raw) in entrypoints.iter().enumerate() {
        let (raw_file, symbol) = crate::tests::entrypoint_diagnostics::parse(
            raw,
            entrypoint_symbols.get(index).and_then(Option::as_ref),
        );
        if symbol.is_some() && !include_symbols {
            anyhow::bail!(
                "Entrypoint `{raw}` uses `#symbol`; pass --symbols to enable symbol traversal."
            );
        }
        let file = no_mistakes::config::resolve(root, &raw_file);
        let normalized = no_mistakes::codebase::ts_resolver::normalize_path(&file);
        let display_start_node = symbol.as_ref().filter(|_| include_symbols).map_or_else(
            || NodeId::file(normalized.clone()),
            |symbol| NodeId::symbol(normalized.clone(), symbol.clone()),
        );
        let start_nodes = symbol_aware_start_nodes(graph, &normalized, symbol.as_ref(), include_symbols);
        let rel_changed = symbol
            .as_ref()
            .filter(|_| include_symbols)
            .map_or_else(|| relative_path(root, &normalized), |symbol| {
                format!("{}#{}", relative_path(root, &normalized), symbol)
            });

        if symbol.is_none() {
            crate::tests::storage_candidates::select_storage(
                root, graph, test_filter, &normalized, selected_map,
            );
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
            let reason = ImpactReason {
                changed_file: rel_changed.clone(),
                path: vec![slash_node_name(&display_start_node, root)],
                via: vec!["self".to_string()],
                via_details: Vec::new(),
            };
            if !entry.reasons.contains(&reason) {
                entry.reasons.push(reason);
            }
            if !test_filter.trace_test_consumers(root, &normalized)
                && (symbol.is_some()
                    || !traverse_playwright_spec(graph, test_filter, &normalized, &rel_changed))
            {
                continue;
            }
        }

        for start_node in start_nodes {
            let (reachable_tests, path_parents) =
                bfs_path_find(graph, &start_node, test_filter, root);
            crate::tests::setup_candidates::Trace::from_node(&start_node, &path_parents, &rel_changed)
                .merge(root, graph, test_filter, selected_map);

            for (test_node, edge_path) in reachable_tests {
                let test_path = match &test_node {
                    NodeId::File(p) => p.to_path_buf(),
                    _ => continue,
                };
                let rel_test = relative_path(root, &test_path);
                let path_conf = path_confidence(&edge_path);
                let mut node_chain = Vec::new();
                let mut curr = test_node;
                node_chain.push(slash_node_name(&curr, root));
                while let Some((parent, _)) = path_parents.get(&curr) {
                    node_chain.push(slash_node_name(parent, root));
                    curr = parent.clone();
                }
                node_chain.reverse();
                let via_strings: Vec<String> = edge_path
                    .iter()
                    .map(|k| impact_reason_label(*k).to_string())
                    .collect();
                let reason = ImpactReason {
                    changed_file: rel_changed.clone(),
                    path: node_chain,
                    via: via_strings,
                    via_details: via_details_from_edges(&edge_path),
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
    Ok(())
}

fn global_config_fallback(args: &PlanArgs) -> bool {
    args.global_config_fallback.unwrap_or(false)
}

fn next_project_root(path: &Path) -> bool {
    path.join("app").is_dir()
        || path.join("pages").is_dir()
        || path.join("src").join("app").is_dir()
        || path.join("src").join("pages").is_dir()
}
