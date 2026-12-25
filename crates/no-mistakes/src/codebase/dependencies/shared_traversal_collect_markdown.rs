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
            crate::codebase::ts_resolver::TsConfigDiagnostic {
                kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnreadableMarkdown,
                config: None,
                file: Some(page),
                line: None,
                detail,
                candidates: Vec::new(),
            }
        })
        .collect()
}
