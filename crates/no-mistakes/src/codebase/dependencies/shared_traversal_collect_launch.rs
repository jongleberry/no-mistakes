/// The graph a report's diagnostics are read from: the one the traversal used.
fn report_graph(
    use_symbols: bool,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Result<std::sync::Arc<graph::DepGraph>> {
    if shared.build_plan.symbols && !use_symbols && !has_callable_relationship(allowed) {
        shared.request_graph_without_symbols_shared(allowed)
    } else {
        shared.graph_shared()
    }
}
/// What the traversal reached. A filter can leave out the file a gap is about
/// and keep the report it changes.
fn reached_before_filters(entries: &[graph::NodeEntry]) -> Vec<NodeId> {
    entries.iter().map(|entry| entry.node.clone()).collect()
}

/// The files of the answer, with the ones asked about.
fn answered_files<'a>(nodes: [&'a [NodeId]; 2], entries: &'a [graph::NodeEntry]) -> Vec<&'a Path> {
    nodes
        .into_iter()
        .flatten()
        .chain(entries.iter().map(|entry| &entry.node))
        .filter_map(NodeId::as_file)
        .collect()
}

/// Unreadable launches, undecided Rust names and omitted server routes can
/// change the answer. Each follows its missing edge kind (`process`,
/// `rust-use`, or `route-ref` and `http-call` for routes).
fn graph_gap_diagnostics(
    use_symbols: bool,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    direction: Direction,
    entrypoints: &[Entrypoint],
    [roots, before]: [&[NodeId]; 2],
    entries: &[graph::NodeEntry],
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    let wants = |kind| allowed.is_none_or(|kinds| kinds.contains(&kind));
    let (launches, names) = (wants(EdgeKind::ProcessSpawn), wants(EdgeKind::RustUse));
    let python = matches!(direction, Direction::Dependents)
        && wants(EdgeKind::PythonReference)
        && entrypoints.iter().any(|ep| {
            ep.symbol.is_some() && ep.file.extension().is_some_and(|ext| ext == "py")
        });
    let mut diagnostics = Vec::new();
    let routes = wants(EdgeKind::RouteRef) || wants(EdgeKind::HttpCall);
    let navigation = matches!(direction, Direction::Dependents) && wants(EdgeKind::RouteTest);
    if launches || names || python || routes || navigation || wants(EdgeKind::Resource) {
        let graph = report_graph(use_symbols, shared, allowed)?;
        if navigation {
            diagnostics.extend(graph.playwright_navigations().limit_diagnostics());
        }
        if wants(EdgeKind::Resource) {
            let answered = answered_files([roots, before], entries);
            diagnostics.extend(graph.unreadable_bundles(&answered, matches!(direction, Direction::Deps)));
        }
        if routes && (!graph.route_omissions().is_empty() || !graph.mount_gaps().is_empty()) {
            let answered = answered_files([roots, before], entries);
            diagnostics.extend(graph.route_diagnostics(&answered, matches!(direction, Direction::Deps), wants));
        }
        if launches {
            // For dependencies, only what the report keeps starts a launch.
            let reached = match direction {
                Direction::Deps => &[],
                Direction::Dependents => before,
            };
            let answered = answered_files([roots, reached], entries);
            diagnostics.extend(launch_diagnostics(&graph, direction, &answered));
        }
        if names {
            let answered = answered_files([roots, before], &[]);
            diagnostics.extend(name_diagnostics(&graph, direction, &answered));
            if matches!(direction, Direction::Dependents) {
                diagnostics.extend(receiver_gaps(shared, entrypoints));
            }
        }
        if python {
            diagnostics.extend(python_receiver_gaps(shared, entrypoints));
        }
    }
    Ok(diagnostics)
}

/// Written paths resolve associated functions, but a value's type requires
/// inference. Report a possible receiver call without adding a guessed edge.
fn receiver_gaps(
    shared: &SharedTraversalContext,
    entrypoints: &[Entrypoint],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    let mut gaps = Vec::new();
    let mut methods = entrypoints
        .iter()
        .filter(|ep| is_rust_item(ep))
        .filter_map(|ep| Some((ep.file.as_path(), ep.symbol.as_deref()?)))
        .peekable();
    if methods.peek().is_none() {
        return gaps;
    }
    let Some(config) = shared.prepared_graph.lang_frontend_config() else {
        return gaps;
    };
    let files = shared.graph_files.all_shared();
    let sources = shared.dataset.sources_for(&shared.root);
    let facts = shared
        .session
        .lang_frontend_facts(&shared.root, &files, &config, &sources);
    let members = &facts.rust.rust_members;
    for (target, name) in methods {
        if !members.get(target).is_some_and(|m| m.has_impl_method(name) || m.hidden_receivers.contains(name)) {
            continue;
        }
        let mut sources: Vec<_> = members
            .iter()
            .filter_map(|(path, m)| {
                (path != target && m.method_calls.contains(name) && !m.has_named_item(target, name)
                    && graph::receiver_can_reach(&facts.rust, path, target))
                    .then_some(path)
            })
            .collect();
        sources.sort_unstable();
        for source in sources {
            gaps.push(TsConfigDiagnostic {
                kind: TsConfigDiagnosticKind::UnplacedRustName,
                config: None,
                file: Some(source.clone()),
                line: None,
                detail: format!("Dependents may be incomplete. Rust receiver types for .{name}() calls could not be resolved"),
                candidates: vec![target.to_owned()],
            });
        }
    }
    gaps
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
fn name_diagnostics(
    graph: &graph::DepGraph,
    direction: Direction,
    answered: &[&Path],
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let gaps = graph.name_gaps();
    if gaps.is_empty() {
        return Vec::new();
    }
    let answered: crate::fx::FxHashSet<&Path> = answered.iter().copied().collect();
    let names = gaps.iter().filter(|gap| {
        let asked = match direction {
            Direction::Deps => &gap.source,
            Direction::Dependents => &gap.target,
        };
        answered.contains(asked.as_path())
    });
    names
        .map(|gap| TsConfigDiagnostic {
            kind: TsConfigDiagnosticKind::UnplacedRustName,
            config: None,
            file: Some(gap.source.clone()),
            line: None,
            detail: gap.detail(),
            candidates: vec![gap.target.clone()],
        })
        .collect()
}

include!("shared_traversal_computed.rs");

include!("shared_traversal_python_receivers.rs");
