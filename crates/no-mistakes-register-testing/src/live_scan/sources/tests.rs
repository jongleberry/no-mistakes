use super::{
    fx_map, record, site_source_node, CallableId, FxHashSet, Index, NodeId, ResolvedCallSite,
};
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;

fn site(file: &str, name: Option<&str>, id: Option<u32>) -> ResolvedCallSite {
    ResolvedCallSite {
        file: file.into(),
        caller: name.map(str::to_owned),
        caller_id: id.map(CallableId),
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "scan".into(),
        target: ResolvedCallTarget::Unknown,
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node: None,
    }
}

fn reached(site: &ResolvedCallSite) -> FxHashSet<NodeId> {
    std::iter::once(site_source_node(site)).collect()
}

#[test]
fn disjoint_occurrences_share_one_caller_and_filter_each_file_once() {
    let first = "/repo/a.mts";
    let second = "/repo/b.mts";
    let sites = [
        site(first, None, None),
        site(first, Some("run"), Some(1)),
        site(first, Some("run"), Some(2)),
        site(first, Some("run"), None),
        site(first, Some("inner"), Some(1)),
        site(first, Some("run"), Some(1)),
        site(second, Some("run"), Some(1)),
    ];
    let mut filtered = Vec::new();
    let index = Index::new(&sites, |path| {
        filtered.push(path.to_owned());
        path == Path::new(first)
    });
    assert_eq!(filtered, [Path::new(first), Path::new(second)]);
    assert_eq!(index.nodes.len(), 6);
    let mut group = index.active(&reached(&sites[1]));
    assert!(std::ptr::eq(group.node(1), group.node(5)));
    assert!(index.callers.get().is_none());
    let callers = group.callers(&sites);
    assert_eq!(
        callers[Path::new(first)][&CallableId(1)],
        site_source_node(&sites[1])
    );
    for (i, call) in sites.iter().enumerate() {
        assert_eq!(group.node(i), &site_source_node(call));
        assert_eq!(group.selected(i), matches!(i, 1 | 5));
    }

    let next = index.active(&reached(&sites[2]));
    assert!(std::ptr::eq(callers, next.callers(&sites)));
    group.extend(&reached(&sites[0]));
    group.extend(&reached(&sites[6]));
    assert!(group.selected(0));
    assert!(group.selected(1));
    assert!(group.reachable(6));
    assert!(!group.selected(6));
    assert!(next.selected(2));
    assert!(!next.selected(1));
    assert!(!next.selected(0));
    assert!(!next.reachable(6));
}

#[test]
fn ownership_keeps_the_last_source_or_projected_target_for_a_callable_id() {
    let file = "/repo/a.mts";
    let source = site_source_node(&site(file, Some("outer"), Some(1)));
    let target = site_source_node(&site(file, Some("inner"), Some(1)));
    let mut owners = fx_map();
    for node in [&source, &source, &target, &NodeId::file(file)] {
        record(&mut owners, node);
    }
    assert_eq!(owners[Path::new(file)][&1], target);
}
