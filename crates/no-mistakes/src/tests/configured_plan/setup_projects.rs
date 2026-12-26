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
pub(in crate::tests) fn candidates<'a, 'g>(
    root: &Path,
    graph: &'g DepGraph,
    discovered: &DiscoveredTests,
    changed: impl Iterator<Item = (&'a PathBuf, bool)>,
    tests: &HashSet<PathBuf>,
    deleted: impl Iterator<Item = &'a SelectedTest>,
) -> (
    Vec<SelectedTest>,
    super::project_traversal::Continuations<'g>,
) {
    if graph.playwright_setup_projects().next().is_none() {
        return Default::default();
    }
    let (direct, fallback) = super::project_candidates::project_owners(root, graph, discovered);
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
    let index = super::ProjectConsumers::new(graph);
    let mut storage = BTreeMap::new();
    for (project, state) in graph.storage_state_projects() {
        storage.entry(&state.file).or_insert_with(Vec::new).push((
            project.config.as_deref(),
            state.project.as_deref(),
            !state.certain || project.needs_confirmation,
        ));
    }
    let mut affected = AffectedProjects::default();
    let mut possible = AffectedProjects::default();
    let mut readers_by_project = AffectedProjects::default();
    for (file, removed) in changed {
        let mut pending = direct.get(file.as_path()).cloned().unwrap_or_default();
        if removed {
            pending.extend(super::project_candidates::deleted_owners(root, graph, file));
        }
        if let Some(readers) = storage.get(file) {
            pending.extend(readers.iter().copied());
            for &(config, name, _) in readers {
                readers_by_project
                    .files
                    .entry((config, name))
                    .or_default()
                    .insert(file);
            }
        }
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
        expand_dependents(
            &index,
            file,
            &origins,
            &mut BTreeSet::new(),
            pending,
            &mut affected,
            &mut possible,
        );
    }
    let confirmed = super::possible_consumers::expand_shared(
        graph,
        &index,
        std::iter::empty(),
        &readers_by_project,
        &affected,
        &mut possible,
    );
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
    let mut continuations = Vec::new();
    for (path, owners) in fallback {
        for (config, name, uncertain) in owners {
            if !uncertain && confirmed.files.contains_key(&(config, name)) {
                continuations.push((path, config, name));
            }
        }
    }
    (candidates, continuations)
}

type Key<'a> = (Option<&'a str>, Option<&'a str>);
type Seed<'a> = (Option<&'a str>, Option<&'a str>, bool);

pub(super) fn expand_dependents<'a>(
    index: &super::ProjectConsumers<'a>,
    file: &'a PathBuf,
    origins: &BTreeSet<Key<'a>>,
    seen: &mut BTreeSet<Seed<'a>>,
    mut pending: Vec<Seed<'a>>,
    affected: &mut AffectedProjects<'a>,
    possible: &mut AffectedProjects<'a>,
) {
    while let Some((config, name, uncertain)) = pending.pop() {
        if !seen.insert((config, name, uncertain)) {
            continue;
        }
        for (project, confirmed) in index.consumers(config, name) {
            // One file can belong to both endpoints. Only a sole
            // named origin would necessarily close a cycle on return.
            if project.is_some()
                && (project == name || (origins.len() == 1 && origins.contains(&(config, project))))
            {
                continue;
            }
            let inferred = uncertain || !confirmed;
            let owners = if inferred {
                &mut *possible
            } else {
                &mut *affected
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
