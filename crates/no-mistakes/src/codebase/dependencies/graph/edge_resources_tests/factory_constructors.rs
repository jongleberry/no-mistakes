use super::*;
use no_mistakes_invocation::RepoPath;

#[test]
fn factory_constructor_unknown_calls_preserve_helpers_without_unlocking_unconstructed_siblings() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "factory-constructor-mixed.ts");
    let active_target = RepoPath::resolve_os_path(&root, "resources/eager-object.txt");
    let helper_target = RepoPath::resolve_os_path(&root, "resources/eager-static-field.txt");
    let dynamic_method_target = RepoPath::resolve_os_path(&root, "resources/button.txt");
    let dynamic_helper_target = RepoPath::resolve_os_path(&root, "resources/page.txt");
    let static_member_target = RepoPath::resolve_os_path(&root, "resources/url.txt");
    let unused_accessor_target =
        RepoPath::resolve_os_path(&root, "resources/eager-deferred-method.txt");
    let unused_ctor_target =
        RepoPath::resolve_os_path(&root, "resources/exported-object-unused.txt");
    let unused_method_target =
        RepoPath::resolve_os_path(&root, "resources/exported-default-nested-unused.txt");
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
            dynamic_method_target.clone(),
            dynamic_helper_target.clone(),
            static_member_target.clone(),
            unused_accessor_target.clone(),
            unused_ctor_target.clone(),
            unused_method_target.clone(),
        ],
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    for expected in [
        active_target,
        helper_target,
        dynamic_method_target,
        dynamic_helper_target,
        static_member_target,
    ] {
        assert!(
            edges.contains(&(
                NodeId::file(consumer.clone()),
                NodeId::file(expected.clone()),
                EdgeKind::Resource,
            )),
            "expected resource edge for {}",
            expected.display()
        );
    }
    for excluded in [
        unused_accessor_target,
        unused_ctor_target,
        unused_method_target,
    ] {
        assert!(
            !edges.contains(&(
                NodeId::file(consumer.clone()),
                NodeId::file(excluded.clone()),
                EdgeKind::Resource,
            )),
            "unexpected resource edge for {}",
            excluded.display()
        );
    }
    let diagnostic_lines: Vec<usize> = diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(diagnostic_lines, vec![5, 10, 21, 25, 39]);
}

#[test]
fn factory_constructor_dynamic_new_preserves_sibling_class_resources_and_diagnostics() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "factory-constructor-dynamic-new.ts");
    let active_target = RepoPath::resolve_os_path(&root, "resources/eager-object.txt");
    let sibling_target = RepoPath::resolve_os_path(&root, "resources/eager-deferred-method.txt");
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
            sibling_target.clone(),
        ],
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    for expected in [active_target, sibling_target] {
        assert!(edges.contains(&(
            NodeId::file(consumer.clone()),
            NodeId::file(expected),
            EdgeKind::Resource,
        )));
    }
    let diagnostic_lines: Vec<usize> = diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(diagnostic_lines, vec![5]);
}
