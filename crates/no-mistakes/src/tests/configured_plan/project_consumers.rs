use crate::codebase::dependencies::graph::DepGraph;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

type Name<'a> = Option<&'a str>;
type Key<'a> = (Name<'a>, Name<'a>);
type Owners<'a> = BTreeMap<&'a std::path::Path, Vec<(Key<'a>, bool)>>;

#[derive(Default)]
pub(in crate::tests) struct ProjectConsumers<'a> {
    configs: BTreeMap<Name<'a>, Config<'a>>,
    pub(super) tests: BTreeMap<Key<'a>, BTreeSet<&'a PathBuf>>,
    pub(super) owners: Owners<'a>,
    pub(super) readers: BTreeMap<&'a std::path::Path, BTreeSet<&'a PathBuf>>,
}

#[derive(Default)]
struct Config<'a> {
    // Ordinals distinguish separate declarations with unreadable names.
    projects: Vec<(Name<'a>, bool)>,
    dependencies: BTreeMap<Name<'a>, BTreeSet<usize>>,
    fallback_labels: BTreeSet<Name<'a>>,
    unresolved_labels: BTreeSet<Name<'a>>,
}

impl<'a> ProjectConsumers<'a> {
    pub(in crate::tests) fn new(graph: &'a DepGraph) -> Self {
        let mut index = Self::default();
        // A standalone reader can share specs without declaring setup projects.
        for (owner, state) in graph.storage_state_projects() {
            let key = (owner.config.as_deref(), state.project.as_deref());
            index.tests.entry(key).or_default().extend(&owner.tests);
            index
                .readers
                .entry(&state.file)
                .or_default()
                .extend(&owner.tests);
        }
        for (owner, setup) in graph.playwright_setup_projects() {
            let config = index.configs.entry(owner.config.as_deref()).or_default();
            // Use the runner label to retain target provenance, even if it
            // cannot establish a literal dependency relationship.
            let name = owner.runner_project.as_deref();
            if setup.name.is_none() {
                config.unresolved_labels.insert(name);
            }
            let key = (owner.config.as_deref(), name);
            for path in &owner.tests {
                index.tests.entry(key).or_default().insert(path);
                let uncertain = !setup.certain
                    || !owner.matches_setup(&super::relative_path(graph.root(), path));
                index.owners.entry(path).or_default().push((key, uncertain));
            }
            if owner.scope.is_none() && !setup.certain {
                config.fallback_labels.insert(name);
            }
            if !setup.dependencies.is_empty() {
                let id = config.projects.len();
                config.projects.push((name, setup.certain));
                for dependency in &setup.dependencies {
                    config
                        .dependencies
                        .entry(dependency.as_deref())
                        .or_default()
                        .insert(id);
                }
            }
        }
        index
    }

    pub(super) fn consumers(&self, config: Name<'a>, name: Name<'a>) -> Vec<(Name<'a>, bool)> {
        let Some(group) = self.configs.get(&config) else {
            return Vec::new();
        };
        let unresolved = name.is_none() || group.unresolved_labels.contains(&name);
        let literal = if unresolved {
            None
        } else {
            group.dependencies.get(&name)
        };
        let exact = |id: &usize| literal.is_some_and(|ids| ids.contains(id));
        // A computed name can satisfy any dependency in this config.
        if unresolved || group.fallback_labels.contains(&name) {
            return group
                .projects
                .iter()
                .enumerate()
                .map(|(id, &(project, certain))| (project, certain && exact(&id)))
                .collect();
        }
        let proven = literal.into_iter().flatten().map(|&id| group.projects[id]);
        let possible = group
            .dependencies
            .get(&None)
            .into_iter()
            .flatten()
            .filter(|id| !exact(id))
            .map(|&id| (group.projects[id].0, false));
        proven.chain(possible).collect()
    }
}
