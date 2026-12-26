use super::super::configured_plan_candidates::bfs_path_find_set;
use super::super::{Confidence, SelectedTest};
use super::project_candidates::AffectedProjects;
use super::DiscoveredTests;
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

// A setup project can have downstream projects of its own. Follow only
// dependency names from the same config, even when package names repeat.
pub(super) fn candidates<'a>(
    root: &Path,
    graph: &DepGraph,
    discovered: &DiscoveredTests,
    changed: impl Iterator<Item = (&'a PathBuf, bool)>,
    tests: &HashSet<PathBuf>,
    deleted: impl Iterator<Item = &'a SelectedTest>,
) -> Vec<SelectedTest> {
    if graph.playwright_setup_projects().next().is_none() {
        return Vec::new();
    }
    let mut fallback = BTreeMap::new();
    for (owner, setup) in graph.playwright_setup_projects() {
        for test in &owner.any_folder_tests {
            if discovered.allows_fallback(&super::relative_path(root, test)) {
                fallback
                    .entry(test.as_path())
                    .or_insert_with(Vec::new)
                    .push((owner.config.as_deref(), setup.name.as_deref(), true));
            }
        }
    }
    let mut tests = std::borrow::Cow::Borrowed(tests);
    if !fallback.is_empty() {
        tests.to_mut().extend(fallback.keys().map(PathBuf::from));
    }
    let opaque = !fallback.is_empty()
        || graph.playwright_setup_projects().any(|(_, setup)| {
            !setup.certain || setup.name.is_none() || setup.dependencies.contains(&None)
        });
    // Reuse importer recovery keyed by the deleted helper.
    let mut recovered = BTreeMap::new();
    if opaque {
        for test in deleted {
            let path = RepoPath::resolve_os_path(root, &test.test_file);
            for reason in &test.reasons {
                let seeds = recovered
                    .entry(RepoPath::resolve_os_path(root, &reason.changed_file))
                    .or_insert_with(Vec::new);
                seeds.extend(fallback.get(path.as_path()).into_iter().flatten().copied());
                if let Some(targets) = discovered.targets_by_path.get(&path) {
                    seeds.extend(
                        targets.iter().map(|target| {
                            (target.config.as_deref(), target.project.as_deref(), true)
                        }),
                    );
                }
            }
        }
    }
    // Directory fallback preserves a display label even when an opaque
    // override could change the runner name. It cannot exclude a consumer.
    let fallback_labels = graph
        .playwright_setup_projects()
        .filter(|(owner, setup)| owner.scope.is_none() && !setup.certain)
        .map(|(owner, setup)| (owner.config.as_deref(), setup.name.as_deref()))
        .collect::<BTreeSet<_>>();
    let mut storage = BTreeMap::new();
    for (project, state) in graph.storage_state_projects() {
        storage.entry(&state.file).or_insert_with(Vec::new).push((
            project.config.as_deref(),
            state.project.as_deref(),
            false,
        ));
    }
    let mut affected = AffectedProjects::default();
    let mut possible = AffectedProjects::default();
    for (file, removed) in changed {
        let mut pending = discovered
            .targets_by_path
            .get(file)
            .into_iter()
            .flatten()
            .map(|target| (target.config.as_deref(), target.project.as_deref(), false))
            .collect::<Vec<_>>();
        if removed {
            let relative = super::relative_path(root, file);
            pending.extend(
                graph
                    .playwright_setup_projects()
                    .filter_map(|(owner, setup)| {
                        let name = setup.name.as_deref();
                        let regex_match = setup.patterns.as_ref().is_some_and(|patterns| {
                            if owner.scope.is_none() {
                                return patterns.may_match(file);
                            }
                            owner.scope.as_deref().is_none_or(|scope| {
                                scope == "." || Path::new(&relative).starts_with(scope)
                            }) && patterns.test_match.regex_matches(file)
                        });
                        let ignored = owner.filter.excludes(&relative)
                            || setup
                                .patterns
                                .as_ref()
                                .is_some_and(|p| p.test_ignore.regex_matches(file));
                        (!ignored && (owner.filter.includes(&relative) || regex_match)).then_some((
                            owner.config.as_deref(),
                            name,
                            !setup.certain,
                        ))
                    }),
            );
        }
        pending.extend(storage.get(file).into_iter().flatten().copied());
        pending.extend(fallback.get(file.as_path()).into_iter().flatten().copied());
        let origins = pending
            .iter()
            .map(|&(config, name, _)| (config, name))
            .collect::<BTreeSet<_>>();
        // A changed helper may reach a prerequisite via imports. Uncertain
        // matchers and opaque dependencies cannot supply proven graph edges.
        if opaque {
            pending.extend(recovered.get(file).into_iter().flatten().copied());
            let (hits, _) = bfs_path_find_set(graph, &NodeId::file(file), &tests);
            for (hit, _) in hits {
                if let Some(path) = hit.as_file() {
                    pending.extend(fallback.get(path).into_iter().flatten().copied());
                }
                if let Some(targets) = hit
                    .as_file()
                    .and_then(|path| discovered.targets_by_path.get(path))
                {
                    pending.extend(
                        targets.iter().map(|target| {
                            (target.config.as_deref(), target.project.as_deref(), true)
                        }),
                    );
                }
            }
        }
        let mut seen = BTreeSet::new();
        while let Some((config, name, uncertain)) = pending.pop() {
            if !seen.insert((config, name, uncertain)) {
                continue;
            }
            for (owner, setup) in graph.playwright_setup_projects() {
                if owner.config.as_deref() != config || setup.dependencies.is_empty() {
                    continue;
                }
                // A computed name may satisfy any dependency in this config.
                let literal =
                    name.is_some() && setup.dependencies.iter().any(|d| d.as_deref() == name);
                if name.is_some()
                    && !literal
                    && !setup.dependencies.contains(&None)
                    && !fallback_labels.contains(&(config, name))
                {
                    continue;
                }
                let project = setup.name.as_deref();
                // One file can belong to both endpoints. Only a sole
                // named origin would necessarily close a cycle on return.
                if project.is_some()
                    && (project == name
                        || (origins.len() == 1 && origins.contains(&(config, project))))
                {
                    continue;
                }
                let inferred = uncertain || !literal;
                let owners = if inferred {
                    &mut possible
                } else {
                    &mut affected
                };
                owners
                    .files
                    .entry((config, project))
                    .or_default()
                    .insert(file);
                pending.push((config, project, inferred));
            }
        }
    }
    let mut candidates = affected.candidates(
        root,
        graph,
        discovered,
        "playwright-project-dependency",
        Confidence::High,
    );
    candidates.extend(possible.candidates(
        root,
        graph,
        discovered,
        "possible-playwright-project-dependency",
        Confidence::Low,
    ));
    candidates
}
