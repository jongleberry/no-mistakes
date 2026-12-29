use super::*;

fn static_plan(fixture: &str, args: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", &root)
        .arg("tests")
        .args(args)
        .args((args[0] == "plan").then_some("--full-suite-threshold=off"))
        .arg("--root")
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn native_entrypoints_select_helpers_and_runnable_dependents() {
    for (fixture, helper, runnable) in [
        (
            "dotnet-test-helpers/fixture",
            "dotnet-clients/tests/Core.Tests/GreeterTests.Helper.cs",
            "dotnet-clients/tests/Core.Tests/GreeterTests.cs",
        ),
        (
            "native-support",
            "clock/Tests/QuartzChecks/MockTests.swift",
            "clock/Tests/QuartzChecks/Legacy.swift",
        ),
    ] {
        for args in [
            vec!["plan", "--entrypoint", helper],
            vec!["impact", helper],
            vec!["plan", "--changed-file", helper],
        ] {
            let plan = static_plan(fixture, &args);
            let selected = plan["selected_tests"].as_array().unwrap();
            for path in [helper, runnable] {
                let file = selected
                    .iter()
                    .find(|f| f["test_file"] == path)
                    .unwrap_or_else(|| panic!("{args:?}: {plan}"));
                assert_eq!(file["reasons"][0]["changed_file"], helper);
                if args[0] == "plan" {
                    assert_eq!(file["kind"] == "support", path == helper);
                }
            }
        }
    }
}

#[test]
fn static_imports_keep_local_compile_candidates_and_respect_removals() {
    let report = static_plan(
        "imported-compile",
        &[
            "plan",
            "dotnet",
            "--changed-file",
            "checks/Moon.cs",
            "--changed-file",
            "checks/MoonSpecs.cs",
            "--changed-file",
            "checks/Excluded.cs",
            "--changed-file",
            "other/Outside.cs",
            "--changed-file",
            "empty/Uncompiled.cs",
        ],
    );
    let selected = report["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 2, "{report}");
    assert_eq!(selected[0]["test_file"], "checks/Moon.cs");
    assert_eq!(selected[0]["kind"], "support");
    assert_eq!(selected[1]["test_file"], "checks/MoonSpecs.cs");
    assert!(selected[1].get("kind").is_none());
    for file in selected {
        assert_eq!(file["targets"][0]["config"], "checks/Checks.csproj");
    }
}

#[test]
fn implicit_imports_and_unevaluated_compile_expressions_preserve_local_tests() {
    for project in ["props", "targets", "expression"] {
        let path = format!("{project}/Local.cs");
        let report = static_plan(
            "imported-compile",
            &["plan", "dotnet", "--changed-file", &path],
        );
        let selected = report["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{report}");
        assert_eq!(selected[0]["test_file"], path);
        assert_eq!(
            selected[0]["targets"][0]["config"],
            format!("{project}/Checks.csproj")
        );
    }
}

#[test]
fn property_only_targets_do_not_restore_a_conflicting_global_alias() {
    let plan = static_plan(
        "imported-compile",
        &["plan", "dotnet", "--changed-file", "lib/PhaseClock.cs"],
    );
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "alias/ClockSpecs.cs");
    assert!(selected[0].get("kind").is_none());
    let removed = static_plan(
        "imported-compile",
        &[
            "plan",
            "dotnet",
            "--changed-file",
            "alias/AlternateAliases.cs",
        ],
    );
    assert_eq!(removed["selected_tests"], serde_json::json!([]));
}

#[test]
fn bare_swift_calls_do_not_connect_independent_test_modules() {
    let plan = static_plan(
        "imported-compile",
        &["plan", "--entrypoint", "orbit/Tests/Near/Helper.swift"],
    );
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 2, "{plan}");
    assert_eq!(selected[0]["test_file"], "orbit/Tests/Near/Helper.swift");
    assert_eq!(selected[1]["test_file"], "orbit/Tests/Near/Specs.swift");
}

#[test]
fn uncertain_alias_cannot_mask_a_known_test_attribute() {
    let plan = static_plan(
        "imported-compile",
        &["plan", "dotnet", "--changed-file", "uncertain/TideSpecs.cs"],
    );
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert!(selected[0].get("kind").is_none());
}

#[test]
fn static_removals_require_an_active_unconditional_item_and_respect_later_additions() {
    let report = static_plan(
        "imported-compile",
        &[
            "plan",
            "dotnet",
            "--changed-file",
            "order/Again.cs",
            "--changed-file",
            "order/Build.cs",
            "--changed-file",
            "order/Branch.cs",
            "--changed-file",
            "order/Disabled.cs",
            "--changed-file",
            "order/Gone.cs",
        ],
    );
    let files: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "order/Again.cs",
            "order/Branch.cs",
            "order/Build.cs",
            "order/Disabled.cs"
        ]
    );
}

#[test]
fn directory_build_imports_respect_sdk_order_and_later_settings() {
    let report = static_plan(
        "sdk-import-order",
        &[
            "plan",
            "dotnet",
            "--changed-file",
            "Props.cs",
            "--changed-file",
            "Targets.cs",
            "--changed-file",
            "explicit/Excluded.cs",
            "--changed-file",
            "implicit/Early.cs",
            "--changed-file",
            "implicit/Local.cs",
            "--changed-file",
            "maybe/Local.cs",
        ],
    );
    let selected = report["selected_tests"].as_array().unwrap();
    let targets: Vec<_> = selected
        .iter()
        .map(|file| {
            let owners: Vec<_> = file["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["config"].as_str().unwrap())
                .collect();
            (file["test_file"].as_str().unwrap(), owners)
        })
        .collect();
    let both = vec!["implicit/Early.csproj", "maybe/Conditional.csproj"];
    assert_eq!(
        targets,
        [
            ("Props.cs", both.clone()),
            ("Targets.cs", both),
            ("implicit/Early.cs", vec!["implicit/Early.csproj"]),
            ("maybe/Local.cs", vec!["maybe/Conditional.csproj"]),
        ],
        "{report}"
    );
}
