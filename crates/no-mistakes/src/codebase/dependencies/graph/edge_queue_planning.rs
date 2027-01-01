struct ProjectedPlanningEdges {
    edges: Vec<Edge>,
}

fn project_queue_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
) -> ProjectedPlanningEdges {
    let empty = ProjectedPlanningEdges {
        edges: Vec::new(),
    };
    let (Some(options), Some(facts)) = (inputs.config_options, facts) else {
        return empty;
    };
    if !options.plan_project_queues {
        return empty;
    }
    let (Some(workspace), Some(visible)) = (inputs.workspace, resolver.visible_files()) else {
        return empty;
    };
    let resolver =
        crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(resolver, workspace, visible);
    let mut files: HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts> = inputs
        .graph_files
        .indexable()
        .iter()
        .filter_map(|path| {
            let queue = facts.get_ts_facts(path)?.queue_project.as_ref()?;
            Some((path.clone(), queue.clone()))
        })
        .collect();
    for (path, preimage) in &options.queue_diff_facts {
        if let Some(current) = files.get(path) {
            files.insert(path.clone(), preimage_with_live_producers(preimage, current));
        } else {
            files.insert(path.clone(), preimage.clone());
        }
    }
    for path in &options.queue_diff_failures {
        if let Some(current) = files.get_mut(path) {
            make_dispatch_uncertain(current);
        }
    }
    let files = files;
    let interner = &inputs.interner;
    let mut edges = Vec::new();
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
    ProjectedPlanningEdges { edges }
}

fn without_queue_label(node: &NodeId) -> NodeId {
    let mut node = node.clone();
    if let NodeId::QueueJob { queue, .. } = &mut node {
        *queue = None;
    }
    node
}

fn edge_without_queue_labels((from, to, kind): &Edge) -> Edge {
    (
        without_queue_label(from),
        without_queue_label(to),
        kind.clone(),
    )
}

fn has_unlabelled_queue_node(edge: &Edge) -> bool {
    [&edge.0, &edge.1].into_iter().any(|node| {
        matches!(node, NodeId::QueueJob { queue: None, .. })
    })
}

fn collect_queue_edges_for_plan(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    session: &AnalysisSession,
) -> (Vec<Edge>, crate::fx::FxHashSet<Edge>) {
    if !edge_inputs.plan.queues {
        return (Vec::new(), Default::default());
    }
    let mut edges = collect_queue_edges(
        edge_inputs.root,
        resolver,
        edge_inputs.graph_files,
        facts,
        edge_inputs.config_options,
        &edge_inputs.interner,
        &graph_edge_sources(session, edge_inputs),
    );
    let planning = project_queue_edges(edge_inputs, facts, resolver);
    let mut test_plan = crate::fx::FxHashSet::default();
    if !planning.edges.is_empty() {
        let existing: crate::fx::FxHashSet<_> = edges.iter().cloned().collect();
        // Dashboard queue nodes omit the queue label only when that job is
        // globally unambiguous, so an unlabelled configured edge is the same
        // edge as its labelled planning form. Labelled edges stay queue-specific.
        let unlabelled_existing: crate::fx::FxHashSet<_> = existing
            .iter()
            .filter(|edge| has_unlabelled_queue_node(edge))
            .map(edge_without_queue_labels)
            .collect();
        for edge in planning.edges {
            if existing.contains(&edge)
                || unlabelled_existing.contains(&edge_without_queue_labels(&edge))
            {
                continue;
            }
            test_plan.insert(edge.clone());
            edges.push(edge);
        }
    }
    (edges, test_plan)
}
