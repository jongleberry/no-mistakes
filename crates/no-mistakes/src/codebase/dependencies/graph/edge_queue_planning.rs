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
    if !options.plan_project_queues {
        return (edges, Default::default());
    }
    let (Some(workspace), Some(visible)) = (inputs.workspace, resolver.visible_files()) else {
        return (edges, Default::default());
    };
    let resolver =
        crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(resolver, workspace, visible);
    let files: HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts> = inputs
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
    let removed = if options.queue_diff_facts.is_empty() && options.queue_diff_failures.is_empty() {
        None
    } else {
        let mut before = files.clone();
        for (path, facts) in &options.queue_diff_facts {
            before.insert(path.clone(), facts.clone());
        }
        // Only widen live dispatch when no preimage was recovered. A partial
        // parse can still identify specific jobs and their producers.
        for path in &options.queue_diff_failures {
            if options.queue_diff_facts.contains_key(path) {
                continue;
            }
            if let Some(current) = before.get_mut(path) {
                make_dispatch_uncertain(current);
            }
        }
        Some(before)
    };
    // Insert the baseline first. Exact identity includes the queue label,
    // so a dashboard node never splits a planning job from its producers.
    let mut seen: crate::fx::FxHashSet<_> = edges.iter().cloned().collect();
    let mut plan_only = crate::fx::FxHashSet::default();
    let interner = &inputs.interner;
    let mut project = |files, only_for_tests: bool| {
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
            &resolver,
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
    project(files, !options.project_queues_configured);
    if let Some(before) = removed {
        project(before, true);
    }
    (edges, plan_only)
}
