use std::path::PathBuf;
use std::process::{Command, Output};

pub(super) fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/nextjs-fetches/cli/fixture")
            .join(name),
    )
}

pub(super) fn fetches_cmd() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    // Each integration child gets its own invocation lock, including stderr checks.
    cmd.env(
        "CARGO_BIN_EXE_no-mistakes",
        env!("CARGO_BIN_EXE_no-mistakes"),
    );
    cmd.arg("fetches");
    cmd
}

pub(super) fn run_ok(cmd: &mut Command) -> String {
    let output = cmd.output().unwrap();
    assert_success(&output);
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "expected exit 0, got {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

#[test]
fn test_cli_no_fetches() {
    let root = fixture("no-fetches");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("(no fetches found)"), "{stdout}");
}

#[test]
fn test_cli_matches_explicit_target_file() {
    let root = fixture("matches-explicit-target-file");
    let page = root.join("app/page.tsx");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&page);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/explicit-target"), "{stdout}");
}

// The saved fixture chain is intentionally a valid import-and-call path.
#[test]
fn test_cli_target_file_match_uses_import_chain() {
    let root = fixture("target-file-match-uses-import-chain");
    let target = root.join("app/target.ts");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&target);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/targeted"), "{stdout}");
}

#[test]
fn test_cli_target_matching_uses_layout_wrapper_chain() {
    let root = fixture("target-matching-uses-layout-wrapper-chain");
    let page = root.join("app/dashboard/page.tsx");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&page);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/layout"), "{stdout}");
}

#[test]
fn test_cli_target_file_match_uses_layout_import_chain() {
    let root = fixture("target-file-match-uses-layout-import-chain");
    let target = root.join("app/dashboard/target.ts");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&target);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/page"), "{stdout}");
}

#[test]
fn test_cli_includes_page_and_layout_routes_by_default() {
    let root = fixture("includes-page-and-layout-routes-by-default");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/page"), "{stdout}");
    assert!(stdout.contains("/api/layout"), "{stdout}");
}

#[test]
fn test_cli_includes_client_side_cached_duplicates() {
    let root = fixture("includes-client-side-cached-duplicates");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("Cached API Calls: 2"), "{stdout}");
    assert!(stdout.contains("## Duplicates"), "{stdout}");
}

#[test]
fn test_cli_follows_imports_when_analyzing_routes() {
    let root = fixture("follows-imports-when-analyzing-routes");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/users"), "{stdout}");
}

#[test]
fn test_cli_target_missing_reports_unmatched_error() {
    let root = fixture("target-missing-reports-unmatched-error");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg("does-not-exist.ts");
    let output = cmd.output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Error: targets not found"), "{stderr}");
}

#[test]
fn v2_config_nextjs_project_root_used_for_route_scanning() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-fetches/v2-project-root/fixture");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let _ = run_ok(&mut cmd);
}

fn binding_routes(case: &str, targets: &[&str]) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-fetches")
        .join(case)
        .join("fixture");
    let stdout = run_ok(
        fetches_cmd()
            .arg("--root")
            .arg(root)
            .args(["--config", ".no-mistakes.yml", "--format", "json"])
            .args(targets),
    );
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(report.get("incompleteFiles").is_none(), "{stdout}");
    report
}

fn binding_report(case: &str, targets: &[&str]) -> serde_json::Value {
    let report = binding_routes(case, targets);
    assert_eq!(report["summary"]["totalRoutes"], 1);
    report
}

#[test]
fn binding_lazy_loader_reaches_the_component_and_matches_a_file_target() {
    for targets in [&[][..], &["web/components/LazyFetch.tsx"][..]] {
        let report = binding_report("lazy-fetch", targets);
        let route = &report["routes"][0];
        assert_eq!(route["route"], "/lazy-fetch");
        assert_eq!(report["summary"]["totalApiCalls"], 1);
        let call = &route["apiCalls"][0];
        assert_eq!(call["path"], "/api/pastebin/lazy-component");
        assert_eq!(call["file"], "web/components/LazyFetch.tsx");
        assert_eq!(call["rsc"], true);
    }
}

#[test]
fn binding_distinct_static_paths_are_not_duplicates() {
    let report = binding_report("path-constants", &[]);
    let summary = &report["summary"];
    assert_eq!(summary["totalApiCalls"], 4);
    assert_eq!(summary["uniqueApiCalls"], 4);
    assert_eq!(summary["dynamicApiCalls"], 1);
    assert_eq!(report["duplicates"], serde_json::json!([]));
    assert_eq!(report["unsupported"].as_array().unwrap().len(), 1);
    assert_eq!(report["unsupported"][0]["line"], 7);
    let mut resolved: Vec<_> = report["routes"][0]["apiCalls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|call| call["dynamic"] == false && call["unsupported"] == false)
        .map(|call| {
            (
                call["rawPath"].as_str().unwrap(),
                call["path"].as_str().unwrap(),
            )
        })
        .collect();
    resolved.sort_unstable();
    assert_eq!(
        resolved,
        [
            ("JOINED_PRODUCT_PATH", "/api/pastebin/products/joined"),
            ("PRODUCT_CONSTANT_PATH", "/api/pastebin/products/constants"),
            (
                "STATIC_TEMPLATE_PRODUCT_PATH",
                "/api/pastebin/products/template-static"
            ),
        ]
    );
}

#[test]
fn binding_identity_and_reexports_keep_only_proven_paths() {
    let report = binding_report("static-bindings", &[]);
    assert_eq!(report["summary"]["clientApiCalls"], 2);
    let mut paths: Vec<_> = report["routes"][0]["apiCalls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|call| call["dynamic"] == false)
        .map(|call| call["path"].as_str().unwrap())
        .collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/api/Card",
            "/api/Footer",
            "/api/binary",
            "/api/direct",
            "/api/fallback",
            "/api/forwarded",
            "/api/local",
            "/api/renamed",
            "/api/starred"
        ]
    );
    let mut dynamic: Vec<_> = report["unsupported"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| call["rawPath"].as_str().unwrap())
        .collect();
    dynamic.sort_unstable();
    assert_eq!(
        dynamic,
        [
            r#""1" - "2""#,
            "absent",
            "alias",
            "loop",
            "mutable",
            "path",
            "unknown"
        ]
    );
}

#[test]
fn binding_imported_lazy_wrappers_keep_their_own_route_and_client_side() {
    let report = binding_routes("imported-lazy", &[]);
    assert_eq!(report["summary"]["clientApiCalls"], 3);
    assert_eq!(report["summary"]["serverApiCalls"], 0);
    for (index, route, path) in [
        (0, "/metrics", "/api/Chart"),
        (1, "/namespace", "/api/Chart"),
        (2, "/other", "/api/Other"),
    ] {
        let page = &report["routes"][index];
        assert_eq!(page["route"], route);
        assert_eq!(page["apiCalls"].as_array().unwrap().len(), 1);
        assert_eq!(page["apiCalls"][0]["path"], path);
    }
    let filtered = binding_routes("imported-lazy", &["web/components/Chart.tsx"]);
    assert_eq!(filtered["summary"]["totalRoutes"], 2);
    assert_eq!(filtered["routes"][1]["route"], "/namespace");
    assert_eq!(filtered["routes"][0]["route"], "/metrics");
    assert_eq!(filtered["routes"][0]["apiCalls"][0]["path"], "/api/Chart");
}

fn framework_query(case: &str, args: &[&str]) -> serde_json::Value {
    let root = fixture(case);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    cmd.env(
        "CARGO_BIN_EXE_no-mistakes",
        env!("CARGO_BIN_EXE_no-mistakes"),
    );
    let output = cmd
        .args(args)
        .arg("--root")
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_success(&output);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("Cannot resolve Express child router"),
        "{stderr}"
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn awaited_bindings_keep_page_requests_and_express_mounts() {
    let fetches = framework_query("awaited-bindings", &["fetches"]);
    assert_eq!(fetches["summary"]["totalApiCalls"], 1);
    let request = &fetches["routes"][0]["apiCalls"][0];
    assert_eq!(request["path"], "/api/items");
    assert_eq!(request["method"], "POST");
    assert_eq!(request["file"], "data.ts");

    let routes = framework_query("awaited-bindings", &["server", "routes"]);
    assert_eq!(routes.as_array().unwrap().len(), 1);
    assert_eq!(routes[0]["route"], "/api/items");
    assert_eq!(routes[0]["file"], "items.ts");
}

#[test]
fn awaited_bindings_respect_lexical_scopes() {
    let case = "awaited-bindings-scopes";
    let fetches = framework_query(case, &["fetches"]);
    assert_eq!(fetches["summary"]["totalRoutes"], 1);
    assert_eq!(fetches["summary"]["totalApiCalls"], 0);

    let routes = framework_query(case, &["server", "routes"]);
    let mut paths: Vec<_> = routes
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["route"].as_str().unwrap())
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/one/first", "/two/second"]);
}
