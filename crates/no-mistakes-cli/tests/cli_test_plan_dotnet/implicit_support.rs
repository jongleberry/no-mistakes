use super::*;

fn direct_helpers(runner: &str, helpers: &[(&str, &str)]) -> serde_json::Value {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/implicit-support");
    let mut args = vec![
        "tests",
        "plan", "--full-suite-threshold=off",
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

fn member_plan(fixture: &str, runner: Option<&str>, files: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut args = vec!["tests", "plan", "--full-suite-threshold=off"];
    args.extend(runner);
    args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    for file in files {
        args.extend(["--changed-file", file]);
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
fn plain_plan_traces_through_linked_native_members() {
    let plan = member_plan("dotnet-semantic-plan/fixture", None, &["app/AppService.cs"]);
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{plan}");
    assert_eq!(tests[0]["test_file"], "app/AppService.cs");
    assert_eq!(tests[0]["reasons"][0]["via"], serde_json::json!(["self"]));
    assert_eq!(tests[1]["test_file"], "app/tests/AppServiceTests.cs");
    assert_eq!(tests[1]["reasons"][0]["changed_file"], "app/AppService.cs");
}

#[test]
fn nested_projects_both_own_a_linked_helper() {
    let plan = member_plan("native-members", Some("dotnet"), &["checks/Shared.cs"]);
    let file = &plan["selected_tests"][0];
    assert_eq!(file["kind"], "support");
    let owners: std::collections::BTreeSet<_> = file["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| target["config"].as_str().unwrap())
        .collect();
    assert_eq!(
        owners,
        ["checks/Outer.csproj", "checks/inner/Inner.csproj"].into()
    );
    assert_eq!(plan["execution_targets"].as_array().unwrap().len(), 2);
}

#[test]
fn swift_root_and_custom_target_use_manifest_members() {
    let plan = member_plan(
        "native-members",
        Some("swift"),
        &[
            "RootHelper.swift",
            "Custom/Compiled/Helper.swift",
            "Custom/Inputs/Example.swift",
            "Custom/Other/Ignored.swift",
        ],
    );
    let files = plan["selected_tests"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{plan}");
    for (path, target) in [
        ("RootHelper.swift", "RootChecks"),
        ("Custom/Compiled/Helper.swift", "ExtraChecks"),
    ] {
        let file = files.iter().find(|file| file["test_file"] == path).unwrap();
        assert_eq!(file["kind"], "support");
        assert_eq!(file["targets"][0]["project"], target);
    }
}

#[test]
fn swift_manifest_membership_precedes_conventions_and_inferred_owners() {
    let plan = |path: &str| member_plan("swift-membership", Some("swift"), &[path]);
    let nested = plan("dial/Smoke/Tests/Regression/Regression.swift");
    assert_eq!(
        nested["selected_tests"][0]["targets"][0]["runner_args"],
        serde_json::json!(["--filter", "Regression"]),
        "{nested}"
    );
    let skipped = plan("echo/Other/Tests/Extra/Skipped.swift");
    assert_eq!(skipped["selected_tests"], serde_json::json!([]));
    let slow = plan("dial/Tests/Unit/Slow.swift");
    assert_eq!(slow["selected_tests"], serde_json::json!([]), "{slow}");
    let excluded = plan("dial/Tests/DialChecks/Fixtures/Example.swift");
    assert_eq!(excluded["selected_tests"], serde_json::json!([]));
    for (path, expected) in [
        ("dial/Tests/DialChecks/Helper.swift", vec!["DialChecks"]),
        ("echo/Other/Tests/Extra/Active.swift", vec!["Extra"]),
        ("echo/Tests/Local/Remote.swift", vec!["Remote"]),
        ("echo/Tests/Spare/Spare.swift", vec!["Local"]),
        ("echo/Tests/Remote/Local.swift", vec!["Local"]),
        ("dial/Tests/Extras/Smoke.swift", vec!["Main"]),
        ("dial/Checks/Beta.swift", vec!["BetaChecks"]),
        (
            "dial/Checks/Other.swift",
            vec!["AlphaChecks", "OtherChecks"],
        ),
        ("dial/More/Regression.swift", vec!["MoreChecks"]),
    ] {
        let report = plan(path);
        let selected = report["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{report}");
        assert_eq!(selected[0]["test_file"], path);
        let owners: Vec<_> = selected[0]["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["project"].as_str().unwrap())
            .collect();
        assert_eq!(owners, expected, "{report}");
    }
}

#[test]
fn swift_override_keeps_package_and_target_identity() {
    for (package, directory) in [("dial", "Cases"), ("echo", "Specs")] {
        let path = format!("{package}/{directory}/Tick.swift");
        let report = member_plan("swift-membership", Some("swift"), &[&path]);
        let targets = report["selected_tests"][0]["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 1, "{report}");
        assert_eq!(targets[0]["project"], "ClockChecks");
        assert_eq!(
            targets[0]["runner_args"],
            serde_json::json!([
                "--package-path",
                package,
                "--filter",
                r"^ClockChecks\.(tick\()"
            ])
        );
    }
}

#[test]
fn swift_target_corrections_also_drive_package_dependencies() {
    for (changed, target, count) in [
        ("bell/Tests/Night/Check.swift", "Night", 1),
        ("echo/Sources/Store/Value.swift", "Remote", 1),
        ("echo/Sources/Base/Value.swift", "Local", 2),
    ] {
        let plan = member_plan("swift-membership", Some("swift"), &[changed]);
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), count, "{plan}");
        for file in selected {
            let targets = file["targets"].as_array().unwrap();
            assert_eq!(targets.len(), 1, "{plan}");
            assert_eq!(targets[0]["project"], target, "{plan}");
        }
    }
}

#[test]
fn swift_queries_retain_manifest_edges_with_and_without_relationship_filter() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/swift-membership");
    let flow = |args: &[&str]| {
        let mut command = vec![
            "flow",
            "echo/Tests/Local/Remote.swift",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ];
        command.extend_from_slice(args);
        let output = run(&command);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        report["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|edge| edge["kind"] == "swift-package")
            .cloned()
            .collect::<Vec<_>>()
    };
    let edges = flow(&[]);
    assert!(edges
        .iter()
        .any(|edge| edge["to"] == "echo/Sources/Base/Value.swift"));
    assert_eq!(edges, flow(&["--relationship", "swift"]));
}

#[test]
fn swift_equal_prefixes_keep_all_owners_and_dependency_edges() {
    for changed in [
        "bell/Checks/SmokeCheck.swift",
        "bell/Sources/Morning/Value.swift",
        "bell/Sources/Evening/Value.swift",
    ] {
        let plan = member_plan("swift-membership", Some("swift"), &[changed]);
        let file = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|file| file["test_file"] == "bell/Checks/SmokeCheck.swift")
            .unwrap_or_else(|| panic!("{plan}"));
        let targets = file["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 2, "{plan}");
        assert_eq!(targets[0]["project"], "Smoke");
        assert_eq!(targets[1]["project"], "UnitChecks");
    }
}

#[test]
fn swift_dependents_use_policy_membership_for_test_filters() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/swift-membership");
    let output = run(&[
        "dependents",
        "echo/Package.swift",
        "--root",
        root.to_str().unwrap(),
        "--relationship",
        "swift",
        "--test",
        "swift",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let paths: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    for path in [
        "echo/Tests/Local/Remote.swift",
        "echo/Tests/Remote/Local.swift",
    ] {
        assert!(paths.contains(&path), "{report}");
    }
    assert!(!paths.contains(&"echo/Other/Tests/Extra/Skipped.swift"));
}
