use super::*;

#[test]
fn dynamic_import_reachability_cuts_mocked_intermediaries_per_test() {
    let root = fixture(
        "codebase-analysis",
        "test-no-unmocked-dynamic-imports-mock-cut",
    );
    for (config, expected) in [
        (".no-mistakes-mocked.yml", None),
        (".no-mistakes-unmocked.yml", Some("src/leaf.mts")),
        (".no-mistakes-alternate.yml", Some("src/leaf.mts")),
        (".no-mistakes-direct.yml", Some("src/direct-entry.mts")),
        (".no-mistakes-mixed.yml", Some("src/leaf.mts")),
    ] {
        let output = run(&[
            "check",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--json",
        ]);
        let body = stdout(&output);
        let value: serde_json::Value = serde_json::from_str(&body).unwrap();
        let findings = value["rules"].as_array().unwrap();
        assert_eq!(
            findings.len(),
            usize::from(expected.is_some()),
            "{config}: {body}"
        );
        if let Some(target) = expected {
            assert_eq!(findings[0]["target"], target, "{config}: {body}");
        }
    }
}

#[path = "../../../no-mistakes-register-testing/src/dynamic_imports/tests/project_cases.rs"]
pub(super) mod project_cases;

#[test]
fn dynamic_import_project_setups_and_runner_executions() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/codebase-analysis");
    let projects = base.join("test-no-unmocked-dynamic-imports-project-setups");
    for (config, expected) in project_cases::setups() {
        assert_project(&projects, config, &expected);
    }
    let runners = base.join("test-no-unmocked-dynamic-imports-runner-executions");
    for kind in ["unnamed", "implicit-jest"] {
        assert_project(
            &runners.join(kind),
            ".no-mistakes.yml",
            &["tests/sample.test.mts"],
        );
    }
    assert_project(&runners.join("unnamed"), ".no-mistakes-selected.yml", &[]);
}

fn assert_project(root: &std::path::Path, config: &str, expected: &[&str]) {
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--config",
        config,
        "--json",
    ]);
    let body = stdout(&output);
    let report: serde_json::Value = serde_json::from_str(&body).unwrap();
    let files = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        files,
        expected.iter().copied().collect(),
        "{root:?} {config}: {body}"
    );
}
