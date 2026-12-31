use super::run;
use serde_json::Value;

#[path = "go_routers.rs"]
mod go_routers;

fn query(fixture: &str, args: &[&str]) -> (Value, String) {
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

fn routes(fixture: &str) -> (Vec<String>, String) {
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

fn plan(fixture: &str, runner: &str, file: &str) -> Value {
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

#[test]
fn mount_calls_ignore_go_comments_around_group_literals() {
    let (paths, warnings) = routes("mount-calls");
    assert_eq!(paths, ["/v1/shop/bins", "/v1/shop/bins", "/v2/shop/bins"]);
    assert!(!warnings.contains("Go router"), "{warnings}");
}

#[test]
fn mount_calls_require_unique_go_helpers_across_build_variants() {
    let (paths, warnings) = routes("go-ambiguous");
    assert_eq!(
        paths,
        ["/app/darwin", "/app/linux", "/sub/darwin", "/sub/linux"]
    );
    for name in ["Attach", "sub.Attach"] {
        assert!(warnings.contains(&format!("call `{name}`")), "{warnings}");
    }
}

#[test]
fn mount_calls_follow_fastapi_reexports_to_the_original_handler() {
    let (edges, warnings) = query("fastapi-reexport", &["server", "edges"]);
    assert_eq!(
        edges,
        serde_json::json!([
            {"from":"api.py","to":"/v1/shop/bins","kind":"server-route"},
            {"from":"client.py","to":"/v1/shop/bins","kind":"client-call"}
        ])
    );
    assert!(!warnings.contains("FastAPI"), "{warnings}");
}

#[test]
fn mount_calls_do_not_guess_a_fastapi_router_from_a_reexport_cycle() {
    let (paths, warnings) = routes("fastapi-reexport-cycle");
    assert_eq!(paths, ["/bins"]);
    assert!(
        warnings.contains("Cannot resolve FastAPI include_router target"),
        "{warnings}"
    );
}

#[test]
fn mount_calls_exclude_methods_named_like_package_functions() {
    let (paths, warnings) = routes("go-method-name");
    assert_eq!(
        paths,
        [
            "/app/method",
            "/sub/method",
            "/v1/app/function",
            "/v2/sub/function"
        ]
    );
    assert!(!warnings.contains("Go route registration"), "{warnings}");
}

#[test]
fn mount_calls_warn_for_forwarded_groups_at_ambiguous_helpers() {
    let (_, warnings) = routes("go-ambiguous");
    for line in [15, 16] {
        assert!(warnings.contains(&format!("app.go:{line}")), "{warnings}");
    }
}

#[test]
fn mount_calls_report_ambiguous_sites_for_each_changed_candidate() {
    for (dir, lines) in [("", [9, 15]), ("sub/", [10, 16])] {
        for platform in ["darwin", "linux"] {
            let changed = format!("{dir}routes_{platform}.go");
            assert_mount_sites("go-ambiguous", &changed, lines);
        }
    }
}

#[test]
fn mount_calls_prefer_local_fastapi_routers_despite_conditional_star_imports() {
    let (paths, warnings) = routes("fastapi-local-star");
    assert_eq!(paths, ["/v1/shop/bins"]);
    assert!(!warnings.contains("FastAPI"), "{warnings}");
}

#[test]
fn mount_calls_report_forwarded_handlers() {
    let (paths, _) = routes("go-forwarded");
    assert_eq!(paths, ["/app/items", "/sub/items"]);
    for (changed, lines) in [
        ("routes_linux.go", [9, 15]),
        ("routes_darwin.go", [9, 15]),
        ("shared.go", [9, 15]),
        ("sub/routes_linux.go", [10, 16]),
        ("sub/routes_darwin.go", [10, 16]),
        ("sub/relay.go", [10, 16]),
        ("sub/shared.go", [10, 16]),
    ] {
        assert_mount_sites("go-forwarded", changed, lines);
    }
}

fn assert_mount_sites(fixture: &str, changed: &str, lines: [u64; 2]) {
    let report = plan(fixture, "go", changed);
    let sites: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["type"] == "omitted-server-route" && w["file"] == "app.go")
        .map(|w| w["line"].as_u64().unwrap())
        .collect();
    assert_eq!(sites, lines, "{changed}: {report}");
}
