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
