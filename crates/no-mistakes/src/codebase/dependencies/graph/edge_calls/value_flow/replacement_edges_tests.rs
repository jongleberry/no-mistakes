use super::*;

fn occurrence(offset: u32, target: &str) -> ResolvedCallSite {
    let file: std::sync::Arc<std::path::Path> =
        std::sync::Arc::from(std::path::Path::new("/fixture/edge-multiplicity.mts"));
    ResolvedCallSite {
        extras: None,
        file: std::sync::Arc::clone(&file),
        caller: None,
        caller_id: None,
        line: 1,
        offset,
        invocation: InvocationKind::Call,
        source_callee: "original".into(),
        target: ResolvedCallTarget::RepositoryFunction {
            file: std::sync::Arc::clone(&file),
            scope: target.into(),
        },
        target_node: Some(Box::new(NodeId::symbol(file.as_ref(), target))),
    }
}
#[test]
fn replacing_one_physical_call_keeps_other_call_and_implicit_edge() {
    let base = [occurrence(10, "original"), occurrence(20, "original")];
    let sites = [occurrence(10, "replacement"), base[1].clone()];
    let source = NodeId::file(base[0].file.as_ref());
    let original = *base[0].target_node.clone().unwrap();
    let replacement = *sites[0].target_node.clone().unwrap();
    // Two source calls plus an implicit constructor Call with equal endpoints.
    let mut edges = vec![(source.clone(), original.clone(), EdgeKind::Call); 3];
    let updates = sites.iter().take(1).map(|site| (base[0].target_nodes(), site));
    replace_call_edges(&mut edges, updates, |_| source.clone());
    assert_eq!(
        edges
            .iter()
            .filter(|(_, target, kind)| target == &original && *kind == EdgeKind::Call)
            .count(),
        2
    );
    assert_eq!(
        edges
            .iter()
            .filter(|(_, target, kind)| target == &replacement && *kind == EdgeKind::Call)
            .count(),
        1
    );
}
#[test]
fn unknown_replacement_removes_only_the_refined_physical_edge() {
    let base = [occurrence(10, "original"), occurrence(20, "original")];
    let mut sites = base.clone();
    sites[0].target = ResolvedCallTarget::Unknown;
    sites[0].target_node = None;
    let source = NodeId::file(base[0].file.as_ref());
    let original = *base[0].target_node.clone().unwrap();
    let mut edges = vec![(source.clone(), original.clone(), EdgeKind::Call); 2];
    let updates = sites.iter().take(1).map(|site| (base[0].target_nodes(), site));
    replace_call_edges(&mut edges, updates, |_| source.clone());
    assert_eq!(edges, [(source, original, EdgeKind::Call)]);
}
