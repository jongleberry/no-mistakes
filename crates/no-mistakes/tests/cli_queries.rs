use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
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

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).expect("stdout should be json")
}

#[test]
fn importers_reports_direct_importers_and_count() {
    let root = fixture("queries");
    let output = run(&[
        "importers",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    let value = json(&output);
    assert_eq!(value["dependentsCount"], 3);
    assert_eq!(
        value["directImporters"],
        serde_json::json!(["barrel.ts", "broken.ts", "consumer.ts"])
    );
}

#[test]
fn importers_tests_flag_adds_impacted_tests() {
    let root = fixture("queries");
    let output = run(&[
        "importers",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--tests",
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["testImpact"]["count"], 1);
}

#[test]
fn exports_of_lists_exports_and_importers() {
    let root = fixture("queries");
    let output = run(&[
        "exports-of",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["exports"][0]["name"], "used");
}

#[test]
fn exports_of_no_importers_omits_reverse_consumers() {
    let root = fixture("queries");
    let output = run(&[
        "exports-of",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--no-importers",
        "--json",
    ]);

    assert!(output.status.success());
    let exports = json(&output)["exports"].as_array().unwrap().clone();
    assert!(!exports.is_empty());
    assert!(exports
        .iter()
        .all(|export| export["importers"].as_array().unwrap().is_empty()));
}

#[test]
fn dead_exports_exits_non_zero_when_dead() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(json(&output)["anyDead"], true);
}

#[test]
fn dead_exports_rejects_an_unknown_positional_name() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "removed",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("util.ts exports no `removed`"));
}

#[test]
fn call_sites_reports_argument_shapes() {
    let root = fixture("queries");
    let output = run(&[
        "call-sites",
        "util.ts",
        "used",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["callSites"].as_array().unwrap().len(), 4);
}

#[test]
fn resolve_check_exit_codes() {
    let root = fixture("queries");
    let broken = run(&[
        "resolve-check",
        "broken.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(broken.status.code(), Some(1));
    assert_eq!(json(&broken)["allResolve"], false);

    let clean = run(&[
        "resolve-check",
        "consumer.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(clean.status.success());
}

#[test]
fn resolve_check_batch_is_deterministic_and_reports_partial_failure() {
    let root = fixture("queries");
    let output = run(&[
        "resolve-check",
        "consumer.ts",
        "broken.ts",
        "consumer.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let value = json(&output);
    assert_eq!(value["allResolve"], false);
    assert_eq!(value["unresolvedFiles"], serde_json::json!(["broken.ts"]));
    assert_eq!(
        value["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|result| result["file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["broken.ts", "consumer.ts"]
    );
}

#[test]
fn dependents_of_a_page_include_a_navigation_inside_an_inline_handler() {
    let root = fixture("route-inline-handler");
    let output = run(&[
        "dependents",
        "app/destination/page.tsx",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    insta::assert_snapshot!(
        "dependents_route_inline_handler",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn dependents_of_a_page_exclude_a_call_to_a_local_function_named_like_a_helper() {
    let root = fixture("route-shadowed-helper");
    let output = run(&[
        "dependents",
        "app/admin/page.tsx",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    insta::assert_snapshot!(
        "dependents_route_shadowed_helper",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn forbidden_dependencies_follow_a_navigation_inside_an_inline_handler() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/inline-route"),
    );
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(
        "forbidden_dependencies_inline_route",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn human_output_is_readable() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "human",
    ]);
    assert!(stdout(&output).contains("dead: DEAD"));
}

#[test]
fn dead_exports_distinguishes_a_rust_typo_from_an_unused_declaration() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-generated-exports/fixture");
    let query = |name| {
        run(&[
            "dead-exports",
            "palette/src/literal.rs",
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
    };
    let valid = query("shade");
    assert_eq!(valid.status.code(), Some(1), "{valid:?}");
    assert_eq!(json(&valid)["anyDead"], true);
    let typo = query("shad");
    assert_eq!(typo.status.code(), Some(2), "{typo:?}");
    assert!(String::from_utf8_lossy(&typo.stderr).contains("exports no `shad`"));
}

#[test]
fn dead_exports_keeps_python_assignments_uncertain() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/python-fixture-scope/fixture");
    let query = |name| {
        run(&[
            "dead-exports",
            "ink/other/test_dynamic.py",
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
    };
    let constant = query("FIXTURE_NAME");
    assert_eq!(constant.status.code(), Some(0), "{constant:?}");
    assert_eq!(json(&constant)["results"][0]["uncertain"], true);
    assert_eq!(json(&constant)["anyDead"], false);
    let function = query("make_connection");
    assert_eq!(function.status.code(), Some(1), "{function:?}");
    assert_eq!(json(&function)["anyDead"], true);
}

#[test]
fn dead_exports_preserves_unindexed_rust_bindings() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rust-name-resolution");
    let output = run(&[
        "dead-exports",
        "crates/shop/src/native/bindings.rs",
        "Reading",
        "drawer_count",
        "open_port",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report = json(&output);
    assert_eq!(report["anyDead"], false);
    assert_eq!(report["results"].as_array().unwrap().len(), 3);
    for row in report["results"].as_array().unwrap() {
        assert!(row["uncertain"] == true || row["referenced"] == true);
    }
}

#[test]
fn dead_exports_preserves_macro_generated_methods() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-generated-exports/fixture");
    let query = |file| {
        run(&[
            "dead-exports",
            file,
            "shade",
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
    };
    let generated = query("palette/src/generated.rs");
    assert_eq!(generated.status.code(), Some(0), "{generated:?}");
    assert_eq!(json(&generated)["results"][0]["uncertain"], true);
    let nested = query("palette/src/nested.rs");
    assert_eq!(nested.status.code(), Some(0), "{nested:?}");
    assert_eq!(json(&nested)["results"][0]["uncertain"], true);
    let literal = query("palette/src/literal.rs");
    assert_eq!(literal.status.code(), Some(1), "{literal:?}");
    assert_eq!(json(&literal)["anyDead"], true);
}
