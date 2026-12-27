use super::{fixture, paths, plan, query, selected, Value, DEFAULT};

#[test]
fn uuid_middle_last_and_embedded_captures_link_dynamic_clients() {
    let root = fixture("python-uuid-review");
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    for framework in ["flask", "django"] {
        let routes = format!("app/{framework}_routes.py");
        let dependents = paths(&root, DEFAULT, "dependents", &routes);
        for language in ["js", "ts"] {
            let client = format!("app/{framework}_dynamic.{language}");
            assert!(dependents.contains(&client), "{dependents:?}");
            let calls = links
                .iter()
                .filter(|link| link["kind"] == "client-call" && link["from"] == client);
            let targets: std::collections::BTreeSet<_> =
                calls.map(|link| link["to"].as_str().unwrap()).collect();
            assert_eq!(targets.len(), 6, "{client}: {edges}");
        }
        assert!(
            !dependents.contains(&"app/control.py".to_string()),
            "{dependents:?}"
        );
        let flask = framework == "flask";
        assert_eq!(
            dependents.contains(&"app/upper_flask.py".to_string()),
            flask
        );
        let report = plan(&root, DEFAULT, &routes, &[]);
        assert_eq!(report["fallback_triggered"], false, "{report}");
        let tests = selected(&report);
        assert_eq!(tests.contains(&"app/test_upper.py"), flask, "{report}");
        assert_eq!(tests.contains(&"app/test_typescript.py"), flask, "{report}");
        assert_eq!(tests.contains(&"app/test_js.py"), !flask, "{report}");
        assert_eq!(tests.contains(&"app/test_patch.py"), !flask, "{report}");
    }
    for route in [
        "/flask/plain/<uuid:id>/edit",
        "/flask/prefix/v-<uuid:id>",
        "/flask/suffix/<uuid:id>.json/edit",
    ] {
        assert!(
            links
                .iter()
                .any(|link| link["from"] == "app/upper_flask.py" && link["to"] == route),
            "{edges}"
        );
    }
    assert!(!edges.contains("control.py"), "{edges}");
    assert!(!edges.contains("uuid-ci"), "{edges}");
}
