use super::*;

#[test]
fn duplicate_import_positions_preserve_intervening_members() {
    let root = saved_fixture::materialize("test-plan", "msbuild-duplicate-import-position");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan", "dotnet",
            "--full-suite-threshold=off",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            "linked/SuiteTests.cs",
            "--changed-file",
            "z/InheritedTests.cs",
            "--global-config-fallback",
            "false",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected: std::collections::BTreeSet<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        ["linked/SuiteTests.cs", "z/InheritedTests.cs"].into(),
        "{plan}"
    );
}
