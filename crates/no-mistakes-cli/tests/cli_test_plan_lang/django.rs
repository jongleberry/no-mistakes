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
