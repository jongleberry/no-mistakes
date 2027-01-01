use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/fetch-method-routes/fixture")
}

fn run_json(args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .output()
        .expect("run no-mistakes");
    assert!(
        output.status.success(),
        "no-mistakes {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    serde_json::from_slice(&output.stdout).expect("parse json output")
}

#[test]
fn unknown_fetch_method_preserves_http_dependents() {
    let root = fixture_root();
    let root_str = root.to_str().unwrap();

    for (backend, expect_known_post) in [
        ("backend/post-widgets.ts", true),
        ("backend/get-widgets.ts", false),
    ] {
        let json = run_json(&[
            "dependents",
            "--root",
            root_str,
            "--relationship",
            "http",
            "--format",
            "json",
            backend,
        ]);
        let files: Vec<&str> = json["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["path"].as_str())
            .collect();
        for expected in [
            "web/app/widgets/page.tsx",
            "web/client-contracts.ts",
            "web/client-spread-after.ts",
            "web/client-unknown-opts.ts",
        ] {
            assert!(
                files.contains(&expected),
                "{backend} dependents missing {expected}: {files:?}"
            );
        }
        assert_eq!(
            files.contains(&"web/client-known-post.ts"),
            expect_known_post,
            "{backend} dependents unexpected web/client-known-post.ts presence: {files:?}"
        );
    }
}

#[test]
fn fetches_reports_unknown_method_for_unreadable_and_spread_after_options() {
    let web_root = fixture_root().join("web");
    let json = run_json(&[
        "fetches",
        "--root",
        web_root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let mut by_line: Vec<(u64, &str)> = json["routes"][0]["apiCalls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["line"].as_u64().unwrap(), f["method"].as_str().unwrap()))
        .collect();
    by_line.sort_by_key(|(line, _)| *line);
    let methods: Vec<&str> = by_line.into_iter().map(|(_, m)| m).collect();
    assert_eq!(methods, vec!["GET", "POST", "DELETE", "unknown", "unknown"]);
}

#[test]
fn server_contracts_skips_definite_mismatch_on_unknown_fetch_method() {
    let root = fixture_root();
    let json = run_json(&[
        "server",
        "contracts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let refs = json["clientRefs"].as_array().unwrap();
    assert_eq!(
        refs.len(),
        3,
        "all three contract refs should be recorded: {refs:?}"
    );
    let mismatches = json["mismatches"].as_array().unwrap();
    assert_eq!(
        mismatches.len(),
        2,
        "known POST (with safe && spread) and single-route unknown-method mismatch should both report: {mismatches:?}"
    );
    assert_eq!(
        mismatches[0]["missingParams"],
        serde_json::json!(["badParam"])
    );
    assert_eq!(
        mismatches[1]["missingParams"],
        serde_json::json!(["orphan"])
    );
    let unjudged = json["unjudged"].as_array().unwrap();
    assert_eq!(
        unjudged.len(),
        1,
        "method-dependent query param under unknown method should be reported as unjudged: {unjudged:?}"
    );
    assert_eq!(unjudged[0]["queryParams"], serde_json::json!(["filter"]));
    assert_eq!(unjudged[0]["reason"], "unknown-fetch-method");
}

#[test]
fn server_contracts_puts_catchall_unknown_method_params_in_unjudged() {
    let root = fixture_root().parent().unwrap().join("catchall");
    let json = run_json(&[
        "server",
        "contracts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(
        json["clientRefs"].as_array().unwrap().len(),
        3,
        "expected both unknown-method refs and the plain GET ref: {json}"
    );
    assert_eq!(
        json["mismatches"],
        serde_json::json!([]),
        "catch-all all route must not emit false mismatches: {json}"
    );
    let unjudged = json["unjudged"].as_array().unwrap();
    assert_eq!(unjudged.len(), 2, "expected two unjudged refs: {json}");
    assert_eq!(unjudged[0]["file"], "web/options.ts");
    assert_eq!(unjudged[0]["route"], "/api/orders");
    assert_eq!(unjudged[0]["queryParams"], serde_json::json!(["page"]));
    assert_eq!(unjudged[0]["reason"], "unknown-fetch-method");
    assert_eq!(unjudged[1]["file"], "web/options.ts");
    assert_eq!(unjudged[1]["route"], "/api/orders");
    assert_eq!(unjudged[1]["queryParams"], serde_json::json!(["sort"]));
    assert_eq!(unjudged[1]["reason"], "unknown-fetch-method");
}

#[test]
fn server_contracts_prints_unjudged_lines_in_markdown_and_default_formats() {
    let root = fixture_root().parent().unwrap().join("catchall");
    let root_str = root.to_str().unwrap();

    let md = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["server", "contracts", "--root", root_str, "--format", "md"])
        .output()
        .expect("run no-mistakes --format md");
    assert!(md.status.success(), "{md:?}");
    let md_out = String::from_utf8_lossy(&md.stdout);
    assert!(
        md_out.contains(
            "- unjudged `web/options.ts`:2 `/api/orders` params `page` (unknown-fetch-method)"
        ),
        "{md_out}"
    );
    assert!(
        md_out.contains(
            "- unjudged `web/options.ts`:3 `/api/orders` params `sort` (unknown-fetch-method)"
        ),
        "{md_out}"
    );
    assert!(!md_out.contains("- mismatch "), "{md_out}");

    let human = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["server", "contracts", "--root", root_str])
        .output()
        .expect("run no-mistakes default format");
    assert!(human.status.success(), "{human:?}");
    let human_out = String::from_utf8_lossy(&human.stdout);
    assert!(
        human_out.contains(
            "note: web/options.ts:2 /api/orders query params not judged (unknown-fetch-method): page"
        ),
        "{human_out}"
    );
    assert!(
        human_out.contains(
            "note: web/options.ts:3 /api/orders query params not judged (unknown-fetch-method): sort"
        ),
        "{human_out}"
    );
    assert!(!human_out.contains("warning: "), "{human_out}");
}

#[test]
fn wrapped_literal_paths_create_http_dependents() {
    let root = fixture_root().parent().unwrap().join("wrapped-literal");
    let json = run_json(&[
        "dependents",
        "--root",
        root.to_str().unwrap(),
        "--relationship",
        "http",
        "--format",
        "json",
        "backend/get-widgets.ts",
    ]);
    assert!(
        json["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["path"] == "web/wrapped.ts"),
        "{json}"
    );
}

#[test]
fn server_contracts_checks_known_methods_against_all_routes() {
    let root = fixture_root().parent().unwrap().join("all-route");
    let json = run_json(&[
        "server",
        "contracts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let refs = json["clientRefs"].as_array().unwrap();
    assert_eq!(refs.len(), 4, "expected four client refs: {json}");
    assert_eq!(refs[0]["matchedRoute"], "/api/items");
    assert_eq!(refs[1]["matchedRoute"], "/api/items");
    assert_eq!(refs[2]["matchedRoute"], "/api/items");
    assert_eq!(refs[3]["matchedRoute"], "/api/exact");

    let mismatches = json["mismatches"].as_array().unwrap();
    assert_eq!(mismatches.len(), 3, "expected three mismatches: {json}");
    assert_eq!(mismatches[0]["missingParams"], serde_json::json!(["bogus"]));
    assert_eq!(
        mismatches[1]["missingParams"],
        serde_json::json!(["literalBad"])
    );
    assert_eq!(
        mismatches[2]["missingParams"],
        serde_json::json!(["tplBad"])
    );
    assert!(
        json.get("unjudged").is_none() || json["unjudged"] == serde_json::json!([]),
        "known methods should not produce unjudged entries: {json}"
    );
}

#[test]
fn server_contracts_handles_star_routes_without_false_mismatches() {
    let root = fixture_root().parent().unwrap().join("star-route");
    let json = run_json(&[
        "server",
        "contracts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let refs = json["clientRefs"].as_array().unwrap();
    assert_eq!(refs.len(), 5, "expected five client refs: {json}");
    for (index, route) in [
        (0, "/items"),
        (1, "/items"),
        (2, "/dual"),
        (3, "/dual"),
        (4, "/dual"),
    ] {
        assert_eq!(refs[index]["matchedRoute"], route, "ref {index}: {json}");
    }

    let mismatches = json["mismatches"].as_array().unwrap();
    assert_eq!(
        mismatches.len(),
        1,
        "only exact GET /dual should mismatch: {json}"
    );
    assert_eq!(mismatches[0]["line"], 6);
    assert_eq!(mismatches[0]["route"], "/dual");
    assert_eq!(mismatches[0]["missingParams"], serde_json::json!(["bad"]));

    let unjudged = json["unjudged"].as_array().unwrap();
    assert_eq!(unjudged.len(), 2, "expected two unjudged refs: {json}");
    assert_eq!(unjudged[0]["line"], 4);
    assert_eq!(unjudged[0]["route"], "/items");
    assert_eq!(unjudged[0]["queryParams"], serde_json::json!(["page"]));
    assert_eq!(unjudged[0]["reason"], "unknown-fetch-method");
    assert_eq!(unjudged[1]["line"], 8);
    assert_eq!(unjudged[1]["route"], "/dual");
    assert_eq!(unjudged[1]["queryParams"], serde_json::json!(["page"]));
    assert_eq!(unjudged[1]["reason"], "unknown-fetch-method");
}
