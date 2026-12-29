// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
//! Native projects beside a TypeScript folder whose nested tsconfig is broken.
use crate::common::{run, stdout};
use serde_json::Value;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/native-beside-broken-tsconfig")
}

fn plan(framework: &str, changed: &str, config: &str) -> Value {
    let root = root();
    let output = run(&[
        "tests",
        "plan", "--full-suite-threshold=off",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join(config).to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    let tests = plan["selected_tests"].as_array().unwrap();
    tests
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

fn tsconfig_warnings(plan: &Value) -> Vec<(&str, &str)> {
    let warnings = plan["warnings"].as_array().into_iter().flatten();
    warnings
        .map(|warning| {
            (
                warning["type"].as_str().unwrap(),
                warning["file"].as_str().unwrap(),
            )
        })
        .filter(|(kind, _)| kind.starts_with("tsconfig"))
        .collect()
}

#[test]
fn a_native_plan_is_not_warned_about_a_tsconfig_its_tests_never_use() {
    for (framework, changed, test) in [
        ("cargo", "src/lib.rs", "tests/probe.rs"),
        ("go", "go/price.go", "go/price_test.go"),
        ("python", "python/price.py", "python/test_price.py"),
        (
            "swift",
            "swift/Sources/Shop/Price.swift",
            "swift/Tests/ShopTests/PriceTests.swift",
        ),
        ("dotnet", "dotnet/PriceTests.cs", "dotnet/PriceTests.cs"),
    ] {
        let plan = plan(framework, changed, ".no-mistakes.yml");
        assert_eq!(selected(&plan), [test], "{framework}: {plan:#}");
        assert_eq!(tsconfig_warnings(&plan), [], "{framework}: {plan:#}");
    }
}

#[test]
fn a_native_plan_is_warned_when_its_tests_reach_a_file_that_lost_its_aliases() {
    // `client/users.go` calls the route, whose import of `web/lib/users.ts` is
    // lost with the broken config, so no test is selected for that file.
    let plan = plan("go", "web/lib/users.ts", "client.yml");
    assert_eq!(selected(&plan), [] as [&str; 0], "{plan:#}");
    assert_eq!(
        tsconfig_warnings(&plan),
        [("tsconfig-invalid-config", "web/tsconfig.json")],
        "{plan:#}"
    );
}

#[test]
fn cargo_live_why_ignores_an_unrelated_broken_tsconfig() {
    let root = root();
    let output = run(&[
        "tests",
        "why",
        "tests/probe.rs",
        "--framework",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--changed",
        "src/lib.rs",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let steps: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(steps["src/lib.rs"][0]["via"], "rust", "{steps:#}");
}
