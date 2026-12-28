use super::{fixture, paths, plan, query, run, selected, Value, DEFAULT};

#[test]
fn django_mounted_routes_and_gaps() {
    let root = fixture("issue-9903");
    for (client, mounted) in [("client/mounted.ts", true), ("client/unmounted.ts", false)] {
        let files = paths(&root, DEFAULT, "dependencies", client);
        assert_eq!(
            files.iter().any(|p| p == "app/shop/inner_urls.py"),
            mounted,
            "{files:?}"
        );
    }
    let filtered = query(
        &root,
        DEFAULT,
        &[
            "server",
            "routes",
            "--filter",
            "app/shop/inner_urls.py",
            "--format",
            "json",
        ],
    );
    let child: Vec<Value> = serde_json::from_str(&filtered).unwrap();
    assert_eq!(child.len(), 1, "{filtered}");
    assert_eq!(child[0]["route"], "/inner/detail");
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    assert!(
        links.iter().any(|link| link["from"] == "client/order.ts"
            && link["to"] == "/orders/*"
            && link["kind"] == "client-call"),
        "{edges}"
    );
    let output = run(&[
        "server",
        "routes",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    let routes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    let mut paths = routes
        .iter()
        .map(|row| {
            (
                row["route"].as_str().unwrap(),
                row["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            ("/inner/detail", 1),
            ("/legacy", 3),
            ("/orders", 2),
            ("/orders/*", 2),
            ("/signup", 2),
        ]
    );
    let warnings = String::from_utf8_lossy(&output.stderr);
    for line in 2..=4 {
        assert!(
            warnings.contains(&format!("dynamic_urls.py:{line}: Unresolved")),
            "{warnings}"
        );
    }
}

#[test]
fn django_reports_unresolved_mounts_and_patterns() {
    let root = fixture("issue-9903").join("extra");
    let output = run(&[
        "server",
        "routes",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{warnings}");
    assert!(warnings.contains("cyclic Django include"), "{warnings}");
    for line in [6, 7, 10] {
        assert!(
            warnings.contains(&format!("app/urls.py:{line}: Unresolved")),
            "{warnings}"
        );
    }
    let dependencies = paths(&root, DEFAULT, "dependencies", "app/urls.py");
    for file in ["app/child.py", "app/views.py"] {
        assert!(
            dependencies.iter().any(|path| path == file),
            "{dependencies:?}"
        );
    }
    assert!(
        warnings.contains("Unresolved Django URL pattern"),
        "{warnings}"
    );
    let routes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        warnings.contains("Unresolved Django include: app.extra_urls"),
        "{warnings}"
    );
    let http = paths(&root, DEFAULT, "dependencies", "detail.ts");
    assert!(http.iter().any(|p| p == "app/nested.py"), "{http:?}");
    for location in [
        "indexed.py:2",
        "cycle_a.py:1",
        "cycle_b.py:2",
        "imported.py:1",
        "aliases.py:10",
        "helper.py:1",
        "helper.py:2",
        "helper.py:3",
        "helper.py:4",
        "helper.py:5",
        "wrapped.py:3",
        "wrapped.py:5",
        "wrapped.py:8",
        "wrapped.py:9",
        "wrapped.py:12",
        "wrapped.py:15",
    ] {
        assert!(warnings.contains(location), "{warnings}");
    }
    let deps = run(&[
        "dependencies",
        "detail.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        String::from_utf8_lossy(&deps.stderr).contains("django-route-unresolved"),
        "{deps:?}"
    );
    let report = plan(&root, DEFAULT, "app/wrapped.py", &[]);
    assert!(
        report.to_string().contains("django-route-unresolved"),
        "{report}"
    );
    assert!(
        selected(&report).contains(&"app/test_routes.py"),
        "{report}"
    );
    assert!(!warnings.contains("ordinary.py"), "{warnings}");
    assert_eq!(routes.len(), 25, "{routes:?}");
    for path in [
        "/a/hello",
        "/b/hello",
        "/extra",
        "/health",
        "/ready",
        "/decorator",
        "/named",
        "/v1/nested",
        "/worker",
        "/added",
        "/extended",
        "/more",
        "/items",
        "/items/*",
        "/remote",
        "/remote/*",
        "/initial",
        "/after",
        "/through",
        "/plain",
        "/local",
        "/namespaced/hello",
        "/independent",
        "/published/health",
        "/slice",
    ] {
        assert!(routes.iter().any(|row| row["route"] == path), "{routes:?}");
    }
}

#[test]
fn django_local_extend_keeps_the_plan_narrow() {
    let root = fixture("django-list-review");
    let report = plan(&root, DEFAULT, "app/urls.py", &[]);
    assert_eq!(selected(&report), ["app/test_urls.py"], "{report}");
    assert_eq!(report["fallback_triggered"], false, "{report}");
}

#[test]
fn django_nested_helper_warns_in_server_views() {
    let root = fixture("django-list-review");
    for view in ["routes", "edges", "related"] {
        let output = run(&[
            "server",
            view,
            "app/nested.py",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        let warnings = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{view}: {warnings}");
        assert!(
            warnings.contains("app/nested.py:2: Unresolved Django URL pattern"),
            "{view}: {warnings}"
        );
    }
}

#[test]
fn django_dependency_warnings_exclude_test_urlconfs() {
    let root = fixture("django-list-review");
    let output = run(&[
        "dependencies",
        "app/urls.py",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{warnings}");
    assert!(warnings.contains("nested.py"), "{warnings}");
    assert!(!warnings.contains("test_other.py"), "{warnings}");
}

#[test]
fn django_local_extend_lists_the_route_without_a_gap() {
    let root = fixture("django-list-review");
    let output = run(&[
        "server",
        "routes",
        "app/urls.py",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{warnings}");
    let routes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(routes[0]["route"], "/a");
    assert!(!warnings.contains("Unresolved Django"), "{warnings}");
}

#[test]
fn python_route_paths_select_http_callers_even_when_an_import_already_traces_the_file() {
    let root = fixture("issue-10084");
    for (changed, callers) in [
        ("api", &["app/test_teams.py", "app/test_users.py"][..]),
        ("detail", &["app/test_detail.py"]),
        ("files", &["app/test_files.py"]),
        ("resources", &["app/test_resources.py"]),
    ] {
        let report = plan(&root, DEFAULT, &format!("app/{changed}.py"), &[]);
        let mut expected = vec!["app/test_anchor.py"];
        expected.extend_from_slice(callers);
        assert_eq!(selected(&report), expected, "{changed}: {report}");
        assert_eq!(report["fallback_triggered"], false, "{report}");
    }
}

#[test]
fn python_route_gaps_keep_callers_without_inventing_http_edges() {
    let root = fixture("issue-10084");
    for (changed, test, message) in [
        (
            "app/helper.py",
            "app/test_helper.py",
            "Unresolved Django URL pattern",
        ),
        (
            "app/dynamic.py",
            "app/test_dynamic.py",
            "HTTP decorator path",
        ),
    ] {
        let report = plan(&root, DEFAULT, changed, &[]);
        assert!(selected(&report).contains(&test), "{report}");
        let warnings = report["warnings"].as_array().unwrap();
        assert!(
            warnings
                .iter()
                .any(|w| w["file"] == changed && w["message"].as_str().unwrap().contains(message)),
            "{report}"
        );
        assert!(
            !warnings.iter().any(|w| w["file"] == "app/control.py"),
            "{report}"
        );
        for line in [2, 3, 4, 5] {
            assert!(
                warnings
                    .iter()
                    .any(|w| w["file"] == "app/lists.py" && w["line"] == line),
                "{report}"
            );
        }
    }
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    let clients: Vec<_> = links
        .iter()
        .filter(|link| link["kind"] == "client-call")
        .map(|link| {
            assert_eq!(link["from"], "app/client.py", "{edges}");
            link["to"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        clients,
        [
            "/archive/<path:name>/raw",
            "/article/v-<slug:key>.html",
            "/files/<path:name>",
            "/item/<int:pk>.json",
            "/orders",
            "/raw/<name>.txt",
            "/v1/teams",
            "/v1/users"
        ]
    );
    assert!(!edges.contains("private"), "{edges}");
    assert!(paths(&root, DEFAULT, "dependencies", "app/test_control.py").is_empty());
}

#[test]
fn unreadable_second_mount_widens_the_plan_and_warns_on_the_child() {
    let root = fixture("python-mounts");
    let report = plan(&root, DEFAULT, "app/child.py", &[]);
    let tests = selected(&report);
    assert!(tests.contains(&"app/test_public.py"), "{report}");
    assert!(tests.contains(&"app/test_private.py"), "{report}");
    assert!(!tests.contains(&"other/test_outside.py"), "{report}");
    assert_eq!(report["fallback_triggered"], true, "{report}");

    let output = run(&[
        "server",
        "routes",
        "app/child.py",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    let routes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0]["route"], "/public/users");
    let warnings = String::from_utf8_lossy(&output.stderr);
    for parent in ["app/other.py", "app/a/urls.py", "app/b/urls.py"] {
        assert!(warnings.contains(&format!("{parent}:3")), "{warnings}");
    }
    assert!(!warnings.contains("errors.py"), "{warnings}");
}

#[test]
fn copied_patterns_and_uuid_converters_trace_only_matching_clients() {
    let root = fixture("python-mounts");
    for (file, expected) in [
        (
            "app/copied.py",
            vec!["app/test_anchor.py", "app/test_copied.py"],
        ),
        (
            "app/ids.py",
            vec![
                "app/test_anchor.py",
                "app/test_embedded.py",
                "app/test_valid.py",
            ],
        ),
    ] {
        let report = plan(&root, DEFAULT, file, &[]);
        assert_eq!(selected(&report), expected, "{report}");
        assert_eq!(report["fallback_triggered"], false, "{report}");
    }
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    let mut clients: Vec<_> = links
        .iter()
        .filter(|link| link["kind"] == "client-call")
        .map(|link| link["from"].as_str().unwrap())
        .collect();
    clients.sort_unstable();
    assert_eq!(
        clients,
        [
            "app/client_copied.py",
            "app/client_embedded.py",
            "app/client_public.py",
            "app/client_valid.py"
        ],
        "{edges}"
    );
}

#[test]
fn impacted_checks_keep_both_pattern_lines() {
    let root = fixture("python-mounts");
    let report: Value = serde_json::from_str(&query(
        &root,
        DEFAULT,
        &["impacted-checks", "app/errors.py", "--format", "json"],
    ))
    .unwrap();
    let lines: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["file"] == "app/errors.py" && w["type"] == "django-route-unresolved")
        .map(|w| w["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [4, 5], "{report}");
    let plan = plan(&root, DEFAULT, "app/errors.py", &[]);
    for caller in ["app/test_first.py", "app/test_second.py"] {
        assert!(selected(&plan).contains(&caller), "{plan}");
    }
}

#[test]
fn imported_factory_warns_for_literal_and_constant_paths() {
    let root = fixture("python-factory");
    let report = plan(&root, DEFAULT, "app/views.py", &[]);
    let warnings = report["warnings"].as_array().unwrap();
    for (file, handler) in [
        ("app/literal.py", "users"),
        ("app/constant.py", "users"),
        ("app/constant.py", "nested_users"),
        ("app/views.py", "users"),
        ("app/views.py", "literal"),
    ] {
        let receiver = format!("receiver for {handler} on line");
        assert!(
            warnings
                .iter()
                .any(|w| w["file"] == file && w["message"].as_str().unwrap().contains(&receiver)),
            "{report}"
        );
    }
    assert!(
        !warnings.iter().any(|w| w["file"] == "app/control.py"),
        "{report}"
    );
    assert!(paths(&root, DEFAULT, "dependencies", "app/client_factory.py").is_empty());
}

#[test]
fn only_unreadable_mount_keeps_the_caller_through_fallback() {
    let root = fixture("django-only-mount");
    let report = plan(&root, DEFAULT, "app/child.py", &[]);
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(
        selected(&report),
        ["app/test_anchor.py", "app/test_users.py"]
    );
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    assert_eq!(edges.trim(), "[]");
}

#[path = "uuid.rs"]
mod uuid;

#[test]
fn ordinary_factory_calls_do_not_create_import_warnings() {
    let root = fixture("python-factory");
    let report = plan(&root, DEFAULT, "app/jobs.py", &[]);
    assert!(
        !report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["file"] == "app/jobs.py"),
        "{report}"
    );
}
