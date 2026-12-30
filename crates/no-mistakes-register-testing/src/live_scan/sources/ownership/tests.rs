use super::super::{site_source_node, tests::site, CallableId, FxHashSet, Index};
use super::*;

fn node(file: &str, name: &str) -> NodeId {
    NodeId::callable(file, name, CallableId(1))
}

#[test]
fn ownership_keeps_the_last_source_or_projected_target_for_a_callable_id() {
    let file = "/repo/a.mts";
    let other = "/repo/b.mts";
    let mut sites = [
        site(other, Some("outer"), Some(1)),
        site(file, Some("inner"), Some(1)),
        site(file, Some("later"), Some(1)),
        site(other, None, None),
    ];
    sites[0].target_node = Some(node(file, "early"));
    sites[1].target_node = Some(node(file, "middle"));
    sites[2].target_node = Some(node(file, "last"));
    sites[3].target_node = Some(NodeId::file(file));

    let index = Index::new(&sites, |_| false);
    let calls = TestRuntimeCalls::default();
    let active = index.active(&FxHashSet::default());
    let first = Nodes::Projected {
        active: &active,
        sites: &sites,
        calls: &calls,
        changes: Changes::new(),
    };
    assert!(index.owners.get().is_none());
    let path = Path::new(file);
    // Unreachable, filtered sites still supply parameter identity. A later
    // source overrides earlier targets and its target in turn overrides it.
    assert!(!active.selected(2));
    assert_eq!(first.get(path, 1), sites[2].target_node.as_ref());
    assert_eq!(
        first.get(Path::new(other), 1),
        Some(&site_source_node(&sites[0]))
    );
    assert_eq!(first.get(path, 2), None);
    let table = index.owners.get().unwrap();
    assert_eq!(table[path][&1], [2]);

    let replacement = node(file, "redirect");
    let final_target = node(file, "final");
    let mut changes = Changes::new();
    changes.record(2, &replacement);
    changes.record(2, &final_target);
    let group = index.active(&FxHashSet::default());
    let second = Nodes::Projected {
        active: &group,
        sites: &sites,
        calls: &calls,
        changes,
    };
    assert_eq!(second.get(path, 1), Some(&final_target));
    assert_eq!(first.get(path, 1), sites[2].target_node.as_ref());
    // A second group reuses the same positions, including their backing buffer.
    assert!(std::ptr::eq(
        table[path][&1].as_ptr(),
        group.owner_positions(&sites)[path][&1].as_ptr()
    ));
}

#[test]
fn suppressed_last_target_falls_back_in_order_until_a_redirect_wins() {
    let file = "/repo/a.mts";
    let path = Path::new(file);
    let mut sites = [
        site(file, Some("source"), Some(1)),
        site(file, None, None),
        site(file, Some("other"), Some(2)),
        site(file, None, None),
    ];
    sites[1].target_node = Some(node(file, "prior"));
    sites[3].target_node = Some(node(file, "latest"));
    let index = Index::new(&sites, |_| true);
    let group = index.active(&FxHashSet::default());
    let table = group.owner_positions(&sites);
    let wanted = (path, 1);
    assert_eq!(table[path][&1], [0, 1, 3]);

    let new_target = node(file, "new");
    let new_file = node("/repo/new.mts", "injected");
    let mut changes = Changes::new();
    let mut visited = Vec::new();
    assert_eq!(
        changes.winner(table, wanted, |i| {
            visited.push(i);
            if i == 3 {
                None
            } else {
                sites[i].target_node.as_ref()
            }
        }),
        sites[1].target_node.as_ref()
    );
    assert_eq!(visited, [3, 1]);

    changes.record(2, &new_target);
    changes.record(2, &new_file);
    assert_eq!(
        changes.winner(table, wanted, |i| sites[i].target_node.as_ref()),
        sites[3].target_node.as_ref()
    );
    visited.clear();
    assert_eq!(
        changes.winner(table, wanted, |i| {
            visited.push(i);
            None
        }),
        Some(&new_target)
    );
    assert_eq!(visited, [3]);
    assert_eq!(
        changes.winner(table, (Path::new("/repo/new.mts"), 1), |_| unreachable!()),
        Some(&new_file)
    );
}
