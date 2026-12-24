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
        let conditions = resolver.custom_conditions(importer);
        crate::codebase::ts_resolver::ImportResolver::new(glob_tsconfig(edge_inputs, importer))
            .module_url_candidates(call, importer, workspace, conditions)
    };
    Ok(Some(collect_timed_resource_edges(
        edge_inputs.root,
        edge_inputs.graph_files.indexable(),
        facts,
        edge_inputs.graph_files.resource_candidates(),
        &edge_inputs.interner,
        edge_inputs.plan.vitest_barrel_runtime,
        &module_urls,
    )))
}

fn merge_resource_edge_details(into: &mut ResourceEdgeDetails, source: ResourceEdgeDetails) {
    for (edge, mut sites) in source {
        let entry = into.entry(edge).or_default();
        entry.append(&mut sites);
        entry.sort();
        entry.dedup();
    }
}
