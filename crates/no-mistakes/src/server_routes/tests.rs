pub(crate) mod session_lang;

use super::*;
use crate::codebase::ts_source::facts::react_analysis::server::{Binding, MountSite};
use crate::server_routes::model::{FileFacts, FileFactsMap, ImportBinding, RouteSite};
use std::path::{Path, PathBuf};

mod extra;
mod method_and_affix;

pub(super) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/server-ast-routes")
        .join(name)
        .join("fixture")
}

pub(super) fn root_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes")
        .join(name)
}

fn gitignore_fixture() -> tempfile::TempDir {
    let fixture = crate::test_support::materialize_gitignore_fixture("pass3-visibility");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    fixture
}

#[test]
fn express_project_reports_route_edges() {
    let report = analyze_project(&fixture("express"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/v1/users/*" && route.method == "get"));
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from == "backend/api/users.ts" && edge.to == "/api/v1/users/*"));
}

#[test]
fn configured_mounts_and_client_calls_share_canonical_relationships() {
    let fixture =
        crate::test_support::materialize_saved_fixture(&root_fixture("canonical-relationships"));
    let root = fixture.path().canonicalize().unwrap();
    let prepared = prepare_analysis(&root, None).unwrap();
    assert!(
        crate::codebase::testing_analysis::test_filter::TestFileFilter::new(
            &root,
            prepared.config.as_ref().unwrap(),
        )
        .is_match(&root, &root.join("backend/client.test.ts"))
    );
    assert_eq!(
        prepared.facts[&root.join("backend/client.ts")]
            .route_refs
            .len(),
        1,
        "client references must be collected in the route session"
    );
    let report = analyze_project_with_prepared(&prepared, &[]).unwrap();
    let route = "/api/v1/users/*".to_string();
    let server_edge = Edge {
        from: "backend/api/users.ts".to_string(),
        to: route.clone(),
        kind: EdgeKind::ServerRoute,
    };
    assert!(report.edges.contains(&server_edge));
    assert!(report
        .edges
        .iter()
        .all(|edge| edge.from != "backend/client.test.ts"));
    for route in ["/api/v1/imported/*", "/api/v1/local/*", "/api/v1/users/*"] {
        assert!(
            report.edges.contains(&Edge {
                from: "backend/client.ts".to_string(),
                to: route.to_string(),
                kind: EdgeKind::ClientCall,
            }),
            "missing {route}: {:?}",
            report.edges
        );
    }

    let indexed = analyze_project_with_prepared_indexed(&prepared, &[]).unwrap();
    assert_eq!(indexed.edge_view(&[], None), report.edges);
    assert_eq!(
        indexed.related(&["backend/client.ts".to_string()], RelatedDirection::Deps),
        vec![
            Edge {
                from: "backend/client.ts".to_string(),
                to: "/api/v1/imported/*".to_string(),
                kind: EdgeKind::ClientCall,
            },
            Edge {
                from: "backend/client.ts".to_string(),
                to: "/api/v1/local/*".to_string(),
                kind: EdgeKind::ClientCall,
            },
            Edge {
                from: "backend/client.ts".to_string(),
                to: "/api/v1/users/*".to_string(),
                kind: EdgeKind::ClientCall,
            },
        ]
    );
    assert_eq!(
        indexed.related(&[route], RelatedDirection::Dependents),
        vec![
            Edge {
                from: "/api/v1/users/*".to_string(),
                to: "backend/api/users.ts".to_string(),
                kind: EdgeKind::ServerRoute,
            },
            Edge {
                from: "/api/v1/users/*".to_string(),
                to: "backend/client.ts".to_string(),
                kind: EdgeKind::ClientCall,
            },
            Edge {
                from: "/api/v1/users/*".to_string(),
                to: "backend/excluded-client.ts".to_string(),
                kind: EdgeKind::ClientCall,
            },
        ]
    );
}

#[test]
fn named_concise_arrow_handler_preserves_contract_query_params() {
    let fixture =
        crate::test_support::materialize_saved_fixture(&root_fixture("named-concise-handler"));
    let root = fixture.path().canonicalize().unwrap();
    let prepared = prepare_analysis(&root, None).unwrap();
    let routes = analyze_project_with_prepared(&prepared, &[]).unwrap();
    let contracts = analyze_contracts_with_prepared(&prepared, &routes, &[]).unwrap();

    assert!(contracts
        .routes
        .iter()
        .any(|route| route.route == "/search" && route.query_params == ["term"]));
    assert!(contracts
        .client_refs
        .iter()
        .any(|client| { client.route == "/search" && client.query_params == ["term", "unused"] }));
    assert!(contracts.mismatches.iter().any(|mismatch| {
        mismatch.matched_route == "/search" && mismatch.missing_params == ["unused"]
    }));
}

#[test]
fn filters_exclude_client_call_sources_without_broadening_route_definitions() {
    let fixture =
        crate::test_support::materialize_saved_fixture(&root_fixture("canonical-relationships"));
    let root = fixture.path().canonicalize().unwrap();
    let report = analyze_project(&root, None, &["backend/api/users.ts".to_string()]).unwrap();
    assert!(report
        .edges
        .iter()
        .all(|edge| edge.kind == EdgeKind::ServerRoute));
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from == "backend/api/users.ts"));
}

#[test]
fn filtered_client_sources_keep_imported_helper_resolution() {
    let fixture =
        crate::test_support::materialize_saved_fixture(&root_fixture("canonical-relationships"));
    let root = fixture.path().canonicalize().unwrap();
    // `hrefs.ts` is intentionally omitted: filters select client callers,
    // while the prepared resolver still sees imported helper modules.
    let filters = [
        "backend/api/users.ts".to_string(),
        "backend/client.ts".to_string(),
        "backend/index.ts".to_string(),
    ];
    let prepared = prepare_analysis(&root, None).unwrap();
    let indexed = analyze_project_with_prepared_indexed(&prepared, &filters).unwrap();
    let expected = vec![
        Edge {
            from: "backend/client.ts".to_string(),
            to: "/api/v1/imported/*".to_string(),
            kind: EdgeKind::ClientCall,
        },
        Edge {
            from: "backend/client.ts".to_string(),
            to: "/api/v1/local/*".to_string(),
            kind: EdgeKind::ClientCall,
        },
        Edge {
            from: "backend/client.ts".to_string(),
            to: "/api/v1/users/*".to_string(),
            kind: EdgeKind::ClientCall,
        },
    ];
    assert_eq!(
        indexed.related(&["backend/client.ts".to_string()], RelatedDirection::Deps),
        expected
    );
    assert!(indexed.edge_view(&[], None).iter().all(|edge| {
        edge.from != "backend/excluded-client.ts" && edge.to != "backend/excluded-client.ts"
    }));
}

#[test]
fn hono_project_reports_prefixed_routes() {
    let report = analyze_project(&fixture("hono"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/posts/*" && route.method == "get"));
    assert!(report
        .routes
        .iter()
        .any(|route| { route.route == "/api/posts/*/comments" && route.method == "get" }));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/posts/*/likes" && route.method == "post"));
}

#[test]
fn koa_router_named_routes_and_mounts_are_supported() {
    let report = analyze_project(&fixture("koa-router"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/users/*" && route.method == "delete"));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/users/*/profile" && route.method == "get"));
}

#[test]
fn related_crosses_route_edges() {
    let report = analyze_project(&fixture("express"), None, &[]).unwrap();
    let edges = related(
        &report,
        &["backend/api/users.ts".to_string()],
        RelatedDirection::Deps,
    );
    assert!(edges.iter().any(|edge| edge.to == "/api/v1/users/*"));
}

#[test]
fn filters_limit_discovered_sources() {
    let report = analyze_project(
        &fixture("express"),
        None,
        &["backend/api/users.ts".to_string()],
    )
    .unwrap();
    assert_eq!(report.summary.total_files, 1);
}

#[test]
fn configured_project_routes_constrain_sources_and_skip_tests() {
    let report = analyze_project(&fixture("configured-routes"), None, &[]).unwrap();

    assert_eq!(report.summary.total_files, 1);
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/users/*" && route.method == "get"));
    assert!(!report
        .routes
        .iter()
        .any(|route| route.route == "/api/test-only"));
    assert!(!report
        .routes
        .iter()
        .any(|route| route.route == "/api/ignored"));
}

#[test]
fn explicit_filters_narrow_configured_project_routes() {
    let report = analyze_project(
        &fixture("configured-routes"),
        None,
        &["backend/services/ignored.ts".to_string()],
    )
    .unwrap();

    assert_eq!(report.summary.total_files, 0);
    assert!(report.routes.is_empty());
}

#[test]
fn mixed_framework_shapes_are_supported() {
    let report = analyze_project(&fixture("mixed"), None, &[]).unwrap();
    for expected in [
        "/array/*",
        "/array/*/edit",
        "/api-server/*",
        "/books/*",
        "/matched/*",
        "/v1/koa/*",
        "/child/hono-child/*",
        "/paren/*",
        "/v1/shared/status",
        "/v2/shared/status",
    ] {
        assert!(
            report.routes.iter().any(|route| route.route == expected),
            "missing {expected}"
        );
    }
    assert!(!report
        .routes
        .iter()
        .any(|route| route.route == "not-a-route"));
}

#[test]
fn modular_mounts_apply_prefixes_across_files() {
    let report = analyze_project(&fixture("modular"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/api/*" && route.file == "backend/api/users.ts"));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/equals/*" && route.file == "backend/api/users.ts"));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/legacy/*" && route.file == "backend/api/legacy.ts"));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/admin" && route.file == "backend/api/admin.ts"));
}

#[test]
fn server_routes_ignore_automatic_ignored_tsconfig_and_sources_but_honor_explicit_config() {
    let fixture = gitignore_fixture();
    let automatic = analyze_project(fixture.path(), None, &[]).unwrap();
    assert!(automatic
        .routes
        .iter()
        .any(|route| route.route == "/visible"));
    assert!(!automatic
        .routes
        .iter()
        .any(|route| route.route == "/api/visible" || route.route == "/ignored"));

    let explicit = analyze_project(fixture.path(), Some(Path::new("tsconfig.json")), &[]).unwrap();
    assert!(explicit
        .routes
        .iter()
        .any(|route| route.route == "/api/visible"));
    assert!(!explicit
        .routes
        .iter()
        .any(|route| route.route == "/ignored"));
}

#[test]
fn pass5a_prepared_server_routes_match_public_wrapper_output() {
    let fixture = gitignore_fixture();
    let public = analyze_project(fixture.path(), None, &[]).unwrap();
    let prepared = prepare_analysis(fixture.path(), None).unwrap();
    let reused = analyze_project_with_prepared(&prepared, &[]).unwrap();

    assert_eq!(
        serde_json::to_value(reused).unwrap(),
        serde_json::to_value(public).unwrap()
    );
}

#[test]
fn related_dependents_and_both_are_supported() {
    let report = analyze_project(&fixture("mixed"), None, &[]).unwrap();
    let dependents = related(
        &report,
        &["/api-server/*".to_string()],
        RelatedDirection::Dependents,
    );
    assert!(dependents
        .iter()
        .any(|edge| edge.to == "backend/api/routes.ts"));
    let both = related(
        &report,
        &["backend/api/routes.ts".to_string()],
        RelatedDirection::Both,
    );
    assert!(both.iter().any(|edge| edge.to == "/matched/*"));
}

#[test]
fn normalize_handles_root_queries_braced_wildcards_and_empty_joins() {
    assert_eq!(normalize::join_paths("", "users/"), "/users");
    assert_eq!(normalize::join_paths("/", "/users?x#y"), "/users");
    assert_eq!(normalize::join_paths("/api", ""), "/api");
    assert_eq!(
        normalize::normalize_route("/files/{*rest}/tail"),
        "/files/**/tail"
    );
    assert_eq!(normalize::normalize_route(""), "/");
}

#[test]
fn related_with_unknown_root_stops_on_empty_frontier() {
    let report = analyze_project(&fixture("express"), None, &[]).unwrap();
    let edges = related(
        &report,
        &["backend/api/missing.ts".to_string()],
        RelatedDirection::Deps,
    );

    assert!(edges.is_empty());
}

include!("tests/mounts.rs");

#[test]
fn indexed_server_projection_matches_compatibility_projection() {
    let root = fixture("express");
    let plain = analyze_project(&root, None, &[]).unwrap();
    let indexed = analyze_project_indexed(&root, None, &[]).unwrap();
    assert_eq!(indexed.report().edges, plain.edges);
    let roots = vec!["backend/api/users.ts".to_string()];
    assert_eq!(
        indexed.edge_view(&roots, None),
        crate::cli::edge_view(&plain.edges, &roots, None)
    );
    assert_eq!(
        indexed.related(&roots, RelatedDirection::Both),
        related(&plain, &roots, RelatedDirection::Both)
    );
}

#[test]
fn stored_client_calls_match_braced_and_literal_server_routes() {
    let root = PathBuf::from("/repo");
    let server = root.join("server.ts");
    let client = root.join("client.dart");
    let route_site = |raw_path: &str| RouteSite {
        file: server.clone(),
        line: 1,
        binding: String::new(),
        method: "*".to_string(),
        raw_path: raw_path.to_string(),
        path: raw_path.to_string(),
        query_params: Vec::new(),
        framework: Framework::Heuristic,
        implicit_head: false,
    };
    let routes = vec![route_site("/users/{id}"), route_site("/health")];
    let mut facts = FileFactsMap::from_iter([
        (
            server,
            FileFacts {
                routes,
                ..Default::default()
            },
        ),
        (
            client,
            FileFacts {
                client_calls: vec!["/users/42".to_string(), "/health".to_string()],
                ..Default::default()
            },
        ),
    ]);
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        paths: Vec::new(),
        base_url: None,
    };
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let report = graph::build_report_with_resolver(&root, &mut facts, None, &resolver);
    assert!(report.edges.contains(&Edge {
        from: "client.dart".to_string(),
        to: "/users/{id}".to_string(),
        kind: EdgeKind::ClientCall,
    }));
    assert!(report.edges.contains(&Edge {
        from: "client.dart".to_string(),
        to: "/health".to_string(),
        kind: EdgeKind::ClientCall,
    }));
}

#[test]
fn msw_handlers_leave_shadowed_router_visible() {
    let report = analyze_project(&fixture("msw-handlers"), None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/direct", "/live", "/nested"]);
}
