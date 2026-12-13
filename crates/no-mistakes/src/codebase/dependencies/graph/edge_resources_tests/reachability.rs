use super::*;
use no_mistakes_invocation::RepoPath;

#[test]
fn eager_aggregate_initializers_create_edges_while_callable_members_stay_pruned() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "eager-aggregate-consumer.ts");
    let eager_object = RepoPath::resolve_os_path(&root, "resources/eager-object.txt");
    let eager_static = RepoPath::resolve_os_path(&root, "resources/eager-static-field.txt");
    let deferred = RepoPath::resolve_os_path(&root, "resources/eager-deferred-method.txt");
    let facts = collect_ts_facts(
        std::slice::from_ref(&consumer),
        TsFactPlan {
            function_calls: true,
            resources: true,
            ..TsFactPlan::default()
        },
    );
    let candidates = vec![
        consumer.clone(),
        eager_object.clone(),
        eager_static.clone(),
        deferred.clone(),
    ];
    let (edges, _, diagnostics) = collect_resource_edges(
        &root,
        std::slice::from_ref(&consumer),
        &facts,
        &candidates,
        &crate::codebase::analysis_session::PathInterner::new(),
    );

    assert!(diagnostics.is_empty());
    for eager in [eager_object, eager_static] {
        assert!(edges.contains(&(
            NodeId::file(consumer.clone()),
            NodeId::file(eager),
            EdgeKind::Resource,
        )));
    }
    assert!(!edges.contains(&(
        NodeId::file(consumer),
        NodeId::file(deferred),
        EdgeKind::Resource,
    )));
}

#[test]
fn resource_reachability_keeps_exported_member_scopes_and_resolves_top_level_dots() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "extractor-final-semantics.ts");
    for symbols in [false, true] {
        let facts = collect_ts_facts(
            std::slice::from_ref(&consumer),
            TsFactPlan {
                function_calls: true,
                resources: true,
                symbols,
                ..TsFactPlan::default()
            },
        );
        let file_facts = facts
            .get(&consumer)
            .expect("fixture source must produce TS facts");
        assert_eq!(file_facts.symbols.is_some(), symbols);
        let reachable = reachable_function_scopes(file_facts);
        assert!(file_facts
            .function_calls
            .iter()
            .any(|call| call.caller.is_none() && call.callee == "api.load"));
        assert!(file_facts
            .callable_scope_ids
            .iter()
            .any(|(id, scope)| scope == "api/load" && reachable.contains(id)));
        for scope in ["api/load", "Service/load"] {
            let call = file_facts
                .resource_calls
                .iter()
                .find(|call| call.function_scope.as_deref() == Some(scope))
                .expect("fixture contains a resource call in {scope}");
            assert!(resource_is_reachable(call, file_facts, &reachable));
        }
    }
}

#[test]
fn symbol_mode_does_not_widen_exported_aggregate_resource_reachability() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "exported-member-consumer.ts");
    let facts = collect_ts_facts(
        std::slice::from_ref(&consumer),
        TsFactPlan {
            function_calls: true,
            resources: true,
            symbols: true,
            ..TsFactPlan::default()
        },
    );
    let file_facts = facts
        .get(&consumer)
        .expect("fixture source must produce TS facts");
    assert!(file_facts.symbols.is_some());
    let reachable = reachable_function_scopes(file_facts);
    let direct = file_facts
        .resource_calls
        .iter()
        .find(|call| call.function_scope.as_deref() == Some("api/load"))
        .expect("fixture contains a direct exported member resource");
    assert!(resource_is_reachable(direct, file_facts, &reachable));
    let nested = file_facts
        .resource_calls
        .iter()
        .find(|call| call.function_scope.as_deref() == Some("api/load/unused"))
        .expect("fixture contains an uncalled nested helper resource");
    assert!(!resource_is_reachable(nested, file_facts, &reachable));

    let nested_member = file_facts
        .resource_calls
        .iter()
        .find(|call| call.function_scope.as_deref() == Some("api/nested/load"))
        .expect("fixture contains a nested exported aggregate member resource");
    assert!(resource_is_reachable(nested_member, file_facts, &reachable));

    let nested_target = RepoPath::resolve_os_path(&root, "resources/exported-object-nested.txt");
    let unused_target = RepoPath::resolve_os_path(&root, "resources/exported-object-unused.txt");
    let (edges, _, diagnostics) = collect_resource_edges(
        &root,
        std::slice::from_ref(&consumer),
        &facts,
        &[nested_target.clone(), unused_target.clone()],
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert!(diagnostics.is_empty());
    assert!(edges.contains(&(
        NodeId::file(consumer.clone()),
        NodeId::file(nested_target),
        EdgeKind::Resource,
    )));
    assert!(!edges.iter().any(
        |edge| matches!(&edge.1, NodeId::File(path) if path.as_ref() == unused_target.as_path())
    ));
}

#[test]
fn generic_default_resource_roots_do_not_depend_on_symbol_collection() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    for (source, scope) in [
        ("exported-default-direct.ts", "default"),
        ("exported-default-wrapped.ts", "default"),
        ("exported-default-named-class.ts", "Service/load"),
        ("exported-default-anonymous-class.ts", "default/load"),
    ] {
        let consumer = RepoPath::resolve_os_path(&root, source);
        for symbols in [false, true] {
            let facts = collect_ts_facts(
                std::slice::from_ref(&consumer),
                TsFactPlan {
                    function_calls: true,
                    resources: true,
                    symbols,
                    ..TsFactPlan::default()
                },
            );
            let file_facts = facts
                .get(&consumer)
                .expect("fixture source must produce TS facts");
            assert_eq!(file_facts.symbols.is_some(), symbols);
            let reachable = reachable_function_scopes(file_facts);
            let call = file_facts
                .resource_calls
                .iter()
                .find(|call| call.function_scope.as_deref() == Some(scope))
                .expect("default export must use the matching resource scope");
            assert!(resource_is_reachable(call, file_facts, &reachable));
        }
    }
}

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
