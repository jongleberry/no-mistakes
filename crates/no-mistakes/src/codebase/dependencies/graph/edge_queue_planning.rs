fn collect_queue_edges_for_plan(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    session: &AnalysisSession,
) -> (Vec<Edge>, crate::fx::FxHashSet<Edge>) {
    if !inputs.plan.queues {
        return (Vec::new(), Default::default());
    }
    let mut edges = collect_queue_edges(
        inputs.root,
        resolver,
        inputs.graph_files,
        facts,
        inputs.config_options,
        &inputs.interner,
        &graph_edge_sources(session, inputs),
    );
    let (Some(options), Some(facts)) = (inputs.config_options, facts) else {
        return (edges, Default::default());
    };
    if !options.plan_project_queues && !options.project_queues_configured {
        return (edges, Default::default());
    }
    let (Some(workspace), Some(visible)) = (inputs.workspace, resolver.visible_files()) else {
        return (edges, Default::default());
    };
    use crate::codebase::ts_resolver::WorkspaceFallbackResolver;
    let live = WorkspaceFallbackResolver::new(resolver, workspace, visible);
    let files: QueuePlanFiles = inputs
        .graph_files
        .indexable()
        .iter()
        .filter_map(|path| {
            let queue = facts.get_ts_facts(path)?.queue_project.as_ref()?;
            Some((path.clone(), queue.clone()))
        })
        .collect();
    // Resolve each side as a whole. Mixing sites from different versions
    // would interpret them against the wrong imports and worker indices.
    let preimages = build_removed_queue_projections(&files, options);
    // Insert the baseline first. Exact identity includes the queue label,
    // so a dashboard node never splits a planning job from its producers.
    let mut seen: crate::fx::FxHashSet<_> = edges.iter().cloned().collect();
    let mut plan_only = crate::fx::FxHashSet::default();
    let interner = &inputs.interner;
    let scope = |side, path: &Path| options.queue_file_scope.contains_path(side, inputs.root, path);
    let mut project = |files, only_for_tests: bool, resolver: &WorkspaceFallbackResolver| {
        let mut insert = |edge: Edge| {
            if seen.insert(edge.clone()) {
                if only_for_tests {
                    plan_only.insert(edge.clone());
                }
                edges.push(edge);
            }
        };
        no_mistakes_queue_engine::graph_build::planning::visit_jobs(
            inputs.root,
            files,
            resolver,
            (!options.plan_project_queues).then_some(&scope),
            |job, producers, workers, glide_backed| {
                if options.plan_project_queue_library
                    == Some(no_mistakes_queue_engine::extract_model::QueueLibrary::GlideMq)
                    && !glide_backed
                {
                    return;
                }
                let node = NodeId::queue_job_in(interner, &job.queue_file, &job.job)
                    .on_queue(interner, &job.queue_name);
                for file in producers {
                    insert((
                        NodeId::file_in(interner, file),
                        node.clone(),
                        EdgeKind::QueueEnqueue,
                    ));
                }
                for file in workers {
                    insert((
                        node.clone(),
                        NodeId::file_in(interner, file),
                        EdgeKind::QueueWorker,
                    ));
                }
            },
        );
    };
    project(files, !options.project_queues_configured, &live);
    if let Some(before) = preimages {
        let recovered = WorkspaceFallbackResolver::new(resolver, workspace, visible)
            .with_preimages(&before.aliases);
        project(before.recovered, true, &recovered);
        if let Some(widened) = before.widened {
            project(widened, true, &live);
        }
    }
    (edges, plan_only)
}
