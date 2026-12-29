/// Expose gaps only on a frontier the walk needed. An undecided package
/// declaration must never become a proven edge in the repository graph.
fn version_diagnostics(
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    direction: Direction,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    (roots, entries): (&[NodeId], &[graph::NodeEntry]),
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    if allowed.is_some_and(|kinds| !kinds.contains(&EdgeKind::WorkspaceTypeImport)) {
        return Vec::new();
    }
    let gaps = workspace.version_gaps();
    if gaps.is_empty() {
        return Vec::new();
    }
    let reached = roots
        .iter()
        .chain(entries.iter().map(|entry| &entry.node))
        .filter_map(NodeId::as_file)
        .collect::<std::collections::HashSet<_>>();
    gaps.into_iter().filter(|gap| match direction {
        Direction::Deps => reached.contains(gap.reader.as_path()),
        Direction::Dependents => gap.candidates.iter().any(|path| reached.contains(path.as_path())),
    }).map(|gap| TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::UnknownTypesVersion,
        file: Some(gap.reader),
        config: None,
        line: None,
        detail: format!("The installed TypeScript version is unknown. typesVersions or types@ conditions for '{}' may select different declarations.", gap.specifier),
        candidates: gap.candidates,
    }).collect()
}
