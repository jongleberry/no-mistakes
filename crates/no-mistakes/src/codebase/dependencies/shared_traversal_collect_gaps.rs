/// Name the Go files whose interface links the graph can lack.
fn go_traversal_diagnostics(
    shared: &SharedTraversalContext,
    args: &TraverseArgs,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    if shared.config.tests.go.modules.is_empty()
        || allowed.is_some_and(|kinds| !kinds.contains(&EdgeKind::GoImplements))
    {
        return Ok(Vec::new());
    }
    let graph = if shared.build_plan.symbols
        && !args.include_symbols
        && !has_callable_relationship(allowed)
    {
        shared.request_graph_without_symbols_shared(allowed)?
    } else {
        shared.graph_shared()?
    };
    let mut gaps = graph
        .parse_errors()
        .filter(|(path, _)| path.extension().is_some_and(|ext| ext == "go"))
        .collect::<Vec<_>>();
    gaps.extend(
        graph
            .go
            .interface_gaps
            .iter()
            .map(|(path, detail)| (path.as_path(), detail.as_str())),
    );
    gaps.sort_unstable();
    Ok(gaps
        .into_iter()
        .map(|(path, detail)| {
            file_diagnostic(
                crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnanalyzableGoSource,
                path.to_path_buf(),
                detail.to_owned(),
            )
        })
        .collect())
}

/// Name the Markdown pages whose links this answer lacks. A dependency walk
/// lacks the links of a page that it reached and would have followed. A
/// dependents walk can lack any page: the unread one may link to the target.
/// `entries` is the walk before the output filters, which can hide a page.
fn markdown_traversal_diagnostics(
    shared: &SharedTraversalContext,
    direction: Direction,
    depth: Option<usize>,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    entrypoints: &[Entrypoint],
    entries: &[graph::NodeEntry],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    if allowed.is_some_and(|kinds| !kinds.contains(&EdgeKind::MarkdownLink)) {
        return Vec::new();
    }
    let sources = shared.dataset.sources_for(&shared.root);
    let unread = match direction {
        Direction::Dependents => graph::unread_markdown_pages(
            shared.graph_files.all().iter().map(PathBuf::as_path),
            &sources,
        ),
        Direction::Deps => graph::unread_markdown_pages(
            entrypoints
                .iter()
                .map(|entrypoint| entrypoint.file.as_path())
                .chain(
                    entries
                        .iter()
                        .filter(|entry| depth.is_none_or(|limit| entry.depth < limit))
                        .filter_map(|entry| entry.node.as_file()),
                ),
            &sources,
        ),
    };
    unread
        .into_iter()
        .map(|(page, detail)| {
            file_diagnostic(
                crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnreadableMarkdown,
                page,
                detail,
            )
        })
        .collect()
}

fn file_diagnostic(
    kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind,
    file: PathBuf,
    detail: String,
) -> crate::codebase::ts_resolver::TsConfigDiagnostic {
    crate::codebase::ts_resolver::TsConfigDiagnostic {
        kind,
        config: None,
        file: Some(file),
        detail,
        candidates: Vec::new(),
    }
}
