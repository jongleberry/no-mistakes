use super::super::barrel_import_edge::Reachability;
use super::super::barrel_reverse_bfs::{ReverseWalk, Visit};
use super::super::{DepGraph, NodeId};
use crate::codebase::ts_resources::ResourceDiagnosticKind::UnreadableHtmlBundle;
use crate::fx::fx_set;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

impl DepGraph {
    /// Non-global files that carry at least one resource diagnostic that
    /// reaches a file satisfying `is_target` and is reverse-reachable from
    /// `starts`. Runs a single reverse walk and a lightweight backtrack over
    /// its recorded visit edges.
    pub fn reached_diagnostic_consumers(
        &self,
        starts: &[NodeId],
        is_target: impl Fn(&Path) -> bool,
    ) -> Vec<PathBuf> {
        if starts.is_empty() || self.resource_diagnostics().is_empty() {
            return Vec::new();
        }
        let targets: HashSet<PathBuf> = self
            .resource_diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.kind != UnreadableHtmlBundle)
            .map(|diagnostic| diagnostic.consumer.clone())
            .collect();
        if targets.is_empty() {
            return Vec::new();
        }
        let has_dependents = starts.iter().any(|start| {
            self.dependents_of_node(start)
                .is_some_and(|d| !d.is_empty())
        });
        if !has_dependents {
            let mut direct: Vec<PathBuf> = starts
                .iter()
                .filter_map(|start| match start {
                    NodeId::File(path) if targets.contains(path.as_ref()) && is_target(path) => {
                        Some(path.to_path_buf())
                    }
                    _ => None,
                })
                .collect();
            direct.sort();
            direct.dedup();
            return direct;
        }
        let barrels = self.barrel_reexport_index();
        let mut start_set = fx_set();
        start_set.extend(starts);
        let mut walk = ReverseWalk::with_reverse_edges();
        for start in starts {
            walk.enqueue(
                Visit {
                    node: start,
                    reachability: Reachability::Dependency,
                },
                None,
            );
            if self.traces_vitest_initialization() {
                walk.enqueue(
                    Visit {
                        node: start,
                        reachability: self.eager_reachability(start),
                    },
                    None,
                );
            }
        }
        let mut consumer_visits: Vec<(&Path, Visit<'_>)> = Vec::new();
        let mut target_queue: VecDeque<Visit<'_>> = VecDeque::new();
        let mut reaches_target = fx_set();
        while let Some(current) = walk.pending.pop_front() {
            if let NodeId::File(path) = current.node {
                let path_ref = path.as_ref();
                if targets.contains(path_ref) {
                    consumer_visits.push((path_ref, current));
                }
                if is_target(path_ref) && reaches_target.insert(current) {
                    target_queue.push_back(current);
                }
            }
            self.enqueue_reverse_dependents(
                current,
                start_set.contains(current.node),
                &barrels,
                &mut walk,
            );
            self.enqueue_barrel_relays(current, &barrels, &mut walk);
        }
        if consumer_visits.is_empty() || target_queue.is_empty() {
            return Vec::new();
        }
        let rev_edges = walk.into_reverse_edges();
        while let Some(visit) = target_queue.pop_front() {
            for &prev in rev_edges.get(&visit).into_iter().flatten() {
                if reaches_target.insert(prev) {
                    target_queue.push_back(prev);
                }
            }
        }
        let mut result: HashSet<PathBuf> = HashSet::new();
        for (path, visit) in consumer_visits {
            if reaches_target.contains(&visit) {
                result.insert(path.to_path_buf());
            }
        }
        let mut sorted: Vec<PathBuf> = result.into_iter().collect();
        sorted.sort();
        sorted
    }
}
