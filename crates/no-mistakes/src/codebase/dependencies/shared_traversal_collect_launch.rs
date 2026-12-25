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

/// The files of the answer, with the ones asked about.
fn answered_files<'a>(
    nodes: [&'a [NodeId]; 2],
    entries: &'a [graph::NodeEntry],
) -> Vec<&'a Path> {
    nodes
        .into_iter()
        .flatten()
        .chain(entries.iter().map(|entry| &entry.node))
        .filter_map(NodeId::as_file)
        .collect()
}

/// The unreadable launches and undecided Rust names that can change this answer.
/// Each follows the relationship whose edge it stands in for: a launch
/// `process`, a name `rust-use`.
fn graph_gap_diagnostics(
    args: &TraverseArgs,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    answered: Vec<&Path>,
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    let wants = |kind| allowed.is_none_or(|kinds| kinds.contains(&kind));
    let (launches, names) = (wants(EdgeKind::ProcessSpawn), wants(EdgeKind::RustUse));
    let mut diagnostics = Vec::new();
    if launches || names {
        let graph = report_graph(args, shared, allowed)?;
        if launches {
            diagnostics.extend(launch_diagnostics(&graph, direction, &answered));
        }
        if names {
            diagnostics.extend(name_diagnostics(&graph, direction, &answered));
        }
    }
    Ok(diagnostics)
}

/// A launch counts for dependencies when a file in the answer starts it, and for
/// dependents when it could start one, also one the report's filters leave out.
fn launch_diagnostics<'a>(
    graph: &'a graph::DepGraph,
    direction: Direction,
    answered: &'a [&Path],
) -> impl Iterator<Item = crate::codebase::ts_resolver::TsConfigDiagnostic> + 'a {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let matters = move |gap: &crate::codebase::ts_process_spawn::LaunchGap| match direction {
        Direction::Deps => answered.iter().any(|file| *file == gap.spawner),
        Direction::Dependents => answered.iter().any(|file| gap.could_name(file)),
    };
    graph
        .launch_gaps()
        .iter()
        .filter(move |gap| matters(gap))
        .map(|gap| TsConfigDiagnostic {
            kind: TsConfigDiagnosticKind::UnreadableLaunchFolder,
            config: None,
            file: Some(gap.spawner.clone()),
            line: None,
            detail: gap.detail(),
            candidates: Vec::new(),
        })
}

/// A Rust name that may join a file of this answer to another one.
fn name_diagnostics<'a>(
    graph: &'a graph::DepGraph,
    direction: Direction,
    answered: &'a [&Path],
) -> impl Iterator<Item = crate::codebase::ts_resolver::TsConfigDiagnostic> + 'a {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let names = graph.name_gaps().iter().filter(move |gap| {
        let asked = match direction {
            Direction::Deps => &gap.source,
            Direction::Dependents => &gap.target,
        };
        answered.contains(&asked.as_path())
    });
    names.map(|gap| TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::UnplacedRustName,
        config: None,
        file: Some(gap.source.clone()),
        line: None,
        detail: gap.detail(),
        candidates: vec![gap.target.clone()],
    })
}
