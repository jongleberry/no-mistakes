use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name),
    )
}

fn run_json(args: &[&str]) -> Value {
    run_json_with_status(args, 0)
}

fn run_json_with_status(args: &[&str], expected: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.code() == Some(expected),
        "stderr:\n{}\nstdout:\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    serde_json::from_slice(&output.stdout).expect("valid JSON output")
}

fn edge_targets(report: &Value) -> BTreeSet<(String, String)> {
    report["files"]
        .as_array()
        .expect("files array")
        .iter()
        .flat_map(|item| {
            let file = item["path"].as_str().expect("path").replace('\\', "/");
            item["via"]
                .as_array()
                .expect("via array")
                .iter()
                .filter_map(move |via| Some((file.clone(), via.as_str()?.to_string())))
        })
        .collect()
}

fn selected_tests(report: &Value) -> BTreeSet<String> {
    report["selected_tests"]
        .as_array()
        .expect("selected_tests array")
        .iter()
        .filter_map(|item| Some(item["test_file"].as_str()?.replace('\\', "/")))
        .collect()
}

fn query_deps(
    root: &Path,
    subcommand: &str,
    file: &str,
    depth: &str,
) -> BTreeSet<(String, String)> {
    let root_str = root.to_str().unwrap();
    let report = run_json(&[
        subcommand,
        "--root",
        root_str,
        "--relationship",
        "rust",
        "--depth",
        depth,
        "--format",
        "json",
        file,
    ]);
    edge_targets(&report)
}

#[test]
fn rust_workspace_aliases_resolve_ordinary_dependencies_and_counterexamples() {
    let root = fixture("rust-workspace-aliases");

    let consumer = query_deps(&root, "dependencies", "crates/app/src/consumer.rs", "1");
    assert!(
        consumer.contains(&("crates/core/src/entry.rs".into(), "rust-use".into())),
        "{consumer:?}"
    );
    assert!(
        consumer.contains(&("crates/core/src/sub.rs".into(), "rust-use".into())),
        "{consumer:?}"
    );
    assert!(
        consumer.contains(&("crates/dup-a/src/lib.rs".into(), "rust-use".into())),
        "{consumer:?}"
    );
    assert!(
        consumer.contains(&("crates/dup-b/src/lib.rs".into(), "rust-use".into())),
        "{consumer:?}"
    );
    for forbidden in [
        "crates/unconfigured/src/lib.rs",
        "crates/excluded/src/lib.rs",
        "crates/no-build/src/lib.rs",
        "crates/codegen/src/lib.rs",
    ] {
        assert!(
            consumer.iter().all(|(file, _)| file != forbidden),
            "unexpected edge to {forbidden}: {consumer:?}"
        );
    }

    let counterexamples = query_deps(
        &root,
        "dependencies",
        "crates/app/src/counterexamples.rs",
        "1",
    );
    assert!(
        counterexamples.is_empty(),
        "ambiguous/build-dep leak: {counterexamples:?}"
    );

    let gen_script = query_deps(&root, "dependencies", "crates/app/scripts/gen.rs", "1");
    assert!(
        gen_script.contains(&("crates/codegen/src/lib.rs".into(), "rust-use".into())),
        "{gen_script:?}"
    );

    let disabled_build = query_deps(&root, "dependencies", "crates/no-build/build.rs", "1");
    assert!(
        disabled_build
            .iter()
            .all(|(file, _)| file != "crates/codegen/src/lib.rs"),
        "build = false must not link build-deps: {disabled_build:?}"
    );

    let app_lib = query_deps(&root, "dependencies", "crates/app/src/lib.rs", "1");
    assert!(
        app_lib
            .iter()
            .all(|(file, _)| file != "crates/no-build/src/lib.rs"),
        "[[example]] target path must not become a package dep: {app_lib:?}"
    );

    let integration = query_deps(
        &root,
        "dependencies",
        "crates/app/tests/integration.rs",
        "1",
    );
    assert!(
        integration.contains(&("crates/app/src/lib.rs".into(), "rust-use".into())),
        "{integration:?}"
    );
    assert!(
        integration.contains(&("crates/core/src/sub.rs".into(), "rust-use".into())),
        "{integration:?}"
    );
}

#[test]
fn rust_workspace_aliases_agree_across_dependents_and_tests_impact() {
    let root = fixture("rust-workspace-aliases");
    let root_str = root.to_str().unwrap();

    let core_dependents = query_deps(&root, "dependents", "crates/core/src/entry.rs", "5");
    assert!(
        core_dependents
            .iter()
            .any(|(f, _)| f == "crates/app/src/consumer.rs"),
        "{core_dependents:?}"
    );
    assert!(
        core_dependents
            .iter()
            .any(|(f, _)| f == "crates/app/tests/integration.rs"),
        "{core_dependents:?}"
    );
    assert!(
        core_dependents
            .iter()
            .all(|(f, _)| f != "crates/excluded/src/lib.rs"),
        "{core_dependents:?}"
    );

    let codegen_dependents = query_deps(&root, "dependents", "crates/codegen/src/lib.rs", "5");
    assert!(
        codegen_dependents
            .iter()
            .any(|(f, _)| f == "crates/app/scripts/gen.rs"),
        "{codegen_dependents:?}"
    );
    assert!(
        codegen_dependents
            .iter()
            .all(|(f, _)| !f.starts_with("crates/no-build/")),
        "{codegen_dependents:?}"
    );

    for changed in [
        "crates/core/src/entry.rs",
        "crates/core/src/sub.rs",
        "crates/dup-a/src/lib.rs",
        "crates/dup-b/src/lib.rs",
        "crates/codegen/src/lib.rs",
    ] {
        let impact = run_json(&["tests", "impact", "--root", root_str, changed, "--json"]);
        let tests = selected_tests(&impact);
        assert!(
            tests.contains("crates/app/tests/integration.rs"),
            "changing {changed} should select integration test: {impact:#}"
        );
    }

    for outside in [
        "crates/excluded/src/lib.rs",
        "crates/unconfigured/src/lib.rs",
    ] {
        let impact = run_json(&["tests", "impact", "--root", root_str, outside, "--json"]);
        assert!(
            selected_tests(&impact).is_empty(),
            "outside-scope {outside} must select no tests: {impact:#}"
        );
    }
}

#[test]
fn build_aliases_follow_declarations_only() {
    let root = fixture("rust-workspace-aliases");
    for file in [
        "crates/app/scripts/fragment.rs",
        "crates/app/scripts/leaf.rs",
        "crates/app/scripts/helper.rs",
        "crates/app/scripts/helper/nested.rs",
    ] {
        let edges = query_deps(&root, "dependencies", file, "1");
        assert!(
            edges.contains(&("crates/codegen/src/lib.rs".into(), "rust-use".into())),
            "{edges:?}"
        );
        assert!(
            !edges
                .iter()
                .any(|(path, _)| path.starts_with("crates/core/")),
            "{edges:?}"
        );
    }
    let sibling = query_deps(
        &root,
        "dependencies",
        "crates/app/scripts/unrelated.rs",
        "1",
    );
    assert!(
        sibling
            .iter()
            .any(|(path, _)| path.starts_with("crates/core/")),
        "{sibling:?}"
    );
    assert!(
        !sibling
            .iter()
            .any(|(path, _)| path.starts_with("crates/codegen/")),
        "{sibling:?}"
    );
}

#[test]
fn broken_build_module_reports_partial_analysis() {
    let root = fixture("rust-build-module-failure");
    let report = run_json_with_status(
        &[
            "dead-exports",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
            "seed/src/lib.rs",
        ],
        1,
    );
    assert_eq!(report["partial"], true);
    assert_eq!(report["incompleteFiles"][0]["file"], "seed/broken.rs");
    assert_eq!(report["incompleteFiles"][0]["reason"], "parse-error");
    assert_eq!(report["incompleteFiles"][1]["file"], "seed/build.rs");
    assert_eq!(report["incompleteFiles"][1]["reason"], "unread-include");
    assert_eq!(report["incompleteFiles"][2]["file"], "seed/missing.rs");
    assert_eq!(report["incompleteFiles"][2]["reason"], "unread-include");
}

#[test]
fn shared_module_keeps_both_target_aliases() {
    let root = fixture("rust-workspace-aliases");
    for file in [
        "crates/app/scripts/shared.rs",
        "crates/app/scripts/bin_shared.rs",
    ] {
        let edges = query_deps(&root, "dependencies", file, "1");
        for path in ["crates/core/src/entry.rs", "crates/codegen/src/lib.rs"] {
            assert!(
                edges.contains(&(path.into(), "rust-use".into())),
                "{file}: {edges:?}"
            );
        }
    }
}
