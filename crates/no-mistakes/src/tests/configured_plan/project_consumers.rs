use crate::codebase::dependencies::graph::DepGraph;
use std::collections::{BTreeMap, BTreeSet};

type Name<'a> = Option<&'a str>;

#[derive(Default)]
pub(in crate::tests) struct ProjectConsumers<'a> {
    configs: BTreeMap<Name<'a>, Config<'a>>,
}

#[derive(Default)]
struct Config<'a> {
    // Ordinals distinguish separate declarations with unreadable names.
    projects: Vec<(Name<'a>, bool)>,
    dependencies: BTreeMap<Name<'a>, BTreeSet<usize>>,
    fallback_labels: BTreeSet<Name<'a>>,
}

impl<'a> ProjectConsumers<'a> {
    pub(in crate::tests) fn new(graph: &'a DepGraph) -> Self {
        let mut index = Self::default();
        for (owner, setup) in graph.playwright_setup_projects() {
            let config = index.configs.entry(owner.config.as_deref()).or_default();
            let name = setup.name.as_deref();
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
        let literal = name.and_then(|_| group.dependencies.get(&name));
        let exact = |id: &usize| literal.is_some_and(|ids| ids.contains(id));
        // A computed name can satisfy any dependency in this config.
        if name.is_none() || group.fallback_labels.contains(&name) {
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
