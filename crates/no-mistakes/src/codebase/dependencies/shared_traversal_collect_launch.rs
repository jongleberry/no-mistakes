/// The graph a report's diagnostics are read from: the one the traversal used.
fn report_graph(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Result<std::sync::Arc<graph::DepGraph>> {
    if shared.build_plan.symbols && !args.include_symbols && !has_callable_relationship(allowed) {
        shared.request_graph_without_symbols_shared(allowed)
    } else {
        shared.graph_shared()
    }
}

/// The launches with an unreadable folder that can change this answer: for
/// dependencies, those of a file in it; for dependents, those that could start
/// a file in it.
fn launch_folder_diagnostics(
    graph: &graph::DepGraph,
    direction: Direction,
    roots: &[NodeId],
    entries: &[graph::NodeEntry],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let answered: Vec<&Path> = roots
        .iter()
        .chain(entries.iter().map(|entry| &entry.node))
        .filter_map(NodeId::as_file)
        .collect();
    let matters = |gap: &crate::codebase::ts_process_spawn::LaunchGap| match direction {
        Direction::Deps => answered.iter().any(|file| *file == gap.spawner),
        Direction::Dependents => answered.iter().any(|file| gap.could_name(file)),
    };
    graph
        .launch_gaps()
        .iter()
        .filter(|gap| matters(gap))
        .map(|gap| TsConfigDiagnostic {
            kind: TsConfigDiagnosticKind::UnreadableLaunchFolder,
            config: None,
            file: Some(gap.spawner.clone()),
            detail: gap.detail(),
            candidates: Vec::new(),
        })
        .collect()
}
