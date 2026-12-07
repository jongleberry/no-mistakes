use super::super::{EdgeKind, FileNode, NodeId};
use super::BarrelReexportIndex;
use crate::fx::{fx_map, FxHashMap};
use std::path::PathBuf;

fn file_node(path: &str) -> NodeId {
    NodeId::file(PathBuf::from(path))
}

fn sym_node(path: &str, name: &str) -> NodeId {
    NodeId::symbol(PathBuf::from(path), name.to_string())
}

#[test]
fn barrel_index_distinguishes_pure_reexports_from_direct_and_unknown_consumers() {
    let root = PathBuf::from("/repo");
    let barrel = "/repo/http/index.ts";
    let orders = "/repo/http/orders.ts";
    let users = "/repo/http/users.ts";
    let mixed = "/repo/http/mixed.ts";
    let unknown_consumer = "/repo/app/legacy.ts";
    let orders_spec = "/repo/e2e/orders.spec.ts";

    let mut forward: FxHashMap<NodeId, Vec<(NodeId, EdgeKind)>> = fx_map();
    let mut reverse: FxHashMap<NodeId, Vec<(NodeId, EdgeKind)>> = fx_map();
    let edges = vec![
        (file_node(barrel), file_node(orders), EdgeKind::Import),
        (file_node(barrel), file_node(users), EdgeKind::Import),
        (file_node(barrel), file_node(mixed), EdgeKind::Import),
        (
            sym_node(barrel, "ordersApi"),
            sym_node(orders, "ordersApi"),
            EdgeKind::SymbolReexport,
        ),
        (
            sym_node(barrel, "usersApi"),
            sym_node(users, "usersApi"),
            EdgeKind::SymbolReexport,
        ),
        (
            sym_node(barrel, "mixedApi"),
            sym_node(mixed, "mixedApi"),
            EdgeKind::SymbolReexport,
        ),
        (
            file_node(barrel),
            sym_node(mixed, "mixedApi"),
            EdgeKind::SymbolImport,
        ),
        (file_node(orders_spec), file_node(barrel), EdgeKind::Import),
        (
            file_node(orders_spec),
            sym_node(barrel, "ordersApi"),
            EdgeKind::SymbolImport,
        ),
        (
            file_node(unknown_consumer),
            file_node(barrel),
            EdgeKind::SymbolImportUnknown,
        ),
    ];
    for (from, to, kind) in edges {
        forward
            .entry(from.clone())
            .or_default()
            .push((to.clone(), kind));
        reverse.entry(to).or_default().push((from, kind));
    }

    let graph = super::super::test_support::from_typed_maps(root, forward, reverse);
    let index = BarrelReexportIndex::from_graph(&graph);
    assert!(!index.is_empty());
    let barrel_fn = FileNode::new(PathBuf::from(barrel).into());
    let orders_fn = FileNode::new(PathBuf::from(orders).into());
    let users_fn = FileNode::new(PathBuf::from(users).into());
    let mixed_fn = FileNode::new(PathBuf::from(mixed).into());

    assert!(index.is_pure_reexport(&barrel_fn, &orders_fn));
    assert!(index.is_pure_reexport(&barrel_fn, &users_fn));
    assert!(!index.is_pure_reexport(&barrel_fn, &mixed_fn));
    assert_eq!(
        index.reexporters_of(&orders_fn),
        &[sym_node(barrel, "ordersApi")]
    );

    let from_orders_spec = graph.barrel_aware_reachable_files(&[file_node(orders_spec)]);
    assert!(from_orders_spec.contains(&PathBuf::from(orders)));
    assert!(!from_orders_spec.contains(&PathBuf::from(users)));

    let from_unknown = graph.barrel_aware_reachable_files(&[file_node(unknown_consumer)]);
    assert!(from_unknown.contains(&PathBuf::from(orders)));
    assert!(from_unknown.contains(&PathBuf::from(users)));
}
