use super::{is_barrel_import_edge, BarrelReexportIndex, DepGraph, EdgeKind, NodeId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

pub type ReverseBfsPaths = Vec<(NodeId, Vec<EdgeKind>)>;
pub type ReverseBfsParents = HashMap<NodeId, (NodeId, EdgeKind)>;

fn enqueue(visited: &mut HashSet<NodeId>, queue: &mut VecDeque<NodeId>, node: NodeId) {
    if visited.insert(node.clone()) {
        queue.push_back(node);
    }
}

impl DepGraph {
    /// Forward reachability from `starts` that narrows pure barrel re-exports
    /// to the exports actually imported by consumers.
    pub fn barrel_aware_reachable_files(&self, starts: &[NodeId]) -> HashSet<PathBuf> {
        let barrels = self.barrel_reexport_index();
        let mut queue = VecDeque::new();
        let mut visited: HashSet<NodeId> = HashSet::new();
        let mut files: HashSet<PathBuf> = HashSet::new();
        for start in starts {
            enqueue(&mut visited, &mut queue, start.clone());
        }
        while let Some(current) = queue.pop_front() {
            if let Some(path) = current.as_file() {
                files.insert(path.to_path_buf());
            }
            match &current {
                NodeId::File(current_file) => {
                    for (neighbor, kind) in
                        self.dependencies_of_node(&current).into_iter().flatten()
                    {
                        if *kind == EdgeKind::SymbolImportUnknown {
                            continue;
                        }
                        if let NodeId::File(target_file) = neighbor {
                            if is_barrel_import_edge(*kind)
                                && barrels.is_pure_reexport(current_file, target_file)
                            {
                                continue;
                            }
                            let expand = !is_barrel_import_edge(*kind)
                                || barrels.triggers_fallback(current_file, target_file);
                            if expand {
                                for sym in barrels.barrel_reexport_symbols(target_file) {
                                    enqueue(&mut visited, &mut queue, sym.clone());
                                }
                            }
                        }
                        enqueue(&mut visited, &mut queue, neighbor.clone());
                    }
                }
                NodeId::Symbol { file, .. } => {
                    let mut has_reexport = false;
                    for (neighbor, kind) in
                        self.dependencies_of_node(&current).into_iter().flatten()
                    {
                        if matches!(
                            kind,
                            EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport
                        ) {
                            has_reexport = true;
                            enqueue(&mut visited, &mut queue, neighbor.clone());
                        } else if *kind == EdgeKind::HttpCall {
                            enqueue(&mut visited, &mut queue, neighbor.clone());
                        }
                    }
                    for intermediate in barrels.intermediate_barrels_for(&current) {
                        enqueue(&mut visited, &mut queue, NodeId::File(intermediate.clone()));
                    }
                    if !has_reexport {
                        enqueue(&mut visited, &mut queue, NodeId::File(file.clone()));
                    }
                }
                _ => {
                    for (neighbor, _) in self.dependencies_of_node(&current).into_iter().flatten() {
                        enqueue(&mut visited, &mut queue, neighbor.clone());
                    }
                }
            }
        }
        files
    }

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
                    for (neighbor, kind) in self.dependents_of_node(&current).into_iter().flatten()
                    {
                        if *kind == EdgeKind::SymbolImportUnknown {
                            continue;
                        }
                        if is_barrel_import_edge(*kind) {
                            if let NodeId::File(barrel_file) = neighbor {
                                if barrels.is_pure_reexport(barrel_file, current_file)
                                    && !self.is_barrel_initialization_edge(
                                        barrel_file,
                                        current_file,
                                        *kind,
                                    )
                                {
                                    continue;
                                }
                            }
                        }
                        if visited.insert(neighbor.clone()) {
                            parents.insert(neighbor.clone(), (current.clone(), *kind));
                            queue.push_back(neighbor.clone());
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
                    for (neighbor, kind) in self.dependents_of_node(&current).into_iter().flatten()
                    {
                        if visited.insert(neighbor.clone()) {
                            parents.insert(neighbor.clone(), (current.clone(), *kind));
                            queue.push_back(neighbor.clone());
                        }
                    }
                    for (neighbor, kind) in self
                        .dependents_of_node(&NodeId::File(barrel_file.clone()))
                        .into_iter()
                        .flatten()
                    {
                        if *kind == EdgeKind::SymbolImportUnknown {
                            continue;
                        }
                        let should_follow = if is_barrel_import_edge(*kind) {
                            matches!(
                                neighbor,
                                NodeId::File(importer)
                                    if barrels.triggers_fallback(importer, barrel_file)
                            )
                        } else {
                            true
                        };
                        if should_follow && visited.insert(neighbor.clone()) {
                            parents.insert(neighbor.clone(), (current.clone(), *kind));
                            queue.push_back(neighbor.clone());
                        }
                    }
                }
                _ => {
                    for (neighbor, kind) in self.dependents_of_node(&current).into_iter().flatten()
                    {
                        if visited.insert(neighbor.clone()) {
                            parents.insert(neighbor.clone(), (current.clone(), *kind));
                            queue.push_back(neighbor.clone());
                        }
                    }
                }
            }
        }
        (reachable, parents)
    }
}
