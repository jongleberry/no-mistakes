use super::*;
use no_mistakes_invocation::RepoPath;

#[test]
fn factory_constructor_without_unknown_calls_narrows_out_unconstructed_siblings() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "factory-constructor-narrow.ts");
    let active_target = RepoPath::resolve_os_path(&root, "resources/eager-object.txt");
    let helper_target = RepoPath::resolve_os_path(&root, "resources/eager-static-field.txt");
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
            unused_accessor_target.clone(),
            unused_ctor_target.clone(),
            unused_method_target.clone(),
        ],
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    for expected in [active_target, helper_target] {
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
    assert_eq!(diagnostic_lines, vec![5, 11]);
}

#[test]
fn factory_constructor_unknown_call_keeps_file_wide_sibling_resources_and_diagnostics() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "factory-constructor-unknown-sibling.ts");
    let active_target = RepoPath::resolve_os_path(&root, "resources/eager-object.txt");
    let method_target = RepoPath::resolve_os_path(&root, "resources/button.txt");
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
            method_target.clone(),
            sibling_target.clone(),
        ],
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    for expected in [active_target, method_target, sibling_target] {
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
    let diagnostic_lines: Vec<usize> = diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(diagnostic_lines, vec![5, 18, 22]);
}

#[test]
fn uncalled_closure_reachability_skips_uncalled_closures_and_keeps_counterexamples() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "uncalled-closure-reachability.ts");
    let skipped_a = RepoPath::resolve_os_path(&root, "resources/exported-object-unused.txt");
    let skipped_b =
        RepoPath::resolve_os_path(&root, "resources/exported-default-nested-unused.txt");
    let skipped_c = RepoPath::resolve_os_path(&root, "resources/eager-deferred-method.txt");
    let kept_return = RepoPath::resolve_os_path(&root, "resources/eager-object.txt");
    let kept_array = RepoPath::resolve_os_path(&root, "resources/eager-static-field.txt");
    let kept_callback = RepoPath::resolve_os_path(&root, "resources/button.txt");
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
            skipped_a.clone(),
            skipped_b.clone(),
            skipped_c.clone(),
            kept_return.clone(),
            kept_array.clone(),
            kept_callback.clone(),
        ],
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    for expected in [kept_return, kept_array, kept_callback] {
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
    for excluded in [skipped_a, skipped_b, skipped_c] {
        assert!(
            !edges.contains(&(
                NodeId::file(consumer.clone()),
                NodeId::file(excluded.clone()),
                EdgeKind::Resource,
            )),
            "unexpected resource edge for uncalled closure target {}",
            excluded.display()
        );
    }
    assert!(
        diagnostics.is_empty(),
        "unexpected dynamic diagnostic from uncalled closure: {diagnostics:?}"
    );

    let iife_consumer = RepoPath::resolve_os_path(&root, "iife-closure-reachability.ts");
    let kept_iife = RepoPath::resolve_os_path(&root, "resources/page.txt");
    let iife_facts = collect_ts_facts(
        std::slice::from_ref(&iife_consumer),
        TsFactPlan {
            function_calls: true,
            resources: true,
            ..TsFactPlan::default()
        },
    );
    let (iife_edges, _, _) = collect_resource_edges(
        &root,
        std::slice::from_ref(&iife_consumer),
        &iife_facts,
        &[iife_consumer.clone(), kept_iife.clone()],
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert!(iife_edges.contains(&(
        NodeId::file(iife_consumer),
        NodeId::file(kept_iife),
        EdgeKind::Resource,
    )));
}
