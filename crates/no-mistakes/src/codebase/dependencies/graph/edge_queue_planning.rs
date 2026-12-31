fn project_queue_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
) -> Vec<Edge> {
    let (Some(options), Some(facts)) = (inputs.config_options, facts) else {
        return Vec::new();
    };
    if !options.plan_project_queues {
        return Vec::new();
    }
    let (Some(workspace), Some(visible)) = (inputs.workspace, resolver.visible_files()) else {
        return Vec::new();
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
        match files.entry(path.clone()) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                merge_removed_workers(entry.get_mut(), preimage);
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(preimage.clone());
            }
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
    edges
}

fn merge_removed_workers(
    facts: &mut no_mistakes_queue_engine::extract::FileFacts,
    preimage: &no_mistakes_queue_engine::extract::FileFacts,
) {
    for removed in &preimage.workers {
        let Some(current) = facts
            .workers
            .iter_mut()
            .find(|worker| same_worker_registration(worker, removed))
        else {
            facts.workers.push(removed.clone());
            continue;
        };
        for job in &removed.jobs {
            if !current.jobs.contains(job) {
                current.jobs.push(job.clone());
            }
        }
        for job in &removed.job_imports {
            if !current.job_imports.contains(job) {
                current.job_imports.push(job.clone());
            }
        }
        current.dynamic_dispatch |= removed.dynamic_dispatch;
        current.wildcard |= removed.wildcard;
    }
    facts.workers.sort_by_key(|worker| worker.line);
}

fn same_worker_registration(
    left: &no_mistakes_queue_engine::extract_model::WorkerSite,
    right: &no_mistakes_queue_engine::extract_model::WorkerSite,
) -> bool {
    left.line == right.line
        && match (&left.queue_name, &right.queue_name) {
            (Some(left), Some(right)) => left == right,
            (None, None) => left.queue_name_import == right.queue_name_import,
            _ => false,
        }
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
    if !planning.is_empty() {
        let existing: crate::fx::FxHashSet<_> = edges.iter().cloned().collect();
        test_plan.extend(
            planning
                .iter()
                .filter(|edge| !existing.contains(*edge))
                .cloned(),
        );
        edges.extend(planning);
    }
    (edges, test_plan)
}
