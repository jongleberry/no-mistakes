use super::super::run;
use serde_json::Value;

#[path = "go_routers_mounts.rs"]
mod mounts;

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

fn routes(fixture: &str) -> (Vec<(String, String)>, String) {
    let (report, warnings) = query(fixture, &["server", "routes"]);
    let mut rows: Vec<_> = report
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["method"].as_str().unwrap().to_owned(),
                row["route"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    rows.sort();
    (rows, warnings)
}

#[test]
fn fiber_groups_routes_and_mounts_preserve_prefixes_and_warn_on_dynamic() {
    let (rows, warnings) = routes("fiber-groups");
    let mut expected = vec![
        ("GET", "/admin/users"),
        ("GET", "/dyn-route"),
        ("GET", "/ops/users"),
        ("GET", "/orphan"),
        ("GET", "/users"),
        ("GET", "/v1"),
        ("GET", "/v1/bins"),
        ("GET", "/v2"),
        ("GET", "/v2/items"),
        ("GET", "/v3/stock"),
    ];
    expected.sort_unstable();
    assert_eq!(
        rows,
        expected
            .into_iter()
            .map(|(m, p)| (m.to_owned(), p.to_owned()))
            .collect::<Vec<_>>()
    );
    for site in ["app.go:19", "app.go:20", "app.go:23"] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    assert!(!warnings.contains("app.go:21"), "duplicate gap: {warnings}");
}

#[test]
fn chi_subrouters_preserve_groups_routes_mounts_methods_and_comments() {
    let (rows, warnings) = routes("chi-subrouters");
    let mut expected = vec![
        ("DELETE", "/jobs"),
        ("GET", "/a/s/commented"),
        ("GET", "/a/s/ping"),
        ("GET", "/admin/nested/audit"),
        ("GET", "/admin/users"),
        ("GET", "/api/grouped"),
        ("GET", "/api/private"),
        ("GET", "/b/commented"),
        ("GET", "/b/ping"),
        ("GET", "/ops/nested/audit"),
        ("GET", "/ops/users"),
        ("GET", "/res/entries"),
        ("GET", "/res2/entries"),
        ("GET", "/v1/items"),
        ("GET", "/v2/items"),
        ("POST", "/jobs"),
    ];
    expected.sort_unstable();
    assert_eq!(
        rows,
        expected
            .into_iter()
            .map(|(m, p)| (m.to_owned(), p.to_owned()))
            .collect::<Vec<_>>()
    );
    assert!(!warnings.contains("Go "), "unexpected warning: {warnings}");
}

#[test]
fn chi_unknown_warns_and_surfaces_omitted_server_routes_in_test_plan() {
    let (rows, warnings) = routes("chi-unknown");
    let mut expected = vec![
        ("GET", "/darwin"),
        ("GET", "/hidden"),
        ("GET", "/linux"),
        ("GET", "/users"),
    ];
    expected.sort_unstable();
    assert_eq!(
        rows,
        expected
            .into_iter()
            .map(|(m, p)| (m.to_owned(), p.to_owned()))
            .collect::<Vec<_>>()
    );
    for site in [
        "app.go:12",
        "app.go:13",
        "app.go:16",
        "app.go:17",
        "app.go:18",
    ] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    assert!(!warnings.contains("app.go:14"), "duplicate gap: {warnings}");
    for changed in ["admin/routes.go", "client/client_test.go"] {
        let (plan, _) = query(
            "chi-unknown",
            &["tests", "plan", "go", "--changed-file", changed],
        );
        let found = plan["warnings"].as_array().unwrap().iter().any(|w| {
            w["type"] == "omitted-server-route" && w["file"] == "app.go" && w["line"] == 12
        });
        assert!(found, "{changed}: {plan}");
    }
}

#[test]
fn gorilla_mux_path_prefix_subrouter_and_methods_preserve_prefixes() {
    let (rows, warnings) = routes("gorilla-mux");
    let mut expected = vec![
        ("GET", "/api/bins"),
        ("GET", "/dyn"),
        ("GET", "/health"),
        ("GET", "/items"),
        ("GET", "/v1/shop/bins"),
        ("POST", "/items"),
    ];
    expected.sort_unstable();
    assert_eq!(
        rows,
        expected
            .into_iter()
            .map(|(m, p)| (m.to_owned(), p.to_owned()))
            .collect::<Vec<_>>()
    );
    assert!(warnings.contains("app.go:18"), "{warnings}");
}

#[test]
fn net_http_strip_prefix_mounts_sub_muxes_and_warns_on_dynamic() {
    let (rows, warnings) = routes("net-http-strip");
    let mut expected = vec![
        ("*", "/static"),
        ("GET", "/health"),
        ("GET", "/items"),
        ("GET", "/local/ping"),
        ("GET", "/v1/items"),
    ];
    expected.sort_unstable();
    assert_eq!(
        rows,
        expected
            .into_iter()
            .map(|(m, p)| (m.to_owned(), p.to_owned()))
            .collect::<Vec<_>>()
    );
    assert!(warnings.contains("app.go:17"), "{warnings}");
    assert!(!warnings.contains("FileServer"), "{warnings}");
}

#[test]
fn go_edge_cases_warn_on_tainted_and_unresolvable_mounts() {
    let (rows, warnings) = routes("go-edge-cases");
    for expected in [
        ("*", "/dyn-method"),
        ("*", "/tainted-methods"),
        ("*", "/tainted-mux"),
        ("CONNECT", "/m/connect"),
        ("GET", "/late/after"),
        ("GET", "/local-sub"),
        ("GET", "/m/get"),
        ("HEAD", "/m/head"),
        ("OPTIONS", "/m/options"),
        ("PATCH", "/m/patch"),
        ("POST", "/m/post"),
        ("PUT", "/m/put"),
        ("TRACE", "/m/trace"),
    ] {
        assert!(
            rows.contains(&(expected.0.to_owned(), expected.1.to_owned())),
            "missing {expected:?} in {rows:?}"
        );
    }
    for site in [
        "app.go:20",
        "app.go:33",
        "app.go:34",
        "app.go:35",
        "app.go:41",
        "app.go:44",
        "app.go:45",
    ] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
}

#[test]
fn non_router_mount_and_helpers_emit_no_routes_or_warnings() {
    let (rows, warnings) = routes("go-non-router-mount");
    assert!(rows.is_empty(), "unexpected routes: {rows:?}");
    assert!(
        !warnings.contains("warning:"),
        "unexpected warning: {warnings}"
    );
    assert!(
        !warnings.contains("Cannot resolve"),
        "unexpected warning: {warnings}"
    );
}

#[test]
fn returned_router_single_file_resolves_local_factories_and_ignores_non_routers() {
    let (rows, warnings) = routes("go-returned-router-single");
    let mut expected = vec![
        ("GET", "/admin/audit"),
        ("GET", "/api/bins"),
        ("GET", "/chi-custom"),
        ("GET", "/cond"),
        ("GET", "/dyn"),
        ("GET", "/err-ok"),
        ("GET", "/health"),
        ("GET", "/items"),
        ("GET", "/private"),
        ("GET", "/users/{id}"),
        ("GET", "/v1/ping"),
        ("POST", "/items"),
        ("POST", "/jobs"),
    ];
    expected.sort_unstable();
    assert_eq!(
        rows,
        expected
            .into_iter()
            .map(|(m, p)| (m.to_owned(), p.to_owned()))
            .collect::<Vec<_>>()
    );
    for site in ["routes.go:80", "routes.go:105", "routes.go:115"] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    for unexpected in [
        "routes.go:29",
        "routes.go:31",
        "routes.go:34",
        "routes.go:37",
        "routes.go:38",
        "routes.go:40",
        "routes.go:41",
        "routes.go:42",
        "routes.go:58",
        "routes.go:68",
        "routes.go:69",
        "routes.go:91",
        "routes.go:111",
        "routes.go:112",
        "routes.go:113",
    ] {
        assert!(
            !warnings.contains(unexpected),
            "unexpected warning {unexpected}: {warnings}"
        );
    }
}

#[test]
fn returned_router_split_file_keeps_routes_and_warns_only_when_router_imported() {
    let (rows, warnings) = routes("go-returned-router-split");
    let mut expected = vec![
        ("GET", "/admin/audit"),
        ("GET", "/api/bins"),
        ("GET", "/health"),
        ("GET", "/items"),
        ("GET", "/net"),
        ("GET", "/private"),
        ("GET", "/sub/local"),
        ("GET", "/users/{id}"),
        ("GET", "/v1/ping"),
        ("POST", "/items"),
        ("POST", "/jobs"),
    ];
    expected.sort_unstable();
    assert_eq!(
        rows,
        expected
            .into_iter()
            .map(|(m, p)| (m.to_owned(), p.to_owned()))
            .collect::<Vec<_>>()
    );
    for site in [
        "nethttp.go:7",
        "nethttp.go:8",
        "routes.go:12",
        "routes.go:13",
        "routes.go:17",
        "routes.go:19",
        "routes.go:20",
        "routes.go:23",
        "routes.go:29",
        "routes.go:30",
    ] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    for unexpected in ["nethttp.go:10", "storage.go"] {
        assert!(
            !warnings.contains(unexpected),
            "unexpected warning {unexpected}: {warnings}"
        );
    }
}

#[test]
fn gorilla_methods_partial_keeps_wildcard_and_warns() {
    let (rows, warnings) = routes("go-gorilla-methods-partial");
    let expected = [
        ("*", "/api/mixed"),
        ("*", "/items"),
        ("*", "/variadic"),
        ("GET", "/exact"),
        ("POST", "/exact"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    for site in ["app.go:11", "app.go:12", "app.go:14"] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    assert!(!warnings.contains("app.go:15"), "unexpected: {warnings}");
}

#[test]
fn chi_multi_mount_keeps_every_prefix_and_clears_on_reassign() {
    let (rows, warnings) = routes("go-chi-multi-mount");
    let expected = [
        ("GET", "/a/ext"),
        ("GET", "/a/helper"),
        ("GET", "/a/ping"),
        ("GET", "/a/sub/leaf"),
        ("GET", "/b/ext"),
        ("GET", "/b/helper"),
        ("GET", "/b/ping"),
        ("GET", "/b/sub/leaf"),
        ("GET", "/m1/final"),
        ("GET", "/m1/step"),
        ("GET", "/m2/final"),
        ("GET", "/m2/step"),
        ("GET", "/ok/status"),
        ("GET", "/second/only"),
        ("GET", "/status"),
        ("POST", "/a/events"),
        ("POST", "/b/events"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    for site in ["app.go:30", "app.go:31"] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    assert!(!warnings.contains("app.go:13"), "unexpected: {warnings}");
    assert!(!warnings.contains("app.go:37"), "unexpected: {warnings}");
}

#[test]
fn chi_route_callback_warns_only_for_unresolvable_callbacks() {
    let (rows, warnings) = routes("go-chi-route-callback");
    let expected = [
        ("GET", "/direct/ok"),
        ("GET", "/group-local"),
        ("GET", "/group-named"),
        ("GET", "/items"),
        ("GET", "/named/known"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    for site in [
        "app.go:11",
        "app.go:12",
        "app.go:13",
        "app.go:14",
        "app.go:18",
        "app.go:19",
    ] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    for quiet in [
        "app.go:21",
        "app.go:24",
        "app.go:25",
        "app.go:26",
        "app.go:27",
    ] {
        assert!(!warnings.contains(quiet), "unexpected {quiet}: {warnings}");
    }
}

#[test]
fn chi_named_return_bare_return_preserves_mount_prefixes() {
    let (rows, warnings) = routes("go-chi-named-return");
    let expected = [
        ("GET", "/admin/users"),
        ("GET", "/explicit/plain"),
        ("GET", "/extra"),
        ("GET", "/gin-ok"),
        ("GET", "/rbac/roles"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    assert!(warnings.contains("app.go:15"), "missing: {warnings}");
    for quiet in [
        "app.go:12",
        "app.go:14",
        "app.go:16",
        "app.go:19",
        "app.go:22",
    ] {
        assert!(!warnings.contains(quiet), "unexpected {quiet}: {warnings}");
    }
}

#[test]
fn chi_multi_mount_between_mounts_preserves_closures_helpers_with_and_dynamic() {
    let (rows, warnings) = routes("go-chi-multi-mount-between");
    let expected = [
        ("GET", "/a/ext"),
        ("GET", "/a/ext-cb/ext-route"),
        ("GET", "/a/grouped"),
        ("GET", "/a/helper"),
        ("GET", "/a/local-cb/helper"),
        ("GET", "/a/sub/deep/item"),
        ("GET", "/a/sub/leaf"),
        ("GET", "/a/sub/nested-group"),
        ("GET", "/b/ext"),
        ("GET", "/b/ext-cb/ext-route"),
        ("GET", "/b/grouped"),
        ("GET", "/b/helper"),
        ("GET", "/b/local-cb/helper"),
        ("GET", "/b/sub/deep/item"),
        ("GET", "/b/sub/leaf"),
        ("GET", "/b/sub/nested-group"),
        ("GET", "/ok/status"),
        ("GET", "/p1/aliased"),
        ("GET", "/p2/aliased"),
        ("GET", "/p3/aliased"),
        ("GET", "/pre/ext"),
        ("GET", "/status"),
        ("GET", "/w1/after-with"),
        ("GET", "/w1/kept"),
        ("GET", "/w2/after-with"),
        ("GET", "/w2/kept"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    assert!(warnings.contains("app.go:45"), "missing: {warnings}");
    assert_eq!(
        warnings.matches("warning:").count(),
        1,
        "unexpected warnings: {warnings}"
    );
}
