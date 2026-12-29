use super::*;
use std::path::PathBuf;

// The fixture's `dotnet` stands in for the SDK and prints saved evaluations.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-multi-framework-msbuild")
}

fn report(state: &str, args: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root())
        .env("MSBUILD_TEST_STATE", state)
        .args(args)
        .arg("--root")
        .arg(root())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn multi_framework_projects_keep_the_files_of_their_project_file() {
    for state in ["unrestored", "restored"] {
        for changed in [
            "tests/Unit/OrderTests.cs",
            "src/Lib/Order.cs",
            "src/Shared/Clock.cs",
        ] {
            let plan = report(state, &["tests", "plan", "dotnet", "--full-suite-threshold=off", "--changed-file", changed]);
            let selected: Vec<_> = plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|test| test["test_file"].as_str().unwrap())
                .collect();

            assert_eq!(selected, ["tests/Unit/OrderTests.cs"], "{state} {plan}");
            // Windows does not run the script and reads the project files.
            if !no_mistakes_invocation::platform::path::is_windows_host() {
                assert_eq!(plan["warnings"], serde_json::json!([]), "{state} {plan}");
            }
        }
    }
}

#[test]
fn an_inherited_runner_property_leaves_a_web_app_out_of_the_tests() {
    for state in ["unrestored", "restored"] {
        let plan = report(
            state,
            &[
                "tests",
                "plan",
                "dotnet",
                "--changed-file",
                "src/Api/UserHandlers.cs",
            ],
        );
        assert_eq!(plan["selected_tests"], serde_json::json!([]), "{plan}");

        let routes = report(state, &["server", "routes"]);
        assert_eq!(routes.as_array().map(Vec::len), Some(5), "{state} {routes}");
    }
}
