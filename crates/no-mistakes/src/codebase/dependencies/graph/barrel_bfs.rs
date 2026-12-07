use super::{is_barrel_import_edge, BarrelReexportIndex, DepGraph, EdgeKind, NodeId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

pub type ReverseBfsPaths = Vec<(NodeId, Vec<EdgeKind>)>;
pub type ReverseBfsParents = HashMap<NodeId, (NodeId, EdgeKind)>;

impl DepGraph {
    /// Reverse BFS from `start` to any file in `target_files` that narrows pure
    /// barrel re-exports to the specific exported symbols imported by consumers.
    pub fn barrel_aware_reverse_bfs(
        &self,
        start: &NodeId,
        target_files: &HashSet<PathBuf>,
        barrels: &BarrelReexportIndex,
    ) -> (ReverseBfsPaths, ReverseBfsParents) {
        let mut queue = VecDeque::new();
        let mut parents: ReverseBfsParents = HashMap::new();
        let mut visited = HashSet::new();
        let mut reachable = Vec::new();
        queue.push_back(start.clone());
        visited.insert(start.clone());

        while let Some(current) = queue.pop_front() {
            if let NodeId::File(path) = &current {
                if current != *start && target_files.contains(path.as_ref()) {
                    let mut edge_path = Vec::new();
                    let mut curr_node = current.clone();
                    while let Some((parent, kind)) = parents.get(&curr_node) {
                        edge_path.push(*kind);
                        curr_node = parent.clone();
                    }
                    edge_path.reverse();
                    reachable.push((current.clone(), edge_path));
                }
            }

            match &current {
                NodeId::File(current_file) => {
                    if let Some(neighbors) = self.dependents_of_node(&current) {
                        for (neighbor, kind) in neighbors {
                            if is_barrel_import_edge(*kind) {
                                if let NodeId::File(barrel_file) = neighbor {
                                    if barrels.is_pure_reexport(barrel_file, current_file) {
                                        continue;
                                    }
                                }
                            }
                            if visited.insert(neighbor.clone()) {
                                parents.insert(neighbor.clone(), (current.clone(), *kind));
                                queue.push_back(neighbor.clone());
                            }
                        }
                    }
                    for reexport_symbol in barrels.reexporters_of(current_file) {
                        if visited.insert(reexport_symbol.clone()) {
                            parents.insert(
                                reexport_symbol.clone(),
                                (current.clone(), EdgeKind::SymbolReexport),
                            );
                            queue.push_back(reexport_symbol.clone());
                        }
                    }
                }
                NodeId::Symbol {
                    file: barrel_file, ..
                } => {
                    if let Some(neighbors) = self.dependents_of_node(&current) {
                        for (neighbor, kind) in neighbors {
                            if visited.insert(neighbor.clone()) {
                                parents.insert(neighbor.clone(), (current.clone(), *kind));
                                queue.push_back(neighbor.clone());
                            }
                        }
                    }
                    if let Some(file_dependents) =
                        self.dependents_of_node(&NodeId::File(barrel_file.clone()))
                    {
                        for (neighbor, kind) in file_dependents {
                            if (*kind == EdgeKind::SymbolImportUnknown
                                || !is_barrel_import_edge(*kind))
                                && visited.insert(neighbor.clone())
                            {
                                parents.insert(neighbor.clone(), (current.clone(), *kind));
                                queue.push_back(neighbor.clone());
                            }
                        }
                    }
                }
                _ => {
                    if let Some(neighbors) = self.dependents_of_node(&current) {
                        for (neighbor, kind) in neighbors {
                            if visited.insert(neighbor.clone()) {
                                parents.insert(neighbor.clone(), (current.clone(), *kind));
                                queue.push_back(neighbor.clone());
                            }
                        }
                    }
                }
            }
        }

        (reachable, parents)
    }
}
