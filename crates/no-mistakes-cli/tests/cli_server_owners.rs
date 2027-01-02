use no_mistakes::server_routes::{analyze_contracts, analyze_project};

#[test]
fn express_factory_owners_control_routes_edges_and_contracts() {
    let fixture = super::saved_fixture::materialize("server-routes", "express-owners");
    let root = fixture.path();
    let report = analyze_project(root, None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/api/users",
            "/default/arrow",
            "/function/expr",
            "/group/array",
            "/known",
            "/listed",
            "/one/a",
            "/two/b"
        ]
    );
    for route in &report.routes {
        assert!(report
            .edges
            .iter()
            .any(|edge| edge.from == route.file && edge.to == route.route));
    }
    let contracts = analyze_contracts(root, None, &report, &[]).unwrap();
    let mut matched: Vec<_> = contracts
        .client_refs
        .iter()
        .filter_map(|client| client.matched_route.as_deref())
        .collect();
    matched.sort_unstable();
    assert_eq!(matched, paths);
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| (d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        warnings,
        [
            (34, "Cannot resolve Express child router"),
            (35, "Cannot resolve Express route path"),
            (36, "Cannot resolve Express child router"),
            (37, "Cannot resolve Express route path"),
            (38, "Cannot resolve Express mount prefix")
        ]
    );
    for (file, lines) in [
        ("routes/arrow.ts", vec![]),
        ("routes/child.ts", vec![36]),
        ("routes/hidden.ts", vec![38]),
    ] {
        let selected = analyze_project(root, None, &[file.into()]).unwrap();
        let expected: Vec<_> = report.routes.iter().filter(|r| r.file == file).collect();
        assert_eq!(
            selected.routes.iter().collect::<Vec<_>>(),
            expected,
            "{file}"
        );
        assert_eq!(
            selected
                .diagnostics
                .iter()
                .map(|d| d.line)
                .collect::<Vec<_>>(),
            lines,
            "{file}"
        );
    }
}

#[test]
fn commonjs_warnings_follow_only_selected_targets() {
    let fixture = super::saved_fixture::materialize("server-routes", "express-forward");
    let root = fixture.path();
    for (file, paths, lines) in [
        (
            "",
            vec!["/goods", "/named/v1/goods", "/spare", "/tools"],
            vec![3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        ),
        (
            "goods.js",
            vec!["/goods", "/named/v1/goods"],
            vec![3, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15],
        ),
        ("tools.js", vec!["/tools"], vec![]),
        ("spare.js", vec!["/spare"], vec![11, 15]),
    ] {
        let filters = (!file.is_empty())
            .then(|| file.to_string())
            .into_iter()
            .collect::<Vec<_>>();
        let report = analyze_project(root, None, &filters).unwrap();
        let mut actual: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
        actual.sort_unstable();
        assert_eq!(actual, paths, "{file}");
        assert_eq!(
            report
                .diagnostics
                .iter()
                .map(|d| d.line)
                .collect::<Vec<_>>(),
            lines,
            "{file}"
        );
        for d in report.diagnostics {
            assert_eq!(
                d.message,
                match d.line {
                    3 => "Cannot resolve CommonJS mount prefix",
                    11 => "Cannot resolve CommonJS mount source",
                    _ => "Cannot resolve CommonJS router export",
                }
            );
        }
    }
}

#[test]
fn commonjs_prefix_arrays_warn_for_each_affected_child() {
    let fixture = super::saved_fixture::materialize("server-routes", "express-prefix-array");
    for (file, lines) in [
        ("alpha.js", &[3, 8, 11, 12, 13, 14][..]),
        ("beta.js", &[4, 9, 16]),
        ("nested.js", &[5, 10]),
        ("named.js", &[4]),
        ("guarded.js", &[]),
        ("inline.js", &[]),
    ] {
        let report = analyze_project(fixture.path(), None, &[file.to_owned()]).unwrap();
        let warnings: Vec<_> = report
            .diagnostics
            .iter()
            .map(|d| {
                assert_eq!(d.message, "Cannot resolve CommonJS mount prefix", "{file}");
                d.line
            })
            .collect();
        assert_eq!(warnings, lines, "{file}");
    }
    let report = analyze_project(fixture.path(), None, &[]).unwrap();
    // A spread can also hide a child router in the unfiltered report.
    let other: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.message != "Cannot resolve CommonJS mount prefix")
        .map(|d| (d.line, d.message.as_str()))
        .collect();
    assert_eq!(other, [(14, "Cannot resolve Express child router")]);
    assert_eq!(report.diagnostics.len(), 13);
    assert!(report.routes.iter().any(|r| r.raw_path == "/guarded"));
    assert!(report.routes.iter().any(|r| r.raw_path == "/inline"));
}

#[test]
fn commonjs_arrays_plugin_receivers_and_required_prefixes() {
    let fixture = super::saved_fixture::materialize("server-routes", "express-required");
    let root = fixture.path();
    let report = analyze_project(root, None, &[]).unwrap();
    let mut routes = report
        .routes
        .iter()
        .map(|r| r.raw_path.as_str())
        .collect::<Vec<_>>();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            "/alpha",
            "/beta",
            "/guarded",
            "/inline/inline",
            "/named/named",
            "/nested/nested"
        ]
    );
    let prefix = "Cannot resolve CommonJS mount prefix";
    let warnings = report
        .diagnostics
        .iter()
        .map(|d| (d.line, d.message.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        warnings,
        [
            (8, "Cannot resolve Express child router"),
            (14, "Cannot resolve CommonJS router export"),
            (15, prefix),
            (17, prefix),
            (21, prefix)
        ]
    );
    for (file, expected, line) in [
        ("inline.js", "/inline/inline", None),
        ("named.js", "/named/named", None),
        ("nested.js", "/nested/nested", None),
        ("alpha.js", "/alpha", Some(15)),
        ("beta.js", "/beta", Some(17)),
        ("guarded.js", "/guarded", None),
    ] {
        let selected = analyze_project(root, None, &[file.to_owned()]).unwrap();
        assert_eq!(selected.routes.len(), 1, "{file}");
        assert_eq!(selected.routes[0].raw_path, expected, "{file}");
        let actual = selected
            .diagnostics
            .iter()
            .map(|d| (d.line, d.message.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(actual, line.map(|line| (line, prefix)).as_slice(), "{file}");
    }
}

#[test]
fn express_partial_paths_keep_readable_routes_and_contract_diagnostics() {
    let fixture = super::saved_fixture::materialize("server-routes", "express-partial");
    let root = fixture.path();
    let report = analyze_project(root, None, &[]).unwrap();
    let mut paths: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.raw_path.as_str()))
        .collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            ("get", "/accounts"),
            ("get", "/cats"),
            ("get", "/chain"),
            ("get", "/direct"),
            ("get", "/dogs"),
            ("get", "/known/child"),
            ("get", "/known/imported"),
            ("get", "/known/local"),
            ("get", "/other"),
            ("get", "/single"),
            ("get", "/users"),
            ("post", "/first"),
            ("post", "/last"),
            ("put", "/end"),
            ("put", "/start"),
        ]
    );
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| (d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        warnings,
        [
            (7, "Cannot resolve CommonJS mount prefix"),
            (7, "Cannot resolve CommonJS mount source"),
            (7, "Cannot resolve Express mount prefix"),
            (17, "Cannot resolve Express route path"),
            (18, "Cannot resolve Express route path"),
        ]
    );
    let run = |format: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["server", "contracts", "--root"])
            .arg(root)
            .args(["--format", format])
            .output()
            .unwrap()
    };
    let json = run("json");
    assert!(json.status.success());
    let contracts: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(
        contracts["diagnostics"],
        serde_json::json!(report.diagnostics)
    );
    let human = run("human");
    assert!(human.status.success());
    let paths = run("paths");
    assert!(paths.status.success());
    let path_stderr = String::from_utf8(paths.stderr).unwrap();
    let stderr = String::from_utf8(human.stderr).unwrap();
    let json_stderr = String::from_utf8(json.stderr).unwrap();
    for warning in report.diagnostics {
        let expected = format!(
            "warning: {}:{}: {}",
            warning.file, warning.line, warning.message
        );
        for stream in [&stderr, &json_stderr, &path_stderr] {
            assert_eq!(stream.lines().filter(|line| *line == expected).count(), 1);
        }
    }
}

#[test]
fn express_saved_path_and_fastify_autoload_keep_their_own_prefixes() {
    let fixture = super::saved_fixture::materialize("server-routes", "express-fastify");
    let root = fixture.path();
    let report = analyze_project(root, None, &[]).unwrap();
    let contracts = analyze_contracts(root, None, &report, &[]).unwrap();
    assert!(contracts.diagnostics.is_empty());
    let mut paths: Vec<_> = contracts.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/api/accounts/*", "/harbor/boats", "/hours"]);
}

#[test]
fn awaited_router_factories_match_static_imports() {
    let fixture = super::saved_fixture::materialize("server-routes", "express-awaited-factories");
    for variant in ["static", "awaited"] {
        let root = fixture.path().join(variant);
        let report = analyze_project(&root, None, &[]).unwrap();
        assert!(
            report.diagnostics.is_empty(),
            "{variant}: {:?}",
            report.diagnostics
        );
        let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(
            paths,
            [
                "/direct/status",
                "/health",
                "/inline/items",
                "/saved/items",
                "/v1/status"
            ],
            "{variant}"
        );
    }
}
