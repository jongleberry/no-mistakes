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
