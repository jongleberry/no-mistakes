#[path = "cli_server_autoload.rs"]
mod autoload;
#[path = "cli_server/mount_gaps.rs"]
mod mount_gaps;
#[path = "cli_server/mount_gaps_spring.rs"]
mod mount_gaps_spring;
#[path = "cli_server/mount_gaps_symfony.rs"]
mod mount_gaps_symfony;
#[path = "cli_server_runtime.rs"]
mod runtime;
use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn server_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/server-ast-routes")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn server_routes_json_lists_routes() {
    let root = server_fixture("express");
    let root = root.to_str().unwrap();
    let output = run(&["server", "--root", root, "--json", "routes"]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json
        .as_array()
        .unwrap()
        .iter()
        .any(|r| { r["route"].as_str().unwrap_or("").contains("/api/v1/users") }));
    let search = json
        .as_array()
        .unwrap()
        .iter()
        .find(|route| route["route"] == "/api/v1/search")
        .expect("search route should be extracted");
    assert_eq!(search["queryParams"], serde_json::json!(["page", "term"]));
    let shapes = json
        .as_array()
        .unwrap()
        .iter()
        .find(|route| route["route"] == "/api/v1/query-shapes")
        .expect("query shape fixture route should be extracted");
    let params = shapes["queryParams"].as_array().unwrap();
    for param in [
        "array",
        "aliasValue",
        "call",
        "calls",
        "conditional",
        "elseBranch",
        "finallyBlock",
        "first",
        "forBody",
        "object",
        "switchOn",
        "tryBlock",
        "url",
        "whileLoop",
    ] {
        assert!(
            params.iter().any(|value| value == param),
            "missing query param {param}: {params:?}"
        );
    }
    assert!(
        !params
            .iter()
            .any(|value| value == "alias" || value == "ignored"),
        "non-query aliases should not be extracted: {params:?}"
    );
}

#[test]
fn server_contracts_reports_client_query_mismatches() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "contracts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json["routes"].as_array().unwrap().iter().any(|route| {
        route["route"] == "/api/v1/search"
            && route["queryParams"] == serde_json::json!(["page", "term"])
    }));
    assert!(json["mismatches"]
        .as_array()
        .unwrap()
        .iter()
        .any(|mismatch| {
            mismatch["matchedRoute"] == "/api/v1/search"
                && mismatch["missingParams"] == serde_json::json!(["unused"])
        }));
}

#[test]
fn server_edges_and_contracts_match_omitted_optional_parameters() {
    let root = server_fixture("optional-parameters");
    let root = root.to_str().unwrap();
    let report = |command| {
        let output = run(&["server", "--root", root, "--json", command]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let result = serde_json::json!({
        "routes": report("routes"),
        "edges": report("edges"),
        "contracts": report("contracts"),
    });
    insta::assert_snapshot!(
        "server_optional_parameters",
        serde_json::to_string_pretty(&result).unwrap()
    );
}

#[test]
fn server_contracts_public_api_reports_client_query_mismatches() {
    let root = server_fixture("express");
    let route_report = no_mistakes::server_routes::analyze_project(&root, None, &[])
        .expect("route report should analyze");
    let filters = vec!["backend/api/**".to_string()];
    let report =
        no_mistakes::server_routes::analyze_contracts(&root, None, &route_report, &filters)
            .expect("contracts should analyze");

    assert!(report.routes.iter().any(|route| {
        route.route == "/api/v1/search" && route.query_params == ["page", "term"]
    }));
    assert!(report.mismatches.iter().any(|mismatch| {
        mismatch.matched_route == "/api/v1/search" && mismatch.missing_params == ["unused"]
    }));
}

#[test]
fn server_contracts_public_api_falls_back_for_implicit_invalid_tsconfig() {
    let root = server_fixture("invalid-tsconfig");
    let route_report = no_mistakes::server_routes::analyze_project(&root, None, &[])
        .expect("route report should analyze");
    let report = no_mistakes::server_routes::analyze_contracts(&root, None, &route_report, &[])
        .expect("contracts should fall back to an empty tsconfig");

    assert!(report.routes.iter().any(|route| route.route == "/health"));
}

#[test]
fn server_contracts_supports_all_render_formats() {
    let root = server_fixture("express");
    for format in ["human", "md", "paths", "yml"] {
        let output = run(&[
            "server",
            "--root",
            root.to_str().unwrap(),
            "--format",
            format,
            "contracts",
        ]);

        assert!(
            output.status.success(),
            "{format} stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = stdout(&output);
        assert!(!stdout.is_empty(), "{format} should render contracts");
    }
}

#[test]
fn server_edges_human_shows_edges() {
    let root = server_fixture("express");
    let output = run(&["server", "--root", root.to_str().unwrap(), "edges"]);

    assert!(output.status.success());
    assert!(!stdout(&output).is_empty());
}

#[test]
fn server_related_json_shows_edges() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "related",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json.as_array().is_some());
}

#[test]
fn server_routes_human_format() {
    let root = server_fixture("express");
    let output = run(&["server", "--root", root.to_str().unwrap(), "routes"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("/api/v1/users"));
}

#[test]
fn server_routes_with_file_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "routes",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("/api/v1/users"));
}

#[test]
fn server_edges_json_format() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "edges",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json.as_array().is_some());
}

#[test]
fn server_edges_with_root_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "edges",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_related_human_format() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "related",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_routes_repeated_mixed_filters_keep_report_order_without_duplicates() {
    let root = server_fixture("express");
    let query = |filters: &[&str]| {
        let mut args = vec![
            "server",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "routes",
        ];
        args.extend_from_slice(filters);
        let output = run(&args);
        assert!(output.status.success());
        serde_json::from_str::<Vec<serde_json::Value>>(&stdout(&output)).unwrap()
    };
    let expected: Vec<_> = query(&[])
        .into_iter()
        .filter(|route| {
            route["file"] == "backend/api/users.ts" || route["route"] == "/api/v1/search"
        })
        .collect();
    assert!(expected.len() >= 2);
    assert_eq!(
        query(&[
            "/api/v1/search",
            "./backend/api/users.ts",
            "backend/api/users.ts",
            "/api/v1/search",
        ]),
        expected
    );
}

#[test]
fn server_routes_json_with_file_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(!json.as_array().unwrap().is_empty());
}

#[test]
fn server_edges_json_with_root_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "edges",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json.as_array().is_some());
}

#[test]
fn server_related_direction_deps() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "related",
        "backend/api/users.ts",
        "--direction",
        "deps",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_related_direction_dependents() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "related",
        "backend/api/users.ts",
        "--direction",
        "dependents",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_relative_root_is_resolved() {
    let output = Command::new(bin())
        .current_dir(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .unwrap(),
        )
        .args([
            "server",
            "--root",
            "test-cases/server-ast-routes/express/fixture",
            "routes",
        ])
        .output()
        .expect("no-mistakes should run");

    assert!(output.status.success());
}

#[test]
fn server_routes_preserves_acyclic_paths_through_cyclic_shared_mounts() {
    let root = server_fixture("cyclic-shared-mounts");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
    ]);

    assert!(output.status.success());
    let routes: Vec<serde_json::Value> = serde_json::from_str(&stdout(&output)).unwrap();
    let paths: Vec<_> = routes
        .iter()
        .filter_map(|route| route["route"].as_str())
        .collect();
    assert!(
        paths.contains(&"/z/y/x/a/leaf"),
        "expected /z/y/x/a/leaf in {paths:?}"
    );
    assert!(
        paths.contains(&"/z/a/leaf"),
        "expected /z/a/leaf in {paths:?}"
    );
}

#[test]
fn server_routes_follow_a_mount_imported_through_a_config_dir_alias() {
    // `control` spells the same alias as an ordinary relative path.
    for name in ["own", "shared", "control"] {
        let root = server_fixture("config-dir-alias").join(name);
        let root = root.to_str().unwrap();
        let output = run(&["server", "--root", root, "--json", "routes"]);

        assert!(output.status.success(), "{name}");
        let routes: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(routes[0]["route"], "/api/admin/*", "{name}: {routes}");

        // The producer imports its queue through the same alias.
        let output = run(&["queues", "check", "--root", root, "--json"]);
        assert_eq!(output.status.code(), Some(1), "{name}");
    }
}

#[test]
fn server_routes_follow_a_mount_imported_through_a_package_alias() {
    // An installed package, and one that links to a folder of the repository.
    // A package whose config does not parse only loses the alias.
    for (name, route) in [
        ("installed", "/api/admin/*"),
        ("linked", "/api/admin/*"),
        ("invalid", "/admin/*"),
    ] {
        let root = server_fixture("package-alias").join(name);
        let root = root.to_str().unwrap();
        let output = run(&["server", "--root", root, "--json", "routes"]);

        assert!(output.status.success(), "{name}");
        let routes: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(routes[0]["route"], route, "{name}: {routes}");

        let output = run(&[
            "dependencies",
            "src/backend/api/users.ts",
            "--root",
            root,
            "--tsconfig",
            "tsconfig.json",
            "--format",
            "paths",
        ]);
        assert!(output.status.success(), "{name}");
        assert_eq!(
            stdout(&output).contains("admin-router.ts"),
            name != "invalid",
            "{name}: {}",
            stdout(&output)
        );
    }
}

#[test]
fn listed_python_route_is_a_diagnostic_without_a_route() {
    let root = server_fixture("source-policy");
    let report = no_mistakes::server_routes::analyze_project(&root, None, &[]).unwrap();
    assert_eq!(report.routes.len(), 1);
    assert_eq!(report.routes[0].file, "control.py");
    assert!(report
        .diagnostics
        .iter()
        .any(|d| { d.file == "listed.py" && d.message.contains("filesystem.skipFiles") }));
}
