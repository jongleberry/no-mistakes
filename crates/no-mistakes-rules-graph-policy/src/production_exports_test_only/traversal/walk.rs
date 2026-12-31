use super::{namespace, CheckFactMap, Consumers, DepGraph, EdgeKind, NodeId, Path};
use no_mistakes_core::fx::{fx_set, FxHashSet};
use std::collections::VecDeque;

pub(in crate::production_exports_test_only) fn consumers(
    graph: &DepGraph,
    file: &Path,
    name: &str,
    alias: Option<&CheckFactMap>,
) -> Consumers {
    let start = NodeId::symbol(file, name);
    let mut visited: FxHashSet<(NodeId, bool)> = fx_set();
    let mut queue = VecDeque::from([(start.clone(), false)]);
    visited.insert((start, false));
    let mut result = Consumers::default();
    while let Some((node, typed)) = queue.pop_front() {
        let file = node
            .as_file()
            .expect("selector relay nodes have source files");
        if let Some(edges) = graph.dependents_of_node(&NodeId::file(file)) {
            for (importer, kind) in edges {
                if *kind == EdgeKind::SymbolImportUnknown {
                    let path = importer
                        .as_file()
                        .expect("unknown selector importers are files");
                    result
                        .unknown
                        .insert((path.to_path_buf(), NodeId::file(file)));
                }
            }
        }
        if !typed && alias.is_none() {
            result.exposed.insert(node.clone());
        }
        let Some(edges) = graph.dependents_of_node(&node) else {
            continue;
        };
        for (importer, kind) in edges {
            match kind {
                EdgeKind::SymbolImport | EdgeKind::SymbolTypeImport => {
                    let path = importer.as_file().expect("selector importers are files");
                    if let Some(facts) = alias {
                        match namespace::reads_alias(
                            graph,
                            facts,
                            path,
                            &node,
                            typed,
                            *kind == EdgeKind::SymbolTypeImport,
                        ) {
                            Some(true) => {
                                result.files.insert(path.to_path_buf());
                            }
                            Some(false) => {}
                            None => {
                                result.ambiguous.insert(path.to_path_buf());
                            }
                        }
                    } else if typed || *kind == EdgeKind::SymbolTypeImport {
                        result.typed.insert((path.to_path_buf(), node.clone()));
                    } else {
                        result.files.insert(path.to_path_buf());
                    }
                }
                EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport => {
                    if alias.is_some_and(|facts| namespace::shadows(facts, importer)) {
                        continue;
                    }
                    let typed = typed || *kind == EdgeKind::SymbolTypeReexport;
                    if visited.insert((importer.clone(), typed)) {
                        queue.push_back((importer.clone(), typed));
                    }
                }
                _ => {}
            }
        }
    }
    result
}
