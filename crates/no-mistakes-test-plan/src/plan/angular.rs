//! Follow Angular `fileReplacements` for the unit-test runs Angular starts.
//!
//! A replacement is no edge of the test graph. When a changed file is reached
//! that a build substitutes for another file, each unit-test run whose
//! effective build uses that array continues from the importers of the
//! original file, in a walk of its own. A walk never meets an array of a second
//! build, and it reports only specs inside the project that run owns.

use super::{DepGraph, EdgeKind, HashMap, HashSet, NodeId, Path, PathBuf};
use no_mistakes_core::codebase::angular_workspace::{BuildChoice, BuildVariant};
use no_mistakes_core::codebase::dependencies::graph::angular_edges::loads_module as angular_loads_module;
use std::collections::VecDeque;

#[path = "angular_reports.rs"]
mod reports;

type Parents = HashMap<NodeId, (NodeId, EdgeKind)>;

/// Tests only a unit-test run's own build reaches, with the paths that reach them.
pub struct AngularRun {
    pub parents: Parents,
    pub hits: Vec<(NodeId, Vec<EdgeKind>)>,
}

fn active(choice: &BuildChoice, variant: &BuildVariant) -> bool {
    match choice {
        BuildChoice::Declared(declared) => declared.as_ref() == Some(variant),
        BuildChoice::Possible {
            workspace,
            project,
            target,
            ..
        } => {
            &variant.workspace == workspace
                && &variant.project == project
                && &variant.target == target
        }
    }
}

fn owner_project<'a>(
    projects: &[(&'a Path, &'a Path)],
    file: &Path,
) -> Option<(&'a Path, &'a Path)> {
    projects
        .iter()
        .copied()
        .filter(|(_, root)| file.starts_with(root))
        .max_by_key(|(_, root)| root.components().count())
}

/// Walks that start from replacement files reached by the ordinary walk from
/// `start`, whose parents are `base`.
pub fn angular_runs(
    graph: &DepGraph,
    start: &NodeId,
    base: &Parents,
    is_test: impl Fn(&Path) -> bool,
) -> Vec<AngularRun> {
    let data = graph.angular();
    if data.sets().is_empty() {
        return Vec::new();
    }
    let workspace = data.workspace();
    let project_roots: Vec<(&Path, &Path)> = workspace
        .projects
        .iter()
        .map(|p| (p.base_dir.as_path(), p.root.as_path()))
        .collect();
    let mut out = Vec::new();
    for run in workspace.unit_test_runs(data.configuration()) {
        let mut originals: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
        for set in data
            .sets()
            .iter()
            .filter(|set| active(&run.build, &set.variant))
        {
            for entry in &set.entries {
                originals
                    .entry(entry.with.clone())
                    .or_default()
                    .push(entry.replace.clone());
            }
        }
        if originals.is_empty() {
            continue;
        }
        let seen = |node: &NodeId| node == start || base.contains_key(node);
        let seeds: Vec<&PathBuf> = originals
            .keys()
            .filter(|with| seen(&NodeId::file(with.as_path())))
            .collect();
        if seeds.is_empty() {
            continue;
        }
        let mut walk = Walk {
            graph,
            originals: &originals,
            visited: base.keys().cloned().chain([start.clone()]).collect(),
            parents: base.clone(),
            queue: VecDeque::new(),
        };
        for with in seeds {
            walk.substitute(&NodeId::file(with.as_path()), with);
        }
        let owns = |path: &Path| {
            is_test(path)
                && owner_project(&project_roots, path)
                    == Some((run.workspace.as_path(), run.root.as_path()))
        };
        let hits = walk.run(owns, start);
        if !hits.is_empty() {
            out.push(AngularRun {
                parents: walk.parents,
                hits,
            });
        }
    }
    out
}

struct Walk<'a> {
    graph: &'a DepGraph,
    originals: &'a HashMap<PathBuf, Vec<PathBuf>>,
    visited: HashSet<NodeId>,
    parents: Parents,
    queue: VecDeque<NodeId>,
}

impl Walk<'_> {
    /// Importers of every file `with` replaces now depend on `with`.
    fn substitute(&mut self, from: &NodeId, with: &Path) {
        let (graph, originals) = (self.graph, self.originals);
        for original in originals.get(with).into_iter().flatten() {
            let importers = graph.dependents_of_node(&NodeId::file(original));
            for (importer, kind) in importers.into_iter().flatten() {
                if angular_loads_module(*kind, original) && importer.as_file() != Some(with) {
                    self.enter(importer, from, EdgeKind::AngularFileReplacement);
                }
            }
        }
    }

    fn enter(&mut self, node: &NodeId, parent: &NodeId, kind: EdgeKind) {
        if self.visited.insert(node.clone()) {
            self.parents.insert(node.clone(), (parent.clone(), kind));
            self.queue.push_back(node.clone());
        }
    }

    fn run(
        &mut self,
        owns: impl Fn(&Path) -> bool,
        start: &NodeId,
    ) -> Vec<(NodeId, Vec<EdgeKind>)> {
        let mut hits = Vec::new();
        while let Some(current) = self.queue.pop_front() {
            if let NodeId::File(file) = &current {
                let path: &Path = file.as_ref();
                if &current != start && owns(path) {
                    hits.push((current.clone(), self.edge_path(&current)));
                }
                if self.originals.contains_key(path) {
                    self.substitute(&current, path);
                }
            }
            let graph = self.graph;
            for (neighbor, kind) in graph.dependents_of_node(&current).into_iter().flatten() {
                if *kind != EdgeKind::AngularFileReplacement {
                    self.enter(neighbor, &current, *kind);
                }
            }
        }
        hits
    }

    fn edge_path(&self, node: &NodeId) -> Vec<EdgeKind> {
        let mut path = Vec::new();
        let mut current = node;
        while let Some((parent, kind)) = self.parents.get(current) {
            path.push(*kind);
            current = parent;
        }
        path.reverse();
        path
    }
}

pub use reports::{
    angular_warnings, deleted_replacement_tests, push_angular_warnings,
    push_deleted_angular_warnings,
};
