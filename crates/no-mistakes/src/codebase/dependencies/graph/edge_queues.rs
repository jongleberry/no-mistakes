include!("edge_queue_definitions.rs");
include!("edge_queue_matching.rs");
include!("edge_queue_planning.rs");
include!("edge_queue_planning_preimage.rs");

fn collect_dashboard_queue_relationships(
    root: &Path,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    facts: Option<&dyn TsFactLookup>,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
    sources: &SourceStore,
) -> Vec<DashboardQueueRelationship> {
    use crate::queue::file_scope::QueueSide;
    use globset::GlobBuilder;

    let Some(config_options) = config_options else {
        return Vec::new();
    };
    let opts = &config_options.queue;
    let files = graph_files.indexable();

    if opts.queue_pattern.is_empty() || opts.factory_specifier.is_empty() {
        return Vec::new();
    }

    let glob = match GlobBuilder::new(&opts.queue_pattern)
        .literal_separator(false)
        .build()
    {
        Ok(g) => g,
        Err(_) => return Vec::new(),
    };
    let mut gb = globset::GlobSetBuilder::new();
    gb.add(glob);
    let gs = gb
        .build()
        .expect("globset with one validated queue pattern should build");

    // Phase 1: Find queue-def files and their queue names.
    let definitions = QueueDefinitions::collect(root, files, facts, &gs);
    if definitions.files_by_name.is_empty() {
        return Vec::new();
    }

    // Phase 2: the jobs that each file adds, and the jobs that its workers handle.
    let mut enqueue_sites: Vec<EnqueueSite> = Vec::new();
    let mut worker_sites: Vec<WorkerSite> = Vec::new();
    let mut processor_job_names: HashMap<PathBuf, Vec<String>> = HashMap::new();

    for path in files {
        let Some(usage) = facts
            .and_then(|facts| facts.get_ts_facts(path))
            .and_then(|file_facts| file_facts.queue_usage.as_ref())
        else {
            continue;
        };

        // Resolve which imports come from queue-def files.
        // Build: local_binding → queue_def_file
        let mut binding_to_queue_def: HashMap<String, PathBuf> = HashMap::new();
        for (local_binding, import_spec) in &usage.imports {
            if let Some(resolved) = resolver
                .resolve(import_spec, path)
                .and_then(|resolved| graph_files.visible_path(&resolved))
            {
                if definitions.by_file.contains_key(resolved) {
                    binding_to_queue_def.insert(local_binding.clone(), resolved.to_path_buf());
                }
            }
        }

        // Enqueue sites.
        for call in usage.enqueue_calls.iter().filter(|call| !call.receiver_hidden) {
            let (Some(queue_def), Some(job)) =
                (binding_to_queue_def.get(&call.binding), &call.job)
            else {
                continue;
            };
            let mut names = usage.imported_names.iter();
            let exported = names
                .find(|(local, _)| *local == call.binding)
                .map(|(_, exported)| exported.as_str());
            for queue in definitions.imported(queue_def, exported) {
                enqueue_sites.push(EnqueueSite {
                    file: path.clone(),
                    queue: (queue_def.clone(), queue.to_string()),
                    job: job.clone(),
                });
            }
        }

        // Worker registrations.
        for worker in &usage.worker_declarations {
            let Some(queue) = worker.queue_name.as_deref() else {
                continue;
            };
            let Some(queue_defs) = definitions.files_by_name.get(queue) else {
                continue;
            };
            for specifier in &worker.processors_specifiers {
                let Some(processors_file) = resolver
                    .resolve(specifier, path)
                    .and_then(|resolved| graph_files.visible_path(&resolved))
                    .map(Path::to_path_buf)
                else {
                    continue;
                };

                let job_names = processor_job_names
                    .entry(processors_file.clone())
                    .or_insert_with(|| {
                        extract_processor_job_names(&processors_file, facts, sources)
                            .unwrap_or_default()
                    });
                if job_names.is_empty() {
                    continue;
                }
                for queue_def in queue_defs {
                    worker_sites.push(WorkerSite {
                        file: path.clone(),
                        queue: (queue_def.to_path_buf(), queue.to_string()),
                        processors: processors_file.clone(),
                        jobs: job_names.clone(),
                    });
                }
            }
        }
    }

    let scope = &config_options.queue_file_scope;
    enqueue_sites.retain(|site| scope.contains_path(QueueSide::Enqueues, root, &site.file));
    worker_sites.retain(|site| scope.contains_path(QueueSide::Workers, root, &site.file));

    matched_queue_relationships(&enqueue_sites, &worker_sites, interner)
}

fn collect_queue_edges(
    root: &Path,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    facts: Option<&dyn TsFactLookup>,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
    sources: &SourceStore,
) -> Vec<Edge> {
    collect_dashboard_queue_relationships(
        root,
        resolver,
        graph_files,
        facts,
        config_options,
        interner,
        sources,
    )
    .into_iter()
    .map(DashboardQueueRelationship::into_edge)
    .collect()
}
