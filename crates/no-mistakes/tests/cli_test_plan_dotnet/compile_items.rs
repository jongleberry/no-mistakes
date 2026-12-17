use super::*;

#[test]
fn static_compile_patterns_preserve_literal_brackets_and_operation_order() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/compile-patterns");
    let paths = [
        "checks/Specs/Clock[net8].cs",
        "checks/Specs/Clock[open.cs",
        "checks/Specs/sub/Case1.cs",
        "checks/Specs/Archive/Keep.cs",
        "checks/Specs/sub/case2.cs",
        "checks/Specs/sub/Case12.cs",
        "checks/Specs/Archive/Old.cs",
        "checks/Specs/Skip.cs",
    ];
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    cmd.env("PATH", &root)
        .args(["tests", "plan", "dotnet", "--root"])
        .arg(&root)
        .args(["--format", "json"]);
    for path in paths {
        cmd.args(["--changed-file", path]);
    }
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = report["selected_tests"].as_array().unwrap();
    let count = if no_mistakes_invocation::platform::path::is_windows_host() {
        5
    } else {
        4
    };
    assert_eq!(selected.len(), count, "{report}");
    for path in &paths[..count] {
        assert!(
            selected.iter().any(|test| test["test_file"] == *path),
            "{report}"
        );
    }
}

#[test]
fn xml_entities_are_decoded_before_compile_lists_are_split() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/compile-entities");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", &root)
        .args(["tests", "plan", "dotnet", "--root"])
        .arg(&root)
        .args([
            "--format",
            "json",
            "--changed-file",
            "checks/R&D/Old.cs",
            "--changed-file",
            "checks/D/Current.cs",
            "--changed-file",
            "checks/A&B/Included.cs",
            "--changed-file",
            "checks/A&B/Removed.cs",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected: std::collections::BTreeSet<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        ["checks/D/Current.cs", "checks/A&B/Included.cs"].into()
    );
}

#[test]
fn static_incomplete_and_speculative_projects_keep_possible_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/conditional-membership");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", &root)
        .args(["tests", "plan", "dotnet", "--root"])
        .arg(&root)
        .args([
            "--changed-file",
            "known/Known.cs",
            "--changed-file",
            "library/Lib.cs",
            "--changed-file",
            "Linked.cs",
            "--changed-file",
            "Retained.cs",
            "--changed-file",
            "duplicate/Smoke.cs",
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
    for path in [
        "known/Known.cs",
        "maybe/Possible.cs",
        "Linked.cs",
        "Retained.cs",
        "duplicate/Smoke.cs",
    ] {
        assert!(
            report["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"] == path && test["kind"].is_null()),
            "{report}"
        );
    }
    for project in ["broken/Broken.csproj", "duplicate/Duplicate.csproj"] {
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["type"] == "dotnet-incomplete-project"
                    && w["file"] == project
                    && w["message"].as_str().unwrap().contains("XML")),
            "{report}"
        );
    }
}

#[test]
fn uncertain_msbuild_membership_preserves_possible_tests() {
    let root = saved_fixture::materialize("test-plan", "uncertain-msbuild-membership");
    let plan = |changed: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .env("PATH", root.path())
            .args([
                "tests",
                "plan",
                "dotnet",
                "--root",
                root.path().to_str().unwrap(),
                "--changed-file",
                changed,
                "--global-config-fallback",
                "false",
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let configs = |plan: &serde_json::Value| {
        plan["selected_tests"][0]["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|target| target["config"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };

    let expression = plan("linked/ExpressionTests.cs");
    assert_eq!(
        expression["selected_tests"].as_array().unwrap().len(),
        1,
        "{expression}"
    );
    assert_eq!(
        configs(&expression),
        ["expression/Expression.csproj".to_string()]
    );
    assert!(expression["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning["type"] == "dotnet-incomplete-project"
                && warning["file"] == "expression/Expression.csproj"
                && warning["message"]
                    .as_str()
                    .unwrap()
                    .contains("$(OptionalSources)")
        }));

    let malformed = plan("linked/MalformedTests.cs");
    assert!(
        configs(&malformed)
            .iter()
            .any(|config| config == "malformed/Malformed.csproj"),
        "{malformed}"
    );
    assert!(malformed["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning["type"] == "dotnet-incomplete-project"
                && warning["file"] == "malformed/Malformed.csproj"
                && warning["message"].as_str().unwrap().contains("XML")
        }));

    let malformed_group = plan("linked/MalformedGroupTests.cs");
    assert!(
        configs(&malformed_group)
            .iter()
            .any(|config| config == "malformed-group/MalformedGroup.csproj"),
        "{malformed_group}"
    );
    assert!(malformed_group["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning["type"] == "dotnet-incomplete-project"
                && warning["file"] == "malformed-group/MalformedGroup.csproj"
                && warning["message"].as_str().unwrap().contains("XML")
        }));

    let removal = plan("removal/Runnable.cs");
    assert_eq!(
        removal["selected_tests"].as_array().unwrap().len(),
        1,
        "{removal}"
    );
    assert_eq!(configs(&removal), ["removal/Removal.csproj".to_string()]);
}

#[test]
fn unresolved_wildcard_include_keeps_project_local_tests() {
    let root = saved_fixture::materialize("test-plan", "uncertain-msbuild-recall");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            "wildcard/Cases/SuiteSmoke.cs",
            "--global-config-fallback",
            "false",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["targets"][0]["config"], "wildcard/Wildcard.csproj",
        "{plan}"
    );
}

#[test]
fn unresolved_prefixed_include_keeps_possible_semicolon_tail_tests() {
    let root = saved_fixture::materialize("test-plan", "uncertain-msbuild-recall");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            "linked/ListLinkedTests.cs",
            "--changed-file",
            "list/ListTests.cs",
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
        ["linked/ListLinkedTests.cs", "list/ListTests.cs"].into(),
        "{plan}"
    );
}

#[test]
fn malformed_first_child_keeps_inherited_linked_tests() {
    let root = saved_fixture::materialize("test-plan", "uncertain-msbuild-recall");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            "shared/SmokeTests.cs",
            "--global-config-fallback",
            "false",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|test| {
                test["test_file"] == "shared/SmokeTests.cs"
                    && test["targets"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|target| target["config"] == "inherited/Inherited.csproj")
            }),
        "{plan}"
    );
}

#[test]
fn uncertain_removed_member_keeps_direct_owner_reference_scope() {
    let root = saved_fixture::materialize("test-plan", "uncertain-msbuild-recall");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            "ownership/z/Helper.cs",
            "--direct-test-owner",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        plan["selected_tests"].as_array().unwrap()[0]["test_file"],
        "ownership/z/Scenarios.cs",
        "{plan}"
    );
}

#[test]
fn sdk_default_members_keep_direct_owner_after_unresolved_include() {
    let root = saved_fixture::materialize("test-plan", "uncertain-msbuild-recall");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root.path())
        .args([
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            "sdk/a/Helper.cs",
            "--direct-test-owner",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        plan["selected_tests"].as_array().unwrap()[0]["test_file"],
        "sdk/a/ScenarioTests.cs",
        "{plan}"
    );
}

#[test]
fn uncertain_membership_keeps_direct_owner_reference_scope() {
    for (fixture, changed, expected) in [
        (
            "uncertain-msbuild-recall",
            "scope/z/Helper.cs",
            "scope/z/CallerTests.cs",
        ),
        (
            "msbuild-certain-reimport",
            "a/Helper.cs",
            "z/CallerTests.cs",
        ),
    ] {
        let root = saved_fixture::materialize("test-plan", fixture);
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .env("PATH", root.path())
            .args([
                "tests",
                "plan",
                "dotnet",
                "--root",
                root.path().to_str().unwrap(),
                "--changed-file",
                changed,
                "--direct-test-owner",
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(
            plan["selected_tests"].as_array().unwrap()[0]["test_file"],
            expected,
            "{plan}"
        );
    }
}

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
        .args(["tests", "plan", "dotnet", "--root"])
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
