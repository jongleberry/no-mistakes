type ResourceEdgeBatch = (
    (Vec<Edge>, ResourceEdgeDetails, Vec<ResourceGraphDiagnostic>),
    FxHashSet<(FileNode, FileNode)>,
);

fn collect_resource_edges_for_plan(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Result<Option<ResourceEdgeBatch>> {
    if !edge_inputs.plan.resources {
        return Ok(None);
    }
    let Some(facts) = facts else {
        anyhow::bail!("TS resource facts are required when resource edges are requested");
    };
    let no_workspace = Default::default();
    let workspace = edge_inputs.workspace.unwrap_or(&no_workspace);
    let module_urls = |importer: &Path, call: &ResourceCall| {
        module_url_candidates(call, importer, resolver, workspace)
    };
    let mut batch = collect_timed_resource_edges(
        edge_inputs.root,
        edge_inputs.graph_files.indexable(),
        facts,
        edge_inputs.graph_files.resource_candidates(),
        &edge_inputs.interner,
        edge_inputs.plan.vitest_barrel_runtime,
        ResourceResolvers {
            links: edge_inputs.graph_files.linked_inputs.as_deref(),
            module_urls: &module_urls,
            session,
        },
    );
    let ((edges, _, _), _) = &mut batch;
    edges.extend(snapshot_owner_edges(edge_inputs));
    Ok(Some(batch))
}

/// A conventional external snapshot is named after the full sibling test
/// filename. The resource inventory includes deleted paths as well.
fn snapshot_owner_edges(inputs: &GraphEdgeBuildInputs<'_>) -> Vec<Edge> {
    let files = inputs.graph_files;
    let fallback = crate::codebase::test_filter::TestFileFilter::fallback_only();
    let filter = inputs
        .config_options
        .and_then(|config| config.test_filter.as_ref())
        .unwrap_or(&fallback);
    let mut edges = Vec::new();
    for snapshot in files.resource_candidates() {
        let Some((owner, kind)) =
            crate::codebase::testing_analysis::snapshot_files::snapshot_owner_candidate(
                inputs.root,
                snapshot,
            )
        else {
            continue;
        };
        if files
            .indexable()
            .binary_search_by(|file| crate::codebase::ts_source::cmp_os_str_paths(file, &owner))
            .is_ok()
            && filter.is_snapshot_owner_for(inputs.root, &owner, kind)
        {
            edges.push((
                NodeId::file_in(&inputs.interner, &owner),
                NodeId::file_in(&inputs.interner, snapshot),
                EdgeKind::Resource,
            ));
        }
    }
    edges
}

fn merge_resource_edge_details(into: &mut ResourceEdgeDetails, source: ResourceEdgeDetails) {
    for (edge, mut sites) in source {
        let entry = into.entry(edge).or_default();
        entry.append(&mut sites);
        entry.sort();
        entry.dedup();
    }
}

/// Keep alternate exports out of confirmed resource sites, and apply the
/// same inventory and symlink checks to the paths a plan might follow.
fn append_possible_module_urls(
    inputs: &GraphEdgeBuildInputs<'_>,
    parsed: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    pass: &mut ImportPass,
) {
    if !inputs.plan.resources {
        return;
    }
    let candidates = inputs.graph_files.resource_candidates();
    let matches: Vec<_> = parsed
        .par_iter()
        .filter_map(|(path, facts, _)| {
            let paths: Vec<_> = facts
                .resource_calls
                .iter()
                .flat_map(|call| {
                    crate::codebase::ts_resolver::possible_module_url_paths(
                        call, path, resolver, workspace,
                    )
                })
                .flat_map(|place| emitted_targets(&place, candidates))
                .collect();
            if paths.is_empty() {
                return None;
            }
            Some((*path, safe_resource_candidates(inputs.root, &paths)))
        })
        .collect();
    for (reader, files) in matches {
        let extras = pass
            .targets
            .entry(inputs.interner.intern_path(reader))
            .or_default()
            .extras_mut();
        for file in files {
            extras.possible_edges.push((
                NodeId::file_in(&inputs.interner, reader),
                NodeId::file_in(&inputs.interner, &file),
                EdgeKind::Resource,
            ));
        }
    }
}
