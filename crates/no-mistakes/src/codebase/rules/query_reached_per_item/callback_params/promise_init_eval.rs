fn test_filter_for(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    session: Option<&AnalysisSession>,
) -> Arc<TestFileFilter> {
    if let Some(session) = session {
        session.test_file_filter_with_visible(root, config, Some(facts.graph_file_universe()))
    } else {
        Arc::new(TestFileFilter::from_visible(
            root,
            config,
            facts.graph_file_universe(),
        ))
    }
}

fn collect_ancestors(
    writers: &FxHashSet<PathBuf>,
    reverse: &FxHashMap<PathBuf, Vec<PathBuf>>,
) -> BTreeSet<PathBuf> {
    let mut ancestors = BTreeSet::new();
    let mut queue: VecDeque<PathBuf> = writers.iter().cloned().collect();
    for writer in writers {
        ancestors.insert(writer.clone());
    }
    while let Some(node) = queue.pop_front() {
        if let Some(parents) = reverse.get(&node) {
            for parent in parents {
                if ancestors.insert(parent.clone()) {
                    queue.push_back(parent.clone());
                }
            }
        }
    }
    ancestors
}

fn eval_module(
    file: &Path,
    edges: &FxHashMap<PathBuf, FileInitEdges>,
    writers: &FxHashSet<PathBuf>,
    visited: &mut FxHashSet<PathBuf>,
    override_active: &mut bool,
    loaded: &mut FxHashSet<PathBuf>,
    override_at: &mut FxHashMap<PathBuf, u32>,
) {
    if !visited.insert(file.to_path_buf()) {
        return;
    }
    loaded.insert(file.to_path_buf());
    let Some(info) = edges.get(file) else {
        return;
    };
    for dep in &info.static_imports {
        eval_module(
            dep,
            edges,
            writers,
            visited,
            override_active,
            loaded,
            override_at,
        );
    }
    if *override_active || writers.contains(file) {
        *override_active = true;
        override_at.entry(file.to_path_buf()).or_insert(0);
    }
    for (dep, end_offset) in &info.runtime_loads {
        eval_module(
            dep,
            edges,
            writers,
            visited,
            override_active,
            loaded,
            override_at,
        );
        if *override_active {
            override_at.entry(file.to_path_buf()).or_insert(*end_offset);
        }
    }
}
