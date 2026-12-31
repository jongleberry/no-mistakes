use super::run;
use serde_json::Value;

pub(super) fn query(fixture: &str, args: &[&str]) -> (Value, String) {
    let root = format!(
        "{}/../../fixtures/server-routes/mount-prefixes/{fixture}",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut command = args.to_vec();
    command.extend(["--root", &root, "--format", "json"]);
    let output = run(&command);
    let warnings = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{fixture}: {warnings}");
    (serde_json::from_slice(&output.stdout).unwrap(), warnings)
}

pub(super) fn routes(fixture: &str) -> (Vec<String>, String) {
    let (report, warnings) = query(fixture, &["server", "routes"]);
    let mut paths: Vec<_> = report
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["route"].as_str().unwrap().to_owned())
        .collect();
    paths.sort();
    (paths, warnings)
}

pub(super) fn plan(fixture: &str, runner: &str, file: &str) -> Value {
    query(fixture, &["tests", "plan", runner, "--changed-file", file]).0
}

#[test]
fn imported_fastapi_decorators_use_the_provider_mount() {
    let (paths, warnings) = routes("imported");
    assert_eq!(paths, ["/api/items", "/api/items"]);
    assert!(!warnings.contains("FastAPI"), "{warnings}");
}

#[test]
fn imported_fastapi_arguments_retain_the_raw_path() {
    let (paths, warnings) = routes("escaped");
    assert_eq!(paths, ["/api/items", "/items"]);
    for site in ["api.py:7", "api.py:8", "direct.py:3"] {
        assert!(warnings.contains(site), "{warnings}");
    }
    let report = plan("escaped", "python", "users.py");
    let warnings = report["warnings"].as_array().unwrap();
    for (file, line) in [("api.py", 7), ("api.py", 8), ("direct.py", 3)] {
        assert!(
            warnings
                .iter()
                .any(|w| w["type"] == "fastapi-route-unresolved"
                    && w["file"] == file
                    && w["line"] == line),
            "{report}"
        );
    }
    assert_eq!(
        plan("escaped", "python", "test_health.py")["warnings"],
        serde_json::json!([])
    );
}

#[test]
fn immutable_rocket_list_adds_its_mount() {
    let (paths, warnings) = routes("rocket-list");
    assert_eq!(paths, ["/other/index", "/v1/index"]);
    assert!(!warnings.contains("Rocket"), "{warnings}");
}

#[test]
fn native_mount_gaps_reach_only_affected_queries() {
    for (fixture, runner, handler, source, line, other, client) in [
        (
            "gin-computed",
            "go",
            "routes.go",
            "app.go",
            6,
            "other/other.go",
            "client/client_test.go",
        ),
        (
            "rocket-computed",
            "cargo",
            "src/lib.rs",
            "src/lib.rs",
            5,
            "src/other.rs",
            "tests/client.rs",
        ),
    ] {
        let (deps, _) = query(fixture, &["dependents", handler]);
        let gap = &deps["diagnostics"][0];
        assert_eq!(gap["kind"], "omitted-server-route", "{deps}");
        assert_eq!(gap["file"], source);
        assert_eq!(gap["line"], line);
        for changed in [handler, client] {
            let report = plan(fixture, runner, changed);
            assert!(
                report["warnings"].as_array().unwrap().iter().any(|w| {
                    w["type"] == "omitted-server-route" && w["file"] == source && w["line"] == line
                }),
                "{fixture} {changed}: {report}"
            );
        }
        assert_eq!(
            plan(fixture, runner, other)["warnings"],
            serde_json::json!([])
        );
    }
}

#[test]
fn mount_gaps_name_clients_across_languages() {
    let (deps, _) = query("gin-computed", &["dependents", "routes.go"]);
    let candidates = deps["diagnostics"][0]["candidates"].as_array().unwrap();
    assert!(
        candidates
            .iter()
            .any(|candidate| candidate == "pyclient/test_bins.py"),
        "{deps}"
    );
    assert_mount_warning(
        &plan("gin-computed", "go", "pyclient/test_bins.py"),
        "app.go",
        6,
    );

    let (deps, _) = query("controller-gaps", &["dependents", "java/Bins.java"]);
    let candidates = deps["diagnostics"][0]["candidates"].as_array().unwrap();
    assert!(
        candidates
            .iter()
            .any(|candidate| candidate == "kotlin/src/test/kotlin/BinsClientTest.kt"),
        "{deps}"
    );
    assert_mount_warning(
        &plan(
            "controller-gaps",
            "kotlin",
            "kotlin/src/test/kotlin/BinsClientTest.kt",
        ),
        "java/Bins.java",
        1,
    );
}

#[test]
fn literal_mounts_preserve_client_selection_without_route_warnings() {
    for (fixture, runner, changed, path, client) in [
        (
            "fastapi-literal",
            "python",
            "api.py",
            "/api/items",
            Some("test_client.py"),
        ),
        (
            "gin-literal",
            "go",
            "routes.go",
            "/v1/bins",
            Some("client/client_test.go"),
        ),
        ("rocket-literal", "cargo", "src/lib.rs", "/v1/bins", None),
    ] {
        let (paths, warnings) = routes(fixture);
        assert_eq!(paths, [path]);
        assert!(!warnings.contains("Cannot resolve"), "{warnings}");
        let report = plan(fixture, runner, changed);
        let tests: Vec<_> = report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(tests, client.into_iter().collect::<Vec<_>>(), "{report}");
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .all(|w| w["type"] == "http-call"),
            "{report}"
        );
    }
}

#[test]
fn go_group_roots_keep_the_callers_prefix() {
    let (paths, warnings) = routes("group-roots");
    assert_eq!(
        paths,
        [
            "/orders",
            "/orders/pending",
            "/users",
            "/users/*",
            "/users/recent"
        ]
    );
    assert!(!warnings.contains("Cannot resolve"), "{warnings}");
}

#[test]
fn library_reexports_resolve_in_the_library_for_rocket_and_actix() {
    let (paths, warnings) = routes("library-exports");
    assert_eq!(
        paths,
        [
            "/api/external",
            "/api/local",
            "/app/details",
            "/remote/info"
        ]
    );
    assert!(!warnings.contains("Cannot resolve"), "{warnings}");
}

#[test]
fn unreadable_targets_warn_only_for_unmounted_handlers_and_compatible_clients() {
    for (fixture, runner, kind, site, line, affected, unaffected) in [
        (
            "fastapi-unknown",
            "python",
            "fastapi-route-unresolved",
            "app/main.py",
            6,
            ["app/users.py", "test_users.py"],
            &[
                "app/known.py",
                "app/other.py",
                "test_other.py",
                "test_write.py",
            ][..],
        ),
        (
            "rocket-unknown",
            "cargo",
            "omitted-server-route",
            "src/lib.rs",
            8,
            ["src/users.rs", "tests/users.rs"],
            &["src/known.rs", "src/other.rs", "tests/other.rs"][..],
        ),
    ] {
        for file in affected {
            let report = plan(fixture, runner, file);
            let warnings = report["warnings"].as_array().unwrap();
            assert_eq!(warnings.len(), 1, "{report}");
            assert_eq!(warnings[0]["type"], kind);
            assert_eq!(warnings[0]["file"], site);
            assert_eq!(warnings[0]["line"], line);
        }
        for file in unaffected {
            let report = plan(fixture, runner, file);
            assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
        }
    }
}

fn assert_fastapi_nested_gap(fixture: &str, gap_file: &str) {
    for changed in ["users.py", "test_users.py"] {
        let report = plan(fixture, "python", changed);
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| { w["type"] == "fastapi-route-unresolved" && w["file"] == gap_file }),
            "{fixture} {changed}: {report}"
        );
    }
    let report = plan(fixture, "python", "unrelated.py");
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["type"] != "fastapi-route-unresolved"),
        "{fixture} unrelated.py: {report}"
    );
}

#[test]
fn fastapi_nested_routers_inherit_an_unreadable_include_prefix() {
    assert_fastapi_nested_gap("fastapi-nested-include-prefix", "main.py");
}

#[test]
fn fastapi_nested_routers_inherit_an_unreadable_router_prefix() {
    assert_fastapi_nested_gap("fastapi-nested-router-prefix", "api.py");
}

#[test]
fn fastapi_nested_routers_inherit_an_opaque_parent_pass() {
    assert_fastapi_nested_gap("fastapi-nested-opaque-parent", "main.py");
}

#[test]
fn fastapi_nested_routers_inherit_an_unreadable_aggregator_target() {
    assert_fastapi_nested_gap("fastapi-nested-unknown-aggregator", "main.py");
}

#[test]
fn fastapi_nested_routers_link_cycle_gaps() {
    assert_fastapi_nested_gap("fastapi-nested-cycle", "api.py");
}

#[test]
fn fastapi_nested_routers_under_readable_parents_stay_quiet() {
    let (paths, warnings) = routes("fastapi-nested-readable");
    assert_eq!(paths, ["/root/api/inner/users"]);
    assert!(!warnings.contains("FastAPI"), "{warnings}");
    for changed in ["users.py", "test_users.py", "unrelated.py"] {
        let report = plan("fastapi-nested-readable", "python", changed);
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .all(|w| w["type"] != "fastapi-route-unresolved"),
            "{changed}: {report}"
        );
    }
}

#[test]
fn cargo_without_web_dependencies_keeps_ordinary_ownership() {
    let report = plan("cargo-plain", "cargo", "src/other.rs");
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["selected_tests"], serde_json::json!([]));
    assert!(
        report["fallback_reason"]
            .as_str()
            .unwrap()
            .contains("only by unit tests"),
        "{report}"
    );
}

pub(super) fn omitted_warnings(report: &Value) -> Vec<&Value> {
    report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "omitted-server-route")
        .collect()
}

pub(super) fn assert_mount_warning(report: &Value, file: &str, line: u64) {
    let warnings = omitted_warnings(report)
        .into_iter()
        .filter(|warning| warning["file"] == file && warning["line"] == line)
        .collect::<Vec<_>>();
    assert_eq!(warnings.len(), 1, "{report}");
}

pub(super) fn assert_query_gap(fixture: &str, command: &str, handler: &str, file: &str, line: u64) {
    let (report, _) = query(fixture, &[command, handler]);
    let diagnostics = report["diagnostics"].as_array().unwrap();
    let Some(diagnostic) = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["file"] == file && diagnostic["line"] == line)
    else {
        panic!("{command} {handler}: {report}");
    };
    assert_eq!(diagnostic["kind"], "omitted-server-route", "{report}");
}

#[test]
fn spring_class_prefix_gaps_reach_only_affected_queries() {
    for (runner, handler, client, wrong, other, known, plain) in [
        (
            "java",
            "java/Bins.java",
            "java/src/test/java/BinsClientTest.java",
            "java/src/test/java/WrongMethodTest.java",
            "java/Other.java",
            "java/src/test/java/KnownClientTest.java",
            "java/src/test/java/PlainClientTest.java",
        ),
        (
            "kotlin",
            "kotlin/Visits.kt",
            "kotlin/src/test/kotlin/VisitsClientTest.kt",
            "kotlin/src/test/kotlin/WrongMethodTest.kt",
            "kotlin/Other.kt",
            "kotlin/src/test/kotlin/KnownClientTest.kt",
            "kotlin/src/test/kotlin/PlainClientTest.kt",
        ),
    ] {
        let line = 1;
        for queried in [handler, client] {
            assert_query_gap("controller-gaps", "dependents", queried, handler, line);
            assert_query_gap("controller-gaps", "related", queried, handler, line);
        }
        for changed in [handler, client] {
            assert_mount_warning(&plan("controller-gaps", runner, changed), handler, line);
        }
        for quiet in [wrong, other, known, plain] {
            let report = plan("controller-gaps", runner, quiet);
            assert!(omitted_warnings(&report).is_empty(), "{quiet}: {report}");
        }
    }
    let (_, warnings) = routes("controller-gaps");
    assert!(warnings.contains("java/Bins.java:1"), "{warnings}");
    assert!(warnings.contains("kotlin/Visits.kt:1"), "{warnings}");
    for quiet in [
        "java/Bins.java:7",
        "java/Bins.java:13",
        "java/Bins.java:19",
        "kotlin/Visits.kt:7",
        "kotlin/Visits.kt:13",
    ] {
        assert!(!warnings.contains(quiet), "{warnings}");
    }
}

#[test]
fn controller_plans_without_routes_stay_quiet() {
    for (runner, changed) in [
        ("java", "java/Plain.java"),
        ("kotlin", "kotlin/Plain.kt"),
        ("php", "php/src/Plain.php"),
    ] {
        let report = plan("controller-plain", runner, changed);
        assert!(omitted_warnings(&report).is_empty(), "{report}");
    }
}
