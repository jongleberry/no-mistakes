/// A typed relationship produced by the dashboard queue semantics.
///
/// This stays separate from `queue::RelationshipEdge`: dashboard analysis only
/// exposes jobs that have both an enqueue site and a matching worker, whereas
/// project queue analysis reports its own broader producer/worker model.
#[derive(Clone, Debug, Eq, PartialEq)]
struct DashboardQueueRelationship {
    from: NodeId,
    to: NodeId,
    kind: EdgeKind,
}

impl DashboardQueueRelationship {
    fn new(from: NodeId, to: NodeId, kind: EdgeKind) -> Self {
        Self { from, to, kind }
    }

    fn into_edge(self) -> Edge {
        (self.from, self.to, self.kind)
    }
}

fn collect_dashboard_queue_relationships(
    root: &Path,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    facts: Option<&dyn TsFactLookup>,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
) -> Vec<DashboardQueueRelationship> {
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
    let mut defs = QueueDefs::default();
    for path in files {
        let rel = path
            .strip_prefix(root)
            .expect("queue files are rooted under the graph root");
        if !gs.is_match(rel) {
            continue;
        }
        if let Some(file_facts) = facts.and_then(|facts| facts.get_ts_facts(path)) {
            defs.add(path, file_facts);
        }
    }

    if defs.by_name.is_empty() {
        return Vec::new();
    }

    // Phase 2: For each file, extract queue usage. Collect:
    //   - EnqueueSites: (source_file, queue_def_file, queue_name, job_name)
    //   - WorkerSites: (worker_file, queue_def_file, queue_name, processor_file, job_names)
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
                if defs.by_file.contains_key(resolved) {
                    binding_to_queue_def.insert(local_binding.clone(), resolved.to_path_buf());
                }
            }
        }

        // Enqueue sites.
        for call in &usage.enqueue_calls {
            let (Some(queue_def), Some(job)) =
                (binding_to_queue_def.get(&call.binding), &call.job)
            else {
                continue;
            };
            let exported = usage
                .imported_names
                .iter()
                .find(|(local, _)| local == &call.binding)
                .map(|(_, exported)| exported.as_str());
            for queue in defs.imported(queue_def, exported) {
                let queue = queue.to_string();
                enqueue_sites.push((path.clone(), queue_def.clone(), queue, job.clone()));
            }
        }

        // Worker registrations.
        for worker in &usage.worker_declarations {
            let Some((queue, queue_def)) = worker
                .queue_name
                .as_ref()
                .and_then(|name| defs.by_name.get_key_value(name))
            else {
                continue;
            };
            let processors_files = worker
                .processors_specifiers
                .iter()
                .filter_map(|spec| resolver.resolve(spec, path))
                .filter_map(|resolved| graph_files.visible_path(&resolved).map(Path::to_path_buf));

            for processors_file in processors_files {
                let job_names = processor_job_names
                    .entry(processors_file.clone())
                    .or_insert_with(|| {
                        extract_processor_job_names(&processors_file, facts).unwrap_or_default()
                    });
                if !job_names.is_empty() {
                    let job_names = job_names.clone();
                    worker_sites.push((
                        path.clone(),
                        queue_def.clone(),
                        queue.clone(),
                        processors_file,
                        job_names,
                    ));
                }
            }
        }
    }

    // Phase 3: match them.
    matched_queue_relationships(&enqueue_sites, &worker_sites, interner)
}

fn collect_queue_edges(
    root: &Path,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    facts: Option<&dyn TsFactLookup>,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
) -> Vec<Edge> {
    collect_dashboard_queue_relationships(
        root,
        resolver,
        graph_files,
        facts,
        config_options,
        interner,
    )
    .into_iter()
    .map(DashboardQueueRelationship::into_edge)
    .collect()
}
