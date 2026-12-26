type ResourceEdgeBatch = (
    (Vec<Edge>, ResourceEdgeDetails, Vec<ResourceGraphDiagnostic>),
    FxHashSet<(FileNode, FileNode)>,
);

fn collect_resource_edges_for_plan(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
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
        &module_urls,
    );
    if edge_inputs.plan.tests {
        let ((edges, _, _), _) = &mut batch;
        edges.extend(snapshot_owner_edges(edge_inputs));
    }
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
        let Some(directory) = snapshot.parent() else {
            continue;
        };
        if directory
            .file_name()
            .is_none_or(|name| name != "__snapshots__")
            || snapshot.extension().is_none_or(|ext| ext != "snap")
        {
            continue;
        }
        let Some(owner) = directory
            .parent()
            .zip(snapshot.file_stem())
            .map(|(parent, stem)| parent.join(stem))
        else {
            continue;
        };
        if owner
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| crate::codebase::ts_source::TS_JS_EXTENSIONS.contains(&ext))
            && files
                .indexable()
                .binary_search_by(|file| crate::codebase::ts_source::cmp_os_str_paths(file, &owner))
                .is_ok()
            && filter.is_snapshot_owner(inputs.root, &owner)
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
