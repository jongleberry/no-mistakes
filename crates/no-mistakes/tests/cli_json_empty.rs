use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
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

fn react_fixture(category: &str, name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(category)
            .join(name)
            .join("fixture"),
    )
}

fn react_check_empty(root: &Path, format_args: &[&str]) -> Output {
    let mut args: Vec<&str> = vec!["react", "--root", root.to_str().unwrap()];
    args.extend_from_slice(format_args);
    args.extend(["check", "--assert-no-fetch", "app/components/Greeting.tsx"]);
    run(&args)
}

/// `react check` with nothing to report prints valid empty output in every
/// machine-readable format instead of nothing at all; text formats stay quiet.
#[test]
fn react_check_empty_result_prints_empty_json_and_yaml() {
    let root = react_fixture("react-traits-components", "basic");

    let json = react_check_empty(&root, &["--json"]);
    assert!(json.status.success(), "{json:?}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(parsed, serde_json::json!([]));

    let yml = react_check_empty(&root, &["--format", "yml"]);
    assert!(yml.status.success(), "{yml:?}");
    let parsed: serde_yaml::Value = serde_yaml::from_str(&stdout(&yml)).unwrap();
    assert_eq!(parsed, serde_yaml::Value::Sequence(Vec::new()));

    for format in ["md", "paths", "human"] {
        let output = react_check_empty(&root, &["--format", format]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output), "", "format {format} should stay silent");
    }
}

/// `react check` still exits 1 with the violations in JSON when there is
/// something to report.
#[test]
fn react_check_violations_exit_1_with_json() {
    let root = react_fixture("react-traits-config", "assert-no-fetch");
    let output = run(&[
        "react",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "check",
        "--assert-no-fetch",
        "app/components/Fetcher.tsx",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(parsed.as_array().is_some_and(|v| !v.is_empty()));
}
