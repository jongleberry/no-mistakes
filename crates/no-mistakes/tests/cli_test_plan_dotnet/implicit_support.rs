use super::*;

fn direct_helpers(runner: &str, helpers: &[(&str, &str)]) -> serde_json::Value {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/implicit-support");
    let mut args = vec![
        "tests",
        "plan",
        runner,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    for (path, _) in helpers {
        args.extend(["--changed-file", path]);
    }
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    assert!(plan.get("unaccounted_changed_files").is_none(), "{plan}");
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), helpers.len(), "{plan}");
    for &(path, owner) in helpers {
        let file = selected
            .iter()
            .find(|item| item["test_file"] == path)
            .unwrap();
        assert_eq!(file["kind"], "support");
        assert_eq!(file["reasons"][0]["via"], serde_json::json!(["self"]));
        let key = if runner == "swift" {
            "project"
        } else {
            "config"
        };
        assert_eq!(file["targets"][0][key], owner);
    }
    plan
}

#[test]
fn implicit_dotnet_discovery_keeps_helpers_across_frameworks() {
    let plan = direct_helpers(
        "dotnet",
        &[
            ("facts/Helper.cs", "facts/Checks.csproj"),
            ("cases/Helper.cs", "cases/Checks.csproj"),
            ("methods/Helper.cs", "methods/Checks.csproj"),
            ("mixed/Helper.cs", "mixed/Checks.csproj"),
        ],
    );
    insta::assert_snapshot!(
        "implicit_dotnet_helpers",
        serde_json::to_string_pretty(&plan).unwrap()
    );
}

#[test]
fn swift_support_files_keep_default_and_custom_test_targets() {
    let plan = direct_helpers(
        "swift",
        &[
            ("clock/Tests/ClockChecks/Helper.swift", "ClockChecks"),
            ("clock/Custom/MoreChecks/Helper.swift", "MoreChecks"),
        ],
    );
    insta::assert_snapshot!(
        "implicit_swift_helpers",
        serde_json::to_string_pretty(&plan).unwrap()
    );
}
