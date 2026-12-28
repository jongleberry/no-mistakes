// cspell:ignore fstring
use super::{fixture, paths, plan, query, selected, Value, DEFAULT};

#[test]
fn python_clients_trace_templates_and_report_only_unresolved_urls() {
    let root = fixture("python-fstring-clients");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false, "{report}");
    let tests = [
        "app/test_annotated.py",
        "app/test_attribute.py",
        "app/test_case.py",
        "app/test_dynamic.py",
        "app/test_inline.py",
        "app/test_ipv4.py",
        "app/test_ipv6.py",
        "app/test_join.py",
        "app/test_literal.py",
        "app/test_liveservertestcase.py",
        "app/test_local.py",
        "app/test_override.py",
        "app/test_port.py",
        "app/test_profiles.py",
        "app/test_session.py",
        "app/test_simpletestcase.py",
        "app/test_transactiontestcase.py",
        "app/test_unknown_override.py",
    ];
    assert_eq!(selected(&report), tests);
    let warnings = report["warnings"].as_array().unwrap();
    let gaps: Vec<_> = warnings
        .iter()
        .filter(|w| w["type"] == "python-http-unresolved")
        .map(|w| format!("{}:{}", w["file"].as_str().unwrap(), w["line"]))
        .collect();
    insta::assert_debug_snapshot!("python_http_gaps", gaps);
    let mut callers = vec!["app/client.py"];
    callers.extend(tests);
    assert_eq!(
        paths(&root, DEFAULT, "dependents", "app/routes.py"),
        callers
    );
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    let calls: Vec<_> = links
        .iter()
        .filter(|edge| edge["kind"] == "client-call")
        .map(|edge| {
            format!(
                "{} -> {}",
                edge["from"].as_str().unwrap(),
                edge["to"].as_str().unwrap()
            )
        })
        .collect();
    insta::assert_debug_snapshot!("python_http_calls", calls);
    // Direct module literals keep the server report’s existing test exclusion.
    for caller in callers
        .into_iter()
        .filter(|file| *file != "app/test_literal.py")
    {
        assert!(
            links.iter().any(|edge| edge["kind"] == "client-call"
                && edge["from"] == caller
                && edge["to"] == "/users/<str:id>/edit"),
            "{edges}"
        );
    }
    assert!(links
        .iter()
        .all(|edge| edge["from"] != "app/test_literal.py"
            && edge["from"] != "app/test_control.py"
            && edge["from"] != "app/test_unknown.py"));
}

#[test]
fn python_template_only_edges_keep_existing_package_fallback() {
    let root = fixture("python-fstring-clients");
    for (route, clients) in [
        ("app/flask_routes.py", vec!["app/test_flask.py"]),
        (
            "app/fastapi_routes.py",
            vec!["app/test_profiles.py", "app/test_session.py"],
        ),
    ] {
        assert_eq!(paths(&root, DEFAULT, "dependents", route), clients);
        let report = plan(&root, DEFAULT, route, &[]);
        assert_eq!(report["fallback_triggered"], true, "{report}");
        assert!(
            selected(&report).contains(&"app/test_control.py"),
            "{report}"
        );
    }
}

#[test]
fn python_formatted_clients_keep_candidates_and_report_unknown_destinations() {
    let root = fixture("python-formatted-clients");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    let expected = [
        "app/test_class.py",
        "app/test_host.py",
        "app/test_imported.py",
        "app/test_instance.py",
        "app/test_left.py",
        "app/test_literal.py",
        "app/test_mapping.py",
        "app/test_middle.py",
        "app/test_module.py",
        "app/test_named.py",
        "app/test_numbered.py",
        "app/test_partial.py",
        "app/test_positional.py",
        "app/test_right.py",
        "app/test_single.py",
        "app/test_tuple.py",
    ];
    assert_eq!(selected(&report), expected);
    assert_eq!(
        paths(&root, DEFAULT, "dependents", "app/routes.py"),
        expected
    );
    let gaps: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["type"] == "python-http-unresolved")
        .map(|w| (w["file"].as_str().unwrap(), w["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        gaps,
        [
            ("app/test_host.py", 5),
            ("app/test_left.py", 4),
            ("app/test_override.py", 12),
            ("app/test_unknown.py", 4)
        ]
    );
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    for route in ["/users/<str:id>/edit", "/users/current/edit"] {
        let callers: Vec<_> = links
            .iter()
            .filter(|edge| edge["kind"] == "client-call" && edge["to"] == route)
            .map(|edge| edge["from"].as_str().unwrap())
            .collect();
        let candidates: Vec<_> = expected
            .iter()
            .copied()
            .filter(|file| {
                *file != "app/test_literal.py"
                    && !(route.contains("current") && *file == "app/test_left.py")
            })
            .collect();
        assert_eq!(callers, candidates, "{route}");
    }
}

#[test]
fn python_route_decorators_are_not_client_calls() {
    let root = fixture("issue-10084");
    let report = plan(&root, DEFAULT, "app/api.py", &[]);
    assert!(report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| warning["type"] != "python-http-unresolved"));
}

#[test]
fn python_request_values_follow_reaching_assignments() {
    let root = fixture("python-request-values");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        selected(&report),
        [
            "app/test_append.py",
            "app/test_branch.py",
            "app/test_choice.py",
            "app/test_constant.py",
            "app/test_control.py",
            "app/test_format.py",
            "app/test_formatted.py",
            "app/test_inline.py",
            "app/test_literal.py",
            "app/test_loop.py",
            "app/test_map.py",
            "app/test_missing.py",
            "app/test_partial.py",
            "app/test_percent.py",
            "app/test_plain.py",
            "app/test_plus.py",
            "app/test_prefix.py",
            "app/test_relative.py",
            "app/test_stored_map.py",
        ]
    );
    let gaps: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["type"] == "python-http-unresolved")
        .map(|w| w["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        gaps,
        [
            "app/test_fixture.py",
            "app/test_loop.py",
            "app/test_missing.py",
            "app/test_opaque.py",
            "app/test_parameter.py",
            "app/test_partial.py",
            "app/test_prefix.py",
            "app/test_prefix_f.py",
            "app/test_setup.py",
            "app/test_unknown.py",
        ]
    );
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    let routes: Vec<_> = links
        .iter()
        .filter(|e| e["kind"] == "client-call" && e["from"] == "app/test_branch.py")
        .map(|e| e["to"].as_str().unwrap())
        .collect();
    assert_eq!(routes, ["/health", "/users/<str:id>/edit"]);
}

#[test]
fn python_request_flow_keeps_clients_and_reaching_urls() {
    let root = fixture("python-request-flow");
    let expected = [
        "app/test_async_for.py",
        "app/test_class.py",
        "app/test_comprehension.py",
        "app/test_delete.py",
        "app/test_else.py",
        "app/test_factory.py",
        "app/test_finally.py",
        "app/test_for.py",
        "app/test_handler.py",
        "app/test_inline.py",
        "app/test_match.py",
        "app/test_match_partial.py",
        "app/test_module.py",
        "app/test_nested.py",
        "app/test_reconnect.py",
        "app/test_star.py",
        "app/test_suppressed.py",
        "app/test_try.py",
        "app/test_tuple.py",
        "app/test_while.py",
        "app/test_with.py",
    ];
    for route in ["app/control.py", "app/routes.py"] {
        let report = plan(&root, DEFAULT, route, &[]);
        assert_eq!(report["fallback_triggered"], false);
        assert_eq!(selected(&report), expected, "{route}");
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .all(|warning| warning["type"] != "python-http-unresolved"),
            "{report}"
        );
    }
    let other = plan(&root, DEFAULT, "app/other.py", &[]);
    assert_eq!(
        selected(&other),
        [
            "app/test_else.py",
            "app/test_finally.py",
            "app/test_handler.py",
            "app/test_inline.py",
            "app/test_match.py",
            "app/test_match_partial.py",
            "app/test_star.py",
            "app/test_suppressed.py",
            "app/test_try.py",
        ]
    );
}

#[test]
fn python_branch_joins_keep_only_reaching_requests() {
    let root = fixture("python-branch-joins");
    let routes = plan(&root, DEFAULT, "app/routes.py", &[]);
    let control = plan(&root, DEFAULT, "app/control.py", &[]);
    let data = plan(&root, DEFAULT, "app/data.json", &[]);
    let other = plan(&root, DEFAULT, "app/other.py", &[]);
    for report in [&routes, &control, &data, &other] {
        assert_eq!(report["fallback_triggered"], false, "{report}");
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .all(|w| w["type"] != "python-http-unresolved"),
            "{report}"
        );
    }
    let callers = [
        "app/test_bases.py",
        "app/test_created.py",
        "app/test_delete.py",
        "app/test_except.py",
        "app/test_finally.py",
        "app/test_if.py",
        "app/test_import.py",
        "app/test_inline.py",
        "app/test_long_try.py",
        "app/test_long_with.py",
        "app/test_match.py",
        "app/test_prefix.py",
        "app/test_return.py",
        "app/test_skip.py",
        "app/test_url.py",
        "app/test_with.py",
    ];
    let mut expected = callers.to_vec();
    expected.push("app/test_direct.py");
    expected.sort_unstable();
    assert_eq!(selected(&routes), expected);
    let mut inline = callers.to_vec();
    inline.extend([
        "app/test_control_import.py",
        "app/test_dead.py",
        "app/test_external.py",
        "app/test_inline_read.py",
        "app/test_read.py",
    ]);
    inline.sort_unstable();
    assert_eq!(selected(&control), inline);
    assert_eq!(
        selected(&data),
        [
            "app/test_inline_read.py",
            "app/test_read.py",
            "app/test_reader_import.py"
        ]
    );
    assert_eq!(
        selected(&other),
        [
            "app/test_bases.py",
            "app/test_dead.py",
            "app/test_finally.py",
            "app/test_long_try.py",
            "app/test_long_with.py",
            "app/test_other_import.py",
            "app/test_other_inline.py"
        ]
    );
}

#[test]
fn python_rebound_clients_keep_unknown_and_zero_iteration_paths() {
    let root = fixture("python-rebound-clients");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(
        selected(&report),
        [
            "app/test_control.py",
            "app/test_for.py",
            "app/test_module.py",
            "app/test_url.py",
            "app/test_while.py",
        ]
    );
    let gaps: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "python-http-unresolved")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        gaps,
        [
            "app/test_else.py",
            "app/test_if.py",
            "app/test_module.py",
            "app/test_url.py",
            "app/test_with.py",
        ]
    );
}

#[test]
fn python_client_factories_require_a_reaching_module() {
    let root = fixture("python-joined-factories");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        selected(&report),
        [
            "app/test_async.py",
            "app/test_direct.py",
            "app/test_inline.py",
            "app/test_match.py",
            "app/test_module.py",
            "app/test_nested.py",
            "app/test_self.py",
            "app/test_session.py",
            "app/test_try.py",
            "app/test_with.py",
        ]
    );
}

#[test]
fn python_loop_else_keeps_zero_and_completed_iterations() {
    let root = fixture("python-joined-loops");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        selected(&report),
        [
            "app/test_async.py",
            "app/test_continue.py",
            "app/test_direct.py",
            "app/test_early.py",
            "app/test_for.py",
            "app/test_inline.py",
            "app/test_known.py",
            "app/test_match.py",
            "app/test_try.py",
            "app/test_while.py",
            "app/test_with.py",
            "app/test_zero.py",
        ]
    );
    let gaps: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["type"] == "python-http-unresolved")
        .map(|w| w["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        gaps,
        ["app/test_async.py", "app/test_for.py", "app/test_while.py"]
    );
}
