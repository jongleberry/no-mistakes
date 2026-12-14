use super::*;

fn static_plan(fixture: &str, args: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", &root)
        .arg("tests")
        .args(args)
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
