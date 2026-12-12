use super::{is_barrel_import_edge, DepGraph, EdgeKind, NodeId};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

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
}
