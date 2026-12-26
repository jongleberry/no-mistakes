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
