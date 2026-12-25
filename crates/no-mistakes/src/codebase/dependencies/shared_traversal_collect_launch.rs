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

/// A report of dependents may leave out the file a launch starts and keep what
/// it imports, so the launch still matters after the filters.
fn reached_before_filters(direction: Direction, entries: &[graph::NodeEntry]) -> Vec<NodeId> {
    match direction {
        Direction::Deps => Vec::new(),
        Direction::Dependents => entries.iter().map(|entry| entry.node.clone()).collect(),
    }
}

/// The unreadable launches and undecided Rust names that can change this answer.
/// A launch counts for dependencies when a file in the answer starts it, and for
/// dependents when it could start one, also one the report's filters leave out.
fn launch_folder_diagnostics(
    graph: &graph::DepGraph,
    direction: Direction,
    nodes: [&[NodeId]; 2],
    entries: &[graph::NodeEntry],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let answered: Vec<&Path> = nodes
        .into_iter()
        .flatten()
        .chain(entries.iter().map(|entry| &entry.node))
        .filter_map(NodeId::as_file)
        .collect();
    let matters = |gap: &crate::codebase::ts_process_spawn::LaunchGap| match direction {
        Direction::Deps => answered.iter().any(|file| *file == gap.spawner),
        Direction::Dependents => answered.iter().any(|file| gap.could_name(file)),
    };
    let launches = graph
        .launch_gaps()
        .iter()
        .filter(|gap| matters(gap))
        .map(|gap| TsConfigDiagnostic {
            kind: TsConfigDiagnosticKind::UnreadableLaunchFolder,
            config: None,
            file: Some(gap.spawner.clone()),
            line: None,
            detail: gap.detail(),
            candidates: Vec::new(),
        });
    // A Rust name that may join a file of this answer to another one.
    let names = graph.name_gaps().iter().filter(|gap| {
        let asked = match direction {
            Direction::Deps => &gap.source,
            Direction::Dependents => &gap.target,
        };
        answered.contains(&asked.as_path())
    });
    let names = names.map(|gap| TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::UnplacedRustName,
        config: None,
        file: Some(gap.source.clone()),
        line: None,
        detail: gap.detail(),
        candidates: vec![gap.target.clone()],
    });
    launches.chain(names).collect()
}
