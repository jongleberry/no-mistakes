use super::*;
use no_mistakes_invocation::RepoPath;

#[test]
fn factory_constructor_unknown_calls_do_not_unlock_unconstructed_sibling_classes() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "factory-constructor-mixed.ts");
    let active_target = RepoPath::resolve_os_path(&root, "resources/eager-object.txt");
    let helper_target = RepoPath::resolve_os_path(&root, "resources/eager-static-field.txt");
    let unused_target = RepoPath::resolve_os_path(&root, "resources/eager-deferred-method.txt");
    let facts = collect_ts_facts(
        std::slice::from_ref(&consumer),
        TsFactPlan {
            function_calls: true,
            resources: true,
            ..TsFactPlan::default()
        },
    );
    let (edges, _, diagnostics) = collect_resource_edges(
        &root,
        std::slice::from_ref(&consumer),
        &facts,
        &[
            consumer.clone(),
            active_target.clone(),
            helper_target.clone(),
            unused_target.clone(),
        ],
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    for expected in [active_target, helper_target] {
        assert!(edges.contains(&(
            NodeId::file(consumer.clone()),
            NodeId::file(expected),
            EdgeKind::Resource,
        )));
    }
    assert!(!edges.contains(&(
        NodeId::file(consumer),
        NodeId::file(unused_target),
        EdgeKind::Resource,
    )));
    let diagnostic_lines: Vec<usize> = diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(diagnostic_lines, vec![5, 12]);
}
