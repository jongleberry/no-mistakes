use crate::server_routes::{
    analyze_project, analyze_project_with_prepared, analyze_project_with_prepared_indexed,
    prepare_analysis_with_shared_facts, prepare_analysis_with_shared_facts_and_session,
    RelatedDirection,
};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/server-ast-routes")
        .join(name)
        .join("fixture")
}

#[test]
fn tsconfig_paths_resolve_mounted_routers() {
    let root = fixture("tsconfig-paths");
    let report = analyze_project(&root, Some(&root.join("tsconfig.json")), &[]).unwrap();
    let relative =
        analyze_project(&root, Some(std::path::Path::new("tsconfig.json")), &[]).unwrap();

    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/users/*" && route.file == "src/routes/users.ts"));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/cjs/ping" && route.file == "src/routes/common.cts"));
    assert_eq!(relative.routes, report.routes);
}

#[test]
fn implicit_invalid_tsconfig_falls_back_but_explicit_errors() {
    let root = fixture("invalid-tsconfig");

    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.routes.iter().any(|route| route.route == "/health"));

    let err = analyze_project(&root, Some(&root.join("tsconfig.json")), &[]).unwrap_err();
    assert!(format!("{err:#}").contains("loading tsconfig"));
}

#[test]
fn server_routes_rejects_invalid_discovered_configuration() {
    let rejected_syntax = analyze_project(&fixture("malformed-config"), None, &[]).unwrap_err();
    assert!(rejected_syntax.to_string().contains(".no-mistakes.yml"));
    let rejected_glob = analyze_project(&fixture("invalid-route-glob"), None, &[]).unwrap_err();
    assert!(rejected_glob.to_string().contains(".routes[0]"));
}

#[test]
fn shared_fact_compatibility_preparation_matches_session_preparation() {
    let root = fixture("express").canonicalize().unwrap();
    let source_files = crate::codebase::ts_source::discover_files(&root, &[]);
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        paths: Vec::new(),
        base_url: None,
    };
    let config = crate::config::v2::NoMistakesConfig::default();
    let mut graph_context = crate::codebase::ts_source::facts::TsFactContext::new(&root);
    crate::server_routes::configure_fact_context(&mut graph_context, &root, &config);
    let shared = crate::codebase::check_facts::collect_check_facts(
        &root,
        source_files.clone(),
        crate::codebase::check_facts::CheckFactPlan {
            graph: crate::codebase::ts_source::facts::TsFactPlan {
                route_refs: true,
                server_routes: true,
                ..Default::default()
            },
            graph_context,
            ..Default::default()
        },
    );

    let compatibility =
        prepare_analysis_with_shared_facts(&root, &tsconfig, &config, &source_files, &shared);
    let session_aware = prepare_analysis_with_shared_facts_and_session(
        &root,
        &tsconfig,
        &config,
        &source_files,
        &shared,
        crate::codebase::analysis_session::AnalysisSession::disabled(),
    );
    assert!(compatibility.session.observer().is_none());

    let compatibility_report = analyze_project_with_prepared(&compatibility, &[]).unwrap();
    let session_report = analyze_project_with_prepared(&session_aware, &[]).unwrap();
    assert!(compatibility_report
        .routes
        .iter()
        .any(|route| route.route == "/api/v1/users/*" && route.method == "get"));
    assert_eq!(
        serde_json::to_value(&compatibility_report).unwrap(),
        serde_json::to_value(&session_report).unwrap()
    );

    let compatibility_indexed = analyze_project_with_prepared_indexed(&compatibility, &[]).unwrap();
    let session_indexed = analyze_project_with_prepared_indexed(&session_aware, &[]).unwrap();
    let roots = vec!["backend/api/users.ts".to_string()];
    assert_eq!(
        compatibility_indexed.edge_view(&roots, None),
        session_indexed.edge_view(&roots, None)
    );
    assert_eq!(
        compatibility_indexed.related(&roots, RelatedDirection::Both),
        session_indexed.related(&roots, RelatedDirection::Both)
    );
}

#[test]
fn native_http_evidence_builds_one_project_filter_for_all_collectors() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/native-http-evidence");
    let observer = crate::diagnostics::InvocationObserver::new(true);
    crate::diagnostics::with_observer(Some(observer.clone()), || {
        crate::server_routes::analyze_project_indexed(&root, None, &[]).unwrap();
    });
    // Counting discovery passes catches repeated MSBuild work independently of host speed.
    assert_eq!(
        observer.snapshot().work.get("test_filter.project_filters"),
        Some(&1)
    );
}

#[test]
fn hono_audit_constructor_chain_preserves_mounted_verbs_and_lines() {
    let report = analyze_project(&fixture("hono-chain"), None, &[]).unwrap();
    assert_eq!(report.routes.len(), 2);
    for (method, line) in [("get", 3), ("post", 4)] {
        assert!(report.routes.iter().any(|route| {
            route.route == "/park/owls"
                && route.method == method
                && route.line == line
                && route.framework == crate::server_routes::types::Framework::Hono
        }));
    }
}

#[test]
fn hono_audit_search_parameter_lookup_is_not_a_registration() {
    let report = analyze_project(&fixture("hono-lookup"), None, &[]).unwrap();
    assert!(report.routes.is_empty());
}

#[test]
fn hono_audit_middleware_contributes_query_keys_to_contracts() {
    let root = fixture("hono-middle");
    let report = analyze_project(&root, None, &[]).unwrap();
    let contracts = crate::server_routes::analyze_contracts(&root, None, &report, &[]).unwrap();
    assert_eq!(contracts.routes[0].query_params, ["area"]);
    assert_eq!(contracts.client_refs.len(), 1);
    assert!(contracts.mismatches.is_empty());
}

#[test]
fn hono_audit_negated_query_guard_reads_the_key() {
    let report = analyze_project(&fixture("hono-guard"), None, &[]).unwrap();
    assert_eq!(report.routes[0].query_params, ["zone"]);
}

#[test]
fn hono_audit_named_parent_contributes_mount_only_once() {
    let report = analyze_project(&fixture("hono-bound"), None, &[]).unwrap();
    assert_eq!(report.routes.len(), 1);
    assert_eq!(report.routes[0].route, "/north/fish");
}

#[test]
fn hono_audit_registration_order_matches_constructor_and_bound_chains() {
    for case in ["hono-sprig", "hono-tarn"] {
        let report = analyze_project(&fixture(case), None, &[]).unwrap();
        assert!(
            report.diagnostics.is_empty(),
            "{case}: {:?}",
            report.diagnostics
        );
        let mut actual: Vec<_> = report
            .routes
            .iter()
            .map(|r| (r.method.as_str(), r.route.as_str()))
            .collect();
        actual.sort_unstable();
        assert_eq!(
            actual,
            [
                ("all", "/bog"),
                ("all", "/brook/*"),
                ("all", "/hill/top/sky"),
                ("all", "/reed"),
                ("delete", "/twig"),
                ("get", "/elm"),
                ("get", "/hill/top/cloud"),
                ("get", "/hill/top/grove/leaf"),
                ("get", "/hill/top/sun"),
                ("get", "/nest/egg"),
                ("get", "/oak"),
                ("get", "/rain"),
                ("get", "/twig"),
                ("options", "/reed"),
                ("patch", "/elm"),
                ("patch", "/hill/top/ledge"),
                ("post", "/hill/top"),
                ("post", "/hill/top/wind"),
                ("post", "/twig"),
                ("put", "/elm"),
                ("put", "/hill/top/wind"),
                ("put", "/oak"),
                ("put", "/reed"),
            ],
            "{case}"
        );
    }
}

#[test]
fn hono_audit_unknown_paths_do_not_fall_back_to_root_or_previous_paths() {
    let report = analyze_project(&fixture("hono-mist"), None, &[]).unwrap();
    assert_eq!(report.routes.len(), 1);
    assert_eq!(report.routes[0].route, "/clear");
    let lines: Vec<_> = report.diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(lines, [4, 7, 8, 9, 10, 15, 16]);
}

#[test]
fn hono_audit_default_export_composes_only_subsequent_prefixes() {
    let report = analyze_project(&fixture("hono-ridge"), None, &[]).unwrap();
    let mut routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.line, r.method.as_str(), r.raw_path.as_str()))
        .collect();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            (4, "get", "/fern"),
            (7, "get", "/pine/cone/seed"),
            (8, "post", "/pine/cone/seed")
        ]
    );
}

#[test]
fn hono_factories_and_imported_handlers_preserve_registration_state() {
    let report = analyze_project(&fixture("hono-lark"), None, &[]).unwrap();
    let mut routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.line, r.method.as_str(), r.route.as_str()))
        .collect();
    routes.sort_unstable();
    // Hono 4.13.27 stores one entry per handler. The inventory groups each call.
    assert_eq!(
        routes,
        [
            ("app.ts", 8, "all", "/*"),
            ("app.ts", 9, "get", "/*"),
            ("app.ts", 11, "post", "/nest"),
            ("app.ts", 12, "patch", "/nest"),
            ("app.ts", 16, "all", "/nest"),
            ("app.ts", 17, "all", "/*"),
            ("app.ts", 18, "put", "/*"),
            ("app.ts", 19, "all", "/*"),
            ("app.ts", 20, "delete", "/*"),
            ("app.ts", 21, "all", "/*"),
            ("app.ts", 22, "options", "/*"),
            ("paths.ts", 7, "get", "/perch"),
            ("paths.ts", 13, "get", "/brook"),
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
            (8, "Cannot resolve Hono route path"),
            (11, "Cannot resolve Hono route path"),
        ]
    );
}

#[test]
fn hono_imported_paths_computed_verbs_and_scoped_apps() {
    let report = analyze_project(&fixture("hono-birch"), None, &[]).unwrap();
    let mut routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.route.as_str()))
        .collect();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            ("get", "/birch"),
            ("get", "/clear"),
            ("get", "/crane"),
            ("get", "/elm"),
            ("get", "/finch"),
            ("get", "/hill/wren"),
            ("get", "/pond/duck"),
            ("patch", "/elm"),
            ("post", "/birch"),
            ("post", "/hill/robin"),
            ("put", "/hill/robin"),
        ]
    );
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].line, 8);
    assert_eq!(
        report.diagnostics[0].message,
        "Cannot resolve Hono route path"
    );
}

#[test]
fn hono_audit_pathless_middleware_and_inline_children() {
    let report = analyze_project(&fixture("hono-wren"), None, &[]).unwrap();
    assert!(report.diagnostics.is_empty());
    let mut routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.route.as_str()))
        .collect();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            ("all", "/*"),
            ("all", "/bank/keel"),
            ("get", "/bank/raft/oar"),
            ("post", "/*"),
            ("put", "/bank/keel"),
        ]
    );
}

#[test]
fn koa_nested_prefixes_only_expose_complete_mounts() {
    for (name, method, expected) in [
        ("koa-canopy", "all", "/canopy/grove/east/birds/*"),
        ("koa-grove", "get", "/grove/birds"),
    ] {
        let root = fixture(name);
        let report = analyze_project(&root, None, &[]).unwrap();
        assert_eq!(report.routes.len(), 1);
        let route = &report.routes[0];
        assert_eq!(route.route, expected);
        assert_eq!(route.method, method);
        assert_eq!(
            route.framework,
            crate::server_routes::types::Framework::KoaRouter
        );
        let edges = super::related(&report, &["app.ts".to_owned()], RelatedDirection::Deps);
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].to, expected);
        let contracts = crate::server_routes::analyze_contracts(&root, None, &report, &[]).unwrap();
        assert_eq!(contracts.routes.len(), 1);
        assert_eq!(contracts.routes[0].route, expected);
        assert_eq!(contracts.routes[0].query_params, ["tone"]);
    }
}

#[test]
fn hono_mallow_resolves_named_values_and_mounts_before_filtering() {
    let root = fixture("hono-mallow");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.line, r.method.as_str(), r.route.as_str()))
        .collect();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            (6, "get", "/mallow"),
            (7, "get", "/mallow/bank/finch"),
            (7, "post", "/mallow"),
            (8, "put", "/mallow/reed"),
            (10, "get", "/mallow/seed"),
            (13, "all", "/mallow/*"),
            (14, "all", "/mallow/*"),
            (15, "get", "/mallow/clear"),
        ]
    );
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| (d.file.as_str(), d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        warnings,
        [
            ("app.ts", 11, "Cannot resolve Hono route path"),
            ("app.ts", 12, "Cannot resolve Hono route path"),
            ("unknown.ts", 4, "Cannot resolve Hono route path"),
            ("unknown.ts", 5, "Cannot resolve Hono child app"),
        ]
    );
    for file in ["app.ts", "fern.ts"] {
        let filtered = analyze_project(&root, None, &[file.into()]).unwrap();
        assert_eq!(filtered.summary.total_files, 1);
        assert!(filtered
            .routes
            .iter()
            .eq(report.routes.iter().filter(|r| r.file == file)));
        assert!(filtered
            .diagnostics
            .iter()
            .eq(report.diagnostics.iter().filter(|d| d.file == file)));
    }
}

#[test]
fn koa_sorrel_local_constructor_uses_chained_and_exported_evidence() {
    let report = analyze_project(&fixture("koa-sorrel"), None, &[]).unwrap();
    assert!(report.diagnostics.is_empty());
    let mut routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| {
            assert_eq!(r.framework, crate::server_routes::Framework::KoaRouter);
            r.route.as_str()
        })
        .collect();
    routes.sort_unstable();
    assert_eq!(routes, ["/dune/sorrel", "/glen/sorrel", "/mire/sorrel"]);
}

#[test]
fn hono_willow_member_middleware_and_factory_mounts_survive_filters() {
    let root = fixture("hono-willow");
    let report = analyze_project(&root, None, &[]).unwrap();
    let routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.line, r.method.as_str(), r.route.as_str()))
        .collect();
    assert_eq!(
        routes,
        [
            ("app.ts", 7, "all", "/*"),
            ("app.ts", 7, "post", "/*"),
            ("app.ts", 12, "get", "/local/here"),
            ("leaf.ts", 3, "get", "/api/v1/item"),
            ("leaf.ts", 3, "get", "/other/v1/item"),
            ("middleware.ts", 6, "all", "/*"),
            ("middleware.ts", 7, "all", "/*"),
            ("middleware.ts", 8, "all", "/*"),
            ("middleware.ts", 9, "all", "/*"),
            ("middleware.ts", 10, "all", "/*"),
            ("router.ts", 4, "get", "/api/info"),
            ("router.ts", 4, "get", "/other/info"),
            ("users.ts", 2, "get", "/users/me"),
        ]
    );
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| (d.file.as_str(), d.line, d.message.as_str()))
        .collect();
    assert_eq!(
        warnings,
        [
            ("app.ts", 8, "Cannot resolve Hono route path"),
            ("app.ts", 14, "Cannot resolve Hono child app"),
            ("middleware.ts", 11, "Cannot resolve Hono route path"),
            ("middleware.ts", 12, "Cannot resolve Hono route path"),
        ]
    );
    for file in ["app.ts", "router.ts", "users.ts", "leaf.ts"] {
        let filtered = analyze_project(&root, None, &[file.into()]).unwrap();
        assert_eq!(filtered.summary.total_files, 1);
        assert!(filtered
            .routes
            .iter()
            .eq(report.routes.iter().filter(|r| r.file == file)));
        assert!(filtered
            .diagnostics
            .iter()
            .eq(report.diagnostics.iter().filter(|d| d.file == file)));
    }
}

#[test]
fn hono_mount_follows_exported_app_alias() {
    let report = analyze_project(&fixture("hono-app-alias"), None, &[]).unwrap();
    assert_eq!(report.routes.len(), 1);
    assert_eq!(report.routes[0].route, "/store/items");
}
