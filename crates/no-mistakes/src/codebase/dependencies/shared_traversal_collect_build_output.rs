fn build_output_skip_diagnostics(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    roots: &[NodeId],
    entries: &[graph::NodeEntry],
) -> Option<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    if !graph::GraphBuildPlan::from_allowed(allowed).imports {
        return None;
    }
    let unscanned = matches!(direction, Direction::Dependents)
        && roots
            .iter()
            .filter_map(NodeId::as_file)
            .any(|path| crate::codebase::ts_source::build_output_source(&shared.root, path))
        && shared.graph_files.unscanned_build_output();
    if !unscanned && shared.graph_files.withheld_build_output_mask() == 0 {
        return None;
    }
    let workspace = shared.dataset.workspace();
    let probe = graph::OmittedBuildOutputProbe {
        tsconfig: &shared.tsconfig,
        tsconfig_catalog: Some(&shared.tsconfig_catalog),
        workspace: &workspace,
        import_resolution_cache: Some(&shared.import_resolution_cache),
        session: &shared.session,
    };
    let with_facts =
        |path: &Path, visit: &mut dyn FnMut(&crate::codebase::ts_source::facts::TsFileFacts)| {
            if let Some(facts) = shared.facts.as_ref().and_then(|facts| facts.get(path)) {
                visit(facts);
            } else if let Some(entry) = shared.live_lazy_facts.get(path) {
                visit(entry.value());
            }
        };
    let count = match direction {
        Direction::Dependents => shared.graph_files.cached_omitted_build_output_count(|| {
            shared.graph_files.count_omitted_build_output_imports(
                shared
                    .graph_files
                    .build_output_importers()
                    .iter()
                    .map(PathBuf::as_path),
                &probe,
                with_facts,
            )
        }),
        Direction::Deps => {
            if args.depth == Some(0) {
                return None;
            }
            let expanded = roots.iter().filter_map(NodeId::as_file).chain(
                entries
                    .iter()
                    .filter(|entry| args.depth.is_none_or(|max| entry.depth < max))
                    .filter_map(|entry| entry.node.as_file()),
            );
            shared
                .graph_files
                .count_omitted_build_output_imports(expanded, &probe, with_facts)
        }
    };
    let detail = if count > 0 {
        graph::build_output_imports_skipped_message(count)
    } else if unscanned {
        crate::codebase::ts_source::UNSCANNED_BUILD_READERS.into()
    } else {
        return None;
    };
    Some(crate::codebase::ts_resolver::TsConfigDiagnostic {
        kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::BuildOutputImportsSkipped,
        config: None,
        file: None,
        line: None,
        detail,
        candidates: Vec::new(),
    })
}

fn checkout_diagnostic(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    roots: &[NodeId],
) -> Option<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    let plan = graph::GraphBuildPlan::from_allowed(allowed);
    let source_imports = plan.imports || plan.workspace || plan.route_imports;
    if !matches!(direction, Direction::Dependents) || args.depth == Some(0) {
        return None;
    }
    let inventory = shared.dataset.sources_for(&shared.root);
    let inventory = inventory.inventory();
    let queries = |ext: &str| {
        plan.language_frontends
            && roots
                .iter()
                .filter_map(NodeId::as_file)
                .any(|path| path.extension().is_some_and(|value| value == ext))
    };
    let mut missing = inventory.omitted_package_sources(
        &shared.root,
        &shared.config,
        queries("py"),
        queries("rs"),
    );
    if roots.iter().any(|root| {
        if let Some(path) = root.as_file() {
            return (source_imports && extract::is_indexable(path))
                || ((plan.assets || plan.imports)
                    && crate::codebase::ts_resolver::has_explicit_non_source_extension(path));
        }
        source_imports && matches!(root, NodeId::Module(_))
    }) {
        missing.extend(
            inventory.omitted_sources(&shared.root, &shared.config.filesystem.skip_directories),
        );
    }
    if missing.is_empty() {
        return None;
    }
    // A filtered-out intermediary can still connect a transitive reader.
    // At depth one, only files the output admits could change the answer.
    let count = if args.depth == Some(1) && (!args.filters.is_empty() || !args.tests.is_empty()) {
        direct_missing_readers(args, shared, &missing)?
    } else {
        missing.len()
    };
    (count > 0).then(|| TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::IncompleteCheckout,
        config: None,
        file: None,
        line: None,
        detail: crate::codebase::ts_source::checkout_warning(count),
        candidates: Vec::new(),
    })
}

fn direct_missing_readers(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    missing: &[PathBuf],
) -> Option<usize> {
    use crate::codebase::test_discovery::{omitted_test_matches, TestRunner};
    let paths = graph::build_filter(&args.filters).ok()?;
    let runners: Vec<_> = args
        .tests
        .iter()
        .filter_map(|name| TestRunner::from_name(name))
        .collect();
    // An absent config can select tests with arbitrary names. Count the
    // config itself once, without guessing its includes or changing discovery.
    let configs = crate::codebase::test_discovery::omitted_runner_configs(
        &shared.root,
        &shared.config,
        &runners,
        missing,
    );
    let projects = shared
        .prepared_test_projects
        .as_ref()
        .filter(|_| !runners.is_empty())
        .map(|prepared| prepared.project_filters())
        .unwrap_or_default();
    // --filter and --test form a union. The visible traversal's literal
    // test paths cannot name a test omitted from this checkout.
    Some(
        missing
            .iter()
            .filter(|path| {
                if configs.contains(*path)
                    || paths.as_ref().is_some_and(|spec| {
                        spec.matches_path(path.strip_prefix(&shared.root).unwrap_or(path))
                    })
                {
                    return true;
                }
                let rel = crate::codebase::ts_source::relative_slash_path(&shared.root, path);
                runners
                    .iter()
                    .any(|runner| omitted_test_matches(&projects, Some(*runner), &rel))
            })
            .count(),
    )
}
