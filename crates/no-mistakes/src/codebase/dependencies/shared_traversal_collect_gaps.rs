/// The source that the Go and Rust edges of this report could not be read from.
fn native_gaps(
    use_symbols: bool,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    (roots, reached): (&[NodeId], &[graph::NodeEntry]),
    direction: Direction,
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind as Kind};
    let wanted = |kind| allowed.is_none_or(|kinds| kinds.contains(&kind));
    let tests = &shared.config.tests;
    let go = !tests.go.modules.is_empty() && wanted(EdgeKind::GoImplements);
    let rust = !tests.rust.packages.is_empty()
        && wanted(EdgeKind::RustUse)
        && roots.iter().filter_map(NodeId::as_file).any(is_rust);
    if !go && !rust {
        return Ok(Vec::new());
    }
    let graph = report_graph(use_symbols, shared, allowed)?;
    let mut gaps = Vec::new();
    if go {
        let parse = graph.parse_errors();
        let parse = parse.filter(|(path, _)| path.extension().is_some_and(|ext| ext == "go"));
        gaps.extend(parse.map(|(path, detail)| (Kind::UnanalyzableGoSource, path, detail.into())));
        let interfaces = graph.go.interface_gaps.iter();
        gaps.extend(
            interfaces
                .map(|(path, detail)| (Kind::UnanalyzableGoSource, path.as_path(), detail.clone())),
        );
    }
    if rust {
        // A dependency starts at a file that this report reached, or at the file with
        // the include. A dependent can be any file.
        let nodes = roots.iter().chain(reached.iter().map(|entry| &entry.node));
        let files: Vec<_> = nodes.filter_map(NodeId::as_file).collect();
        let includes = graph.rust_test_facts().hidden_links().filter(|one| {
            matches!(direction, Direction::Dependents) || files.iter().any(|at| one.concerns(at))
        });
        gaps.extend(
            includes.map(|one| (Kind::UnreadRustInclude, one.file.as_path(), one.message())),
        );
    }
    gaps.sort_unstable();
    gaps.dedup();
    let gaps = gaps
        .into_iter()
        .map(|(kind, path, detail)| TsConfigDiagnostic {
            kind,
            config: None,
            file: Some(path.to_path_buf()),
            line: None,
            detail,
            candidates: Vec::new(),
        });
    Ok(gaps.collect())
}

fn is_rust(file: &Path) -> bool {
    file.extension().is_some_and(|extension| extension == "rs")
}

fn is_stylesheet(file: &Path) -> bool {
    let extension = file.extension().and_then(|extension| extension.to_str());
    matches!(extension, Some("scss" | "sass" | "css"))
}

fn file_source_gap(
    file: &Path,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    scripts: bool,
    shared: &SharedTraversalContext,
) -> Option<String> {
    if !scripts {
        return None;
    }
    if let Some(detail) = facts
        .parse_error
        .as_deref()
        .and_then(no_mistakes_ts_facts::syntax_error::unlocated)
        .or(facts.component_resource_gap.as_deref())
    {
        return Some(detail.to_owned());
    }
    if facts.component_scripts.is_empty() && facts.angular_resources.is_empty() {
        return None;
    }
    let resolver = graph::GraphImportResolver::new(
        &shared.tsconfig,
        Some(&shared.tsconfig_catalog),
        &shared.graph_files,
        None,
        Some(&shared.import_resolution_cache),
        &shared.session,
    );
    graph::missing_component_resource(&shared.root, file, facts, &shared.graph_files, &resolver)
}

fn source_parse_error_diagnostic(
    file: &Path,
    detail: &str,
) -> crate::codebase::ts_resolver::TsConfigDiagnostic {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::SourceParseError,
        file: Some(file.to_owned()),
        detail: format!("{detail}. Dependencies may be missing"),
        config: None,
        line: None,
        candidates: Vec::new(),
    }
}

fn asset_gaps(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    (roots, expanded): (&[NodeId], &[&NodeId]),
    existing: &[crate::codebase::ts_resolver::TsConfigDiagnostic],
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    if allowed.is_some_and(|kinds| !kinds.contains(&EdgeKind::AssetImport)) {
        return Ok(Vec::new());
    }
    let sources = shared.dataset.sources_for(&shared.root);
    let json = |n: &NodeId| n.as_file().and_then(Path::extension).is_some_and(|e| e == "json");
    let configs = match direction {
        Direction::Dependents => roots.iter().any(json),
        Direction::Deps => expanded.iter().copied().any(json),
    };
    if !configs && !sources.has_sass_loads() && !sources.has_graphql_imports() {
        return Ok(Vec::new());
    }
    let graph = report_graph(args.include_symbols, shared, allowed)?;
    let mut gaps = Vec::new();
    if configs {
        gaps.extend(config_input_gaps(graph.as_ref(), shared, direction, expanded, existing));
    }
    if sources.has_sass_loads() {
        gaps.extend(sass_gaps(graph.as_ref(), direction, expanded));
    }
    if sources.has_graphql_imports() {
        gaps.extend(graphql_gaps(graph.as_ref(), direction, expanded));
    }
    Ok(gaps)
}

fn config_input_gaps(
    graph: &graph::DepGraph,
    shared: &SharedTraversalContext,
    direction: Direction,
    expanded: &[&NodeId],
    existing: &[crate::codebase::ts_resolver::TsConfigDiagnostic],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::TsConfigDiagnostic;
    let reverse = matches!(direction, Direction::Dependents);
    graph.config_input_gaps.iter().filter(|(file, (kind, _))| {
        (reverse || expanded.iter().any(|n| n.as_file() == Some(file.as_path())))
            && !shared.tsconfig_build_diagnostics.iter().chain(existing).any(|d| {
                d.kind == *kind && d.config.as_deref().is_some_and(|c| same_source_file(c, file))
            })
    }).map(|(file, (kind, detail))| TsConfigDiagnostic::config(*kind, file, detail)).collect()
}

fn sass_gaps(
    graph: &graph::DepGraph,
    direction: Direction,
    expanded: &[&NodeId],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    // Only a stylesheet can be the target of an unread Sass load.
    let reverse = matches!(direction, Direction::Dependents);
    if reverse && !expanded.iter().filter_map(|node| node.as_file()).any(is_stylesheet) {
        return Vec::new();
    }
    graph.sass_gaps()
        .filter(|(file, _)| reverse || expanded.iter().any(|node| node.as_file() == Some(*file)))
        .map(|(file, detail)| source_parse_error_diagnostic(file, detail))
        .collect()
}

fn graphql_gaps(
    graph: &graph::DepGraph,
    direction: Direction,
    expanded: &[&NodeId],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    // Only a document can be the target of an unread GraphQL `#import`.
    let reverse = matches!(direction, Direction::Dependents);
    if reverse
        && !expanded
            .iter()
            .filter_map(|node| node.as_file())
            .any(graph::is_graphql_document)
    {
        return Vec::new();
    }
    graph.graphql_gaps()
        .filter(|(file, _)| reverse || expanded.iter().any(|node| node.as_file() == Some(*file)))
        .map(|(file, detail)| source_parse_error_diagnostic(file, detail))
        .collect()
}
