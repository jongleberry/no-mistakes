use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use crate::{configured_plan, plan};
use no_mistakes_core::tests::{
    entrypoint_diagnostics, Confidence, ImpactReason, PlanArgs, SelectedTest, Warning,
};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

mod setup;

type Output<'a> = (
    &'a mut HashMap<PathBuf, SelectedTest>,
    &'a mut Vec<Warning>,
    Option<&'a no_mistakes_core::codebase::rules::path_filter::GlobMatcher>,
);

pub fn entry_files<'a>(
    root: &'a Path,
    inputs: &'a [String],
    symbols: &'a [Option<String>],
) -> impl Iterator<Item = PathBuf> + 'a {
    inputs.iter().enumerate().filter_map(move |(index, raw)| {
        let (path, symbol) =
            entrypoint_diagnostics::parse(raw, symbols.get(index).and_then(Option::as_ref));
        symbol.is_none().then(|| {
            no_mistakes_core::codebase::ts_resolver::normalize_path(
                &no_mistakes_core::config::resolve(root, &path),
            )
        })
    })
}

pub(super) fn for_plan(
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
    args: &PlanArgs,
    changed: &[PathBuf],
    output: Output<'_>,
) -> anyhow::Result<()> {
    let files = entry_files(&prepared.root, &args.entrypoints, &args.entrypoint_symbols)
        .chain(changed.iter().cloned())
        .chain(crate::plan::import_deletions(prepared));
    extend(
        &prepared.root,
        prepared.graph()?,
        prepared.test_filter(),
        output,
        files,
    );
    Ok(())
}

/// Proven reads already participate in graph traversal. Both kinds of reader
/// can have consumers whose dependency list is not statically known.
pub fn extend(
    root: &Path,
    graph: &DepGraph,
    filter: &TestFileFilter,
    mut output: Output<'_>,
    files: impl Iterator<Item = PathBuf>,
) {
    if graph.playwright_setup_projects().next().is_none() {
        return;
    }
    // An asset import can win the shortest path to a proven reader.
    // Use prepared ownership independently of the selected reason and scope.
    let requested = files.collect::<std::collections::HashSet<_>>();
    let mut seeds = BTreeMap::<_, (Vec<_>, Vec<_>)>::new();
    for (project, state) in graph.storage_state_projects() {
        if !requested.contains(&state.file) {
            continue;
        }
        let group = seeds
            .entry(plan::relative_path(root, &state.file))
            .or_default();
        for test in &project.tests {
            if state.certain && project.matches_setup(&plan::relative_path(root, test)) {
                group.1.push(NodeId::file(test));
            } else {
                group.0.push(NodeId::file(test));
            }
        }
    }
    let opaque = graph
        .playwright_setup_projects()
        .any(|(_, setup)| setup.name.is_none() || setup.dependencies.contains(&None));
    if seeds.is_empty() && !opaque {
        return;
    }
    let index = configured_plan::ProjectConsumers::new(graph);
    if opaque {
        setup::select(root, &index, filter, &mut output, &requested);
    }
    let (selected, _, _) = output;
    for (file, (mut starts, confirmed)) in seeds {
        starts.sort();
        starts.dedup();
        let mut bridges = BTreeMap::new();
        if !starts.is_empty() {
            trace(root, graph, filter, selected, &file, &starts, &bridges);
        }
        starts.extend(confirmed);
        let state = no_mistakes_invocation::RepoPath::resolve_os_path(root, &file);
        for (test, reader) in configured_plan::storage_consumers(graph, &index, &state, &starts) {
            if !filter.is_match(root, test)
                || selected.get(test).is_some_and(|selection| {
                    selection
                        .reasons
                        .iter()
                        .any(|reason| reason.changed_file == file)
                })
            {
                continue;
            }
            let test_file = plan::relative_path(root, test);
            bridges.insert(test.clone(), plan::relative_path(root, reader));
            let reason = ImpactReason::new(
                file.clone(),
                vec![
                    file.clone(),
                    plan::relative_path(root, reader),
                    test_file.clone(),
                ],
                vec![
                    "playwright-storage-state".into(),
                    "possible-playwright-project-dependency".into(),
                ],
                vec![None; 2],
            );
            crate::plan::merge_selected_by_test_file(
                root,
                selected,
                &SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file,
                    confidence: Confidence::Low,
                    reasons: vec![reason],
                    targets: vec![],
                },
            );
        }
        // A possible consumer may be a confirmed prerequisite in another config.
        if !bridges.is_empty() {
            let next = bridges.keys().map(NodeId::file).collect::<Vec<_>>();
            trace(root, graph, filter, selected, &file, &next, &bridges);
        }
    }
}

fn trace(
    root: &Path,
    graph: &DepGraph,
    filter: &TestFileFilter,
    selected: &mut HashMap<PathBuf, SelectedTest>,
    file: &str,
    starts: &[NodeId],
    bridges: &BTreeMap<PathBuf, String>,
) {
    let (tests, parents) = crate::plan::bfs_path_find_from(graph, starts, filter, root);
    for (test, edges) in tests {
        let Some(path) = test.as_file() else { continue };
        let mut chain = vec![plan::slash_node_name(&test, root)];
        let mut current = &test;
        while let Some((parent, _)) = parents.get(current) {
            chain.push(plan::slash_node_name(parent, root));
            current = parent;
        }
        let mut via = vec!["playwright-storage-state".to_string()];
        if let Some(reader) = current.as_file().and_then(|path| bridges.get(path)) {
            chain.push(reader.clone());
            via.push("possible-playwright-project-dependency".into());
        }
        chain.push(file.to_owned());
        chain.reverse();
        via.extend(
            edges
                .iter()
                .map(|kind| plan::impact_reason_label(*kind).to_string()),
        );
        let details = vec![None; via.len()];
        let reason = ImpactReason::new(file.to_owned(), chain, via, details);
        crate::plan::merge_selected_by_test_file(
            root,
            selected,
            &SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: plan::relative_path(root, path),
                confidence: Confidence::Low,
                reasons: vec![reason],
                targets: vec![],
            },
        );
    }
}
