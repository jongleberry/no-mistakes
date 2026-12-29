#[test]
fn direct_owner_plan_reports_dotnet_project_warnings() {
    let root = saved_fixture::materialize("test-plan", "uncertain-msbuild-membership");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            "linked/MalformedTests.cs",
            "--direct-test-owner",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "dotnet-incomplete-project"
                && warning["file"] == "malformed/Malformed.csproj"
        }),
        "{plan}"
    );
}

#[test]
fn recovered_owner_preserves_confirmed_helper_references() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/confirmed-owner");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", &root)
        .args(["tests", "plan", "dotnet", "--full-suite-threshold=off", "--root"])
        .arg(&root)
        .args([
            "--changed-file",
            "a/Helper.cs",
            "--global-config-fallback",
            "false",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        report["selected_tests"][0]["test_file"], "a/HelperTests.cs",
        "{report}"
    );
    assert_eq!(report["warnings"][0]["file"], "z/Broken.csproj");
}
