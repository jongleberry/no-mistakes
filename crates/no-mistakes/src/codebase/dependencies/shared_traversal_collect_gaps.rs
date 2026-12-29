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
        gaps.extend(interfaces.map(|(path, detail)| {
            (Kind::UnanalyzableGoSource, path.as_path(), detail.clone())
        }));
    }
    if rust {
        // A dependency starts at a file that this report reached, or at the file with
        // the include. A dependent can be any file.
        let nodes = roots.iter().chain(reached.iter().map(|entry| &entry.node));
        let files: Vec<_> = nodes.filter_map(NodeId::as_file).collect();
        let includes = graph.rust_test_facts().hidden_links().filter(|one| {
            matches!(direction, Direction::Dependents) || files.iter().any(|at| one.concerns(at))
        });
        gaps.extend(includes.map(|one| (Kind::UnreadRustInclude, one.file.as_path(), one.message())));
    }
    gaps.sort_unstable();
    gaps.dedup();
    let gaps = gaps.into_iter().map(|(kind, path, detail)| TsConfigDiagnostic {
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
    let parent = file.parent()?;
    facts.angular_resources.iter().find_map(|rel| {
        let target = crate::codebase::ts_resolver::normalize_path(&parent.join(rel));
        shared
            .graph_files
            .visible_path(&target)
            .is_none()
            .then(|| format!("Angular resource target is missing or not visible: {rel}"))
    })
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
