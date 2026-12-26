pub fn explicit_existing_entry_files(
    args: &TraverseArgs,
    root: &Path,
    cwd: &Path,
) -> Vec<PathBuf> {
    args.files
        .iter()
        .enumerate()
        .filter_map(|(index, raw)| {
            let structured = args
                .file_entrypoints_are_structured
                .get(index)
                .copied()
                .unwrap_or(false);
            let raw_file = if structured {
                raw.clone()
            } else {
                parse_entrypoint(&raw.display().to_string()).0
            };
            let path = if raw_file.is_absolute() {
                raw_file
            } else {
                let from_root = crate::config::resolve(root, &raw_file);
                if from_root.exists() {
                    from_root
                } else {
                    cwd.join(raw_file)
                }
            };
            path.is_file()
                .then(|| crate::codebase::ts_resolver::normalize_path(&path))
        })
        .collect()
}

/// Report the tsconfig problems behind the files this traversal read, whether
/// it built its graph or reused one. A dependency walk reads the files it
/// reached. A dependents walk depends on every importer: one that lost its
/// aliases is missing, not reached. It leaves out only the files that prove
/// that they have no alias to lose. An import-only dependency walk resolves its
/// files itself and never reads the rest of the graph.
fn record_tsconfig_problems(
    shared: &SharedTraversalContext,
    args: &TraverseArgs,
    direction: Direction,
    entrypoints: &[Entrypoint],
    entries: &[graph::NodeEntry],
) {
    let catalog = &shared.tsconfig_catalog;
    let foreign = foreign_runner_configs(shared, args, entrypoints);
    let without_foreign = |ambiguities: &[crate::codebase::ts_resolver::TsConfigDiagnostic]| {
        ambiguities
            .iter()
            .filter(|diagnostic| ordinary_diagnostic_visible(&shared.root, diagnostic, &foreign))
            .cloned()
            .collect::<Vec<_>>()
    };
    match direction {
        Direction::Deps => {
            let read = entrypoints
                .iter()
                .map(|entrypoint| entrypoint.file.as_path())
                .chain(entries.iter().filter_map(|entry| entry.node.as_file()));
            catalog.record_held_configs(read.clone());
            let import_only =
                !args.include_symbols && relationships_are_import_only(&args.relationships);
            let read = catalog.ambiguities(read);
            let graph = if import_only { &read } else { shared.graph_ambiguities() };
            catalog.scope_ambiguities(&without_foreign(graph), &read);
        }
        Direction::Dependents => {
            let importers = shared.graph_files.indexable().iter();
            let split = config_use::split_by_config_use(
                importers.filter(|file| !foreign.contains(*file)).map(PathBuf::as_path),
                shared.facts.as_ref().map(|facts| facts as &dyn graph::TsFactLookup),
                graph::GraphBuildPlan::from_allowed(
                    relationship_filter(&args.relationships).as_ref(),
                )
                .ts_fact_plan(),
                &shared.graph_files,
            );
            catalog.record_held_configs(split.dependent.iter().copied());
            let graph = without_foreign(shared.graph_ambiguities());
            let mut read = graph.clone();
            catalog.drop_scanned_ambiguities(&mut read, split.independent);
            catalog.scope_ambiguities(&graph, &read);
        }
    }
}

/// The runner configs that a separate call for this report leaves out of its
/// graph, because its relationships need no test discovery. Another report of
/// the batch can bring them in.
fn foreign_runner_configs(
    shared: &SharedTraversalContext,
    args: &TraverseArgs,
    entrypoints: &[Entrypoint],
) -> std::collections::HashSet<PathBuf> {
    let allowed = relationship_filter(&args.relationships);
    let mut plan = crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(
        graph::GraphBuildPlan::from_allowed(allowed.as_ref()),
    );
    plan.include_framework_names(args.tests.iter().map(String::as_str));
    let visible = shared.dataset.paths_for(&shared.root);
    let mut configs = plan.excluded_config_paths(&shared.root, &shared.config, &visible);
    for entrypoint in entrypoints {
        configs.remove(&entrypoint.file);
    }
    configs
}

impl SharedTraversalContext {
    /// The ambiguities of every file in the graph, selected once per file set.
    fn graph_ambiguities(&self) -> &[crate::codebase::ts_resolver::TsConfigDiagnostic] {
        self.graph_ambiguities.get_or_init(|| {
            self.tsconfig_catalog
                .ambiguities(self.graph_files.indexable().iter().map(PathBuf::as_path))
        })
    }
}
