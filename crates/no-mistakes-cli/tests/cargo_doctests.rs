// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::PathBuf;

fn cargo_flag(target: &Value) -> Option<&str> {
    let args = target["runner_args"].as_array()?;
    ["--doc", "--lib", "--test", "--bin", "--example", "--bench"]
        .iter()
        .copied()
        .find(|flag| args.iter().any(|arg| arg.as_str() == Some(*flag)))
}

fn is_doc(target: &Value) -> bool {
    cargo_flag(target) == Some("--doc")
}

fn plan(change: &str, nextest: bool) -> Value {
    plan_in("cargo-doctests", change, nextest)
}

fn plan_in(fixture: &str, change: &str, nextest: bool) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan")
        .join(fixture);
    let config = root.join("nextest.yml");
    let mut args = vec![
        "tests",
        "plan",
        "cargo",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        change,
        "--format",
        "json",
    ];
    if nextest {
        args.extend(["--config", config.to_str().unwrap()]);
    }
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn included_markdown_merges_library_and_doctest_entries() {
    for nextest in [false, true] {
        let result = plan("quill/README.md", nextest);
        let picks: Vec<_> = result["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|test| test["test_file"] == "quill/src/lib.rs")
            .collect();
        assert_eq!(picks.len(), 1, "{result}");
        let mut flags: Vec<_> = picks[0]["targets"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(cargo_flag)
            .collect();
        flags.sort_unstable();
        assert_eq!(flags, ["--doc", "--lib"]);
        assert!(picks[0]["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason["via"] == json!(["cargo doctest"])));
        let commands = result["execution_targets"].as_array().unwrap();
        let ordinary = if nextest {
            json!(["cargo", "nextest", "run"])
        } else {
            json!(["cargo", "test"])
        };
        assert!(commands.iter().any(|t| t["project"] == "quill"
            && t["base_command"] == ordinary
            && cargo_flag(t) == Some("--lib")));
        let docs: Vec<_> = commands
            .iter()
            .filter(|t| is_doc(t))
            .map(|t| {
                assert_eq!(t["base_command"], json!(["cargo", "test"]));
                assert_eq!(t["runner_args"].as_array().unwrap().last(), Some(&json!("--doc")));
                t["project"].as_str().unwrap()
            })
            .collect();
        assert_eq!(docs, ["compile", "panic", "quill", "reader"]);
    }
}

#[test]
fn module_change_selects_only_its_library_and_warns_about_computed_docs() {
    let result = plan("reader/src/nested.rs", false);
    let docs: Vec<_> = result["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| is_doc(t))
        .collect();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0]["test_files"], json!(["reader/src/lib.rs"]));
    assert!(result["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["file"] == "computed/src/lib.rs"
            && w["message"].as_str().unwrap().contains("computed doc path")));
}

#[test]
fn conditional_docs_follow_doctest_build_conditions() {
    for (package, change, expected) in [
        ("conditional", "README.md", true),
        ("gated", "README.md", true),
        ("inline", "src/lib.rs", true),
        ("possible", "src/lib.rs", true),
        ("inactive", "README.md", false),
        ("inactive", "src/lib.rs", false),
    ] {
        let path = format!("{package}/{change}");
        let result = plan_in("cargo-conditional-docs", &path, false);
        let docs: Vec<_> = result["execution_targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|target| is_doc(target))
            .collect();
        assert_eq!(docs.len(), usize::from(expected), "{path}: {result}");
        if expected {
            assert_eq!(docs[0]["project"], package);
            assert_eq!(
                docs[0]["test_files"],
                json!([format!("{package}/src/lib.rs")])
            );
        }
        assert!(!result["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "cargo-doctest-path"));
    }
}
