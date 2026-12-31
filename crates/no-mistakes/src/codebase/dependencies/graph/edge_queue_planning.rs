fn append_project_queue_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    edges: &mut Vec<Edge>,
) {
    let (Some(options), Some(facts)) = (inputs.config_options, facts) else {
        return;
    };
    if !options.plan_project_queues {
        return;
    }
    let (Some(workspace), Some(visible)) = (inputs.workspace, resolver.visible_files()) else {
        return;
    };
    let resolver =
        crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(resolver, workspace, visible);
    let files = inputs
        .graph_files
        .indexable()
        .iter()
        .filter_map(|path| {
            let queue = facts.get_ts_facts(path)?.queue_project.as_ref()?;
            Some((path.clone(), queue.clone()))
        })
        .collect();
    let interner = &inputs.interner;
    no_mistakes_queue_engine::graph_build::planning::visit_jobs(
        inputs.root,
        files,
        &resolver,
        |job, producers, workers| {
            let node = NodeId::queue_job_in(interner, &job.queue_file, &job.job)
                .on_queue(interner, &job.queue_name);
            for file in producers {
                edges.push((
                    NodeId::file_in(interner, file),
                    node.clone(),
                    EdgeKind::QueueEnqueue,
                ));
            }
            for file in workers {
                edges.push((
                    node.clone(),
                    NodeId::file_in(interner, file),
                    EdgeKind::QueueWorker,
                ));
            }
        },
    );
}
