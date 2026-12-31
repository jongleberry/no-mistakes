struct CompiledQueueGlobs {
    matchers: Vec<(globset::GlobMatcher, String)>,
}

fn compile_queue_globs(globs: &[String]) -> CompiledQueueGlobs {
    CompiledQueueGlobs {
        matchers: globs
            .iter()
            .filter_map(|glob| {
                globset::Glob::new(glob)
                    .ok()
                    .map(|compiled| (compiled.compile_matcher(), glob.clone()))
            })
            .collect(),
    }
}

fn emit_queue_edges(
    root: &Path,
    facts: &LangFactMap,
    options: &GraphConfigOptions,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let worker_globs = compile_queue_globs(&options.queue_workers);
    let enqueue_globs = compile_queue_globs(&options.queue_enqueues);
    let mut workers: std::collections::HashMap<String, std::collections::BTreeSet<PathBuf>> =
        std::collections::HashMap::new();
    for file in facts.files.values() {
        let Some(cluster) = matching_queue_cluster(root, &file.path, &worker_globs, options) else {
            continue;
        };
        for job in &file.queue_workers {
            workers
                .entry(topic_identity(cluster.as_deref(), job))
                .or_default()
                .insert(file.path.clone());
        }
    }
    for file in facts.files.values() {
        let Some(cluster) = matching_queue_cluster(root, &file.path, &enqueue_globs, options)
        else {
            continue;
        };
        for job in &file.queue_enqueues {
            let identity = topic_identity(cluster.as_deref(), job);
            let node = NodeId::queue_job_in(interner, &file.path, identity.clone());
            edges.push((
                NodeId::file_in(interner, file.path.as_path()),
                node.clone(),
                EdgeKind::QueueEnqueue,
            ));
            if let Some(targets) = workers.get(&identity) {
                for worker in targets {
                    edges.push((
                        node.clone(),
                        NodeId::file_in(interner, worker),
                        EdgeKind::QueueWorker,
                    ));
                }
            }
        }
    }
}

fn matching_queue_cluster(
    root: &Path,
    path: &Path,
    compiled: &CompiledQueueGlobs,
    options: &GraphConfigOptions,
) -> Option<Option<String>> {
    if compiled.matchers.is_empty() {
        return None;
    }
    let rel = path.strip_prefix(root).unwrap_or(path);
    compiled.matchers.iter().find_map(|(matcher, glob)| {
        matcher
            .is_match(rel)
            .then(|| match options.queue_glob_clusters.get(glob) {
                Some(cluster) => cluster.clone(),
                None => options.queue_cluster.clone(),
            })
    })
}

fn emit_kafka_edges(
    root: &Path,
    all_files: &[PathBuf],
    options: &GraphConfigOptions,
    sources: &crate::codebase::ts_source::SourceStore,
    ts_facts: Option<&dyn TsFactLookup>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let enqueue_globs = compile_queue_globs(&options.queue_enqueues);
    let worker_globs = compile_queue_globs(&options.queue_workers);
    let mut produces = Vec::new();
    let mut possible_produces = Vec::new();
    let mut consumes = Vec::new();
    let mut packages = crate::codebase::lang_frontends::GoPackages::new(all_files);
    for path in all_files {
        let enqueue = matching_queue_cluster(root, path, &enqueue_globs, options);
        let worker = matching_queue_cluster(root, path, &worker_globs, options);
        if enqueue.is_none() && worker.is_none() {
            continue;
        }
        let (prod, maybe_prod, cons, maybe_cons) =
            if matches!(KafkaFile::from_path(path), KafkaFile::TypeScript) {
                let owned;
                let kafka = match ts_facts
                    .and_then(|lookup| lookup.get_ts_facts(path))
                    .and_then(|file| file.kafka_ts.as_ref())
                {
                    Some(prepared) => prepared,
                    None => {
                        let Some(scanned) = scan_kafka_ts_fallback(path, sources) else {
                            continue;
                        };
                        owned = scanned;
                        &owned
                    }
                };
                (
                    kafka.produces.clone(),
                    kafka
                        .unanalyzable
                        .iter()
                        .map(|(_, t, _)| t.clone())
                        .collect(),
                    kafka.consumes.clone(),
                    kafka
                        .unanalyzable_consumes
                        .iter()
                        .map(|(_, t)| t.clone())
                        .collect(),
                )
            } else {
                let Some(scan) = scan_kafka_file(path, sources, &mut packages) else {
                    continue;
                };
                (scan.produces, Vec::new(), scan.consumes, Vec::new())
            };
        if let Some(cluster) = enqueue {
            produces.push((path.clone(), prod, cluster.clone()));
            if !maybe_prod.is_empty() {
                possible_produces.push((path.clone(), maybe_prod, cluster));
            }
        }
        if let Some(cluster) = worker {
            let all_cons: Vec<String> = cons.into_iter().chain(maybe_cons).collect();
            consumes.push((path.clone(), all_cons, cluster));
        }
    }
    let mut workers: std::collections::HashMap<String, std::collections::BTreeSet<PathBuf>> =
        std::collections::HashMap::new();
    for (path, topics, cluster) in &consumes {
        for topic in topics {
            workers
                .entry(topic_identity(cluster.as_deref(), topic))
                .or_default()
                .insert(path.clone());
        }
    }
    for (path, topics, cluster) in produces {
        for topic in topics {
            let identity = topic_identity(cluster.as_deref(), &topic);
            push_kafka_edge(edges, interner, &path, identity, &workers);
        }
    }
    for (path, topics, cluster) in possible_produces {
        for topic in topics {
            let identity = topic_identity(cluster.as_deref(), &topic);
            if workers.contains_key(&identity) {
                push_kafka_edge(edges, interner, &path, identity, &workers);
            }
        }
    }
}

fn push_kafka_edge(
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    path: &Path,
    identity: String,
    workers: &std::collections::HashMap<String, std::collections::BTreeSet<PathBuf>>,
) {
    let node = NodeId::queue_job_in(interner, path, identity.clone());
    edges.push((NodeId::file_in(interner, path), node.clone(), EdgeKind::QueueEnqueue));
    for worker in workers.get(&identity).into_iter().flatten() {
        edges.push((node.clone(), NodeId::file_in(interner, worker), EdgeKind::QueueWorker));
    }
}
