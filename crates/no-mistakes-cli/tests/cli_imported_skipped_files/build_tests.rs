use super::{fixture_repo, run, Path};
use serde_json::Value;

fn report(root: &Path, args: &[&str]) -> Value {
    let output = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        root,
        &[args, &["--root", ".", "--format", "json"]].concat(),
    );
    assert!(
        output.status.success() || (args[0] == "dead-exports" && output.status.code() == Some(1)),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn tracked_build_tests_retain_runner_ownership_and_exclusions() {
    let (_copy, root) = fixture_repo("runner-build-output");
    let plan = |file: &str| {
        report(
            &root,
            &[
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                file,
            ],
        )
    };
    let source = plan("src/build/a.ts");
    assert_eq!(source["fallback_triggered"], false, "{source}");
    assert_eq!(
        selected(&source),
        [
            "src/build/a.test.ts",
            "src/coverage/example.test.ts",
            "src/dist/example.test.ts",
            "src/index.test.ts",
            "src/target/example.test.ts"
        ]
    );
    let direct = "only/build/isolated.test.ts";
    assert_eq!(selected(&plan(direct)), [direct]);
    assert_eq!(selected(&plan("only/build/isolated.ts")), [direct]);

    let targets = report(
        &root,
        &[
            "tests",
            "targets",
            "vitest",
            "src/build/a.test.ts",
            "src/dist/example.test.ts",
        ],
    );
    assert_eq!(targets["tests"][0]["testFile"], "src/build/a.test.ts");
    assert_eq!(targets["tests"][0]["targets"][0]["runner"], "vitest");
    assert_eq!(targets["tests"][1]["testFile"], "src/dist/example.test.ts");
    let custom = report(
        &root,
        &[
            "tests",
            "targets",
            "vitest",
            "src/coverage/example.test.ts",
            "src/dist/example.test.ts",
            "--config",
            "override.yml",
        ],
    );
    assert_eq!(custom["tests"][0]["testFile"], "src/dist/example.test.ts");
    assert_eq!(
        custom["warnings"][0]["file"],
        "src/coverage/example.test.ts"
    );
    let dead = report(
        &root,
        &["dead-exports", "only/build/isolated.ts", "isolated"],
    );
    assert_eq!(dead["partial"], true);
    assert_eq!(
        dead["incompleteFiles"][0]["reason"],
        "build-output-imports-skipped"
    );
}

#[test]
fn tracked_build_tests_warn_even_when_no_scanned_file_imports_the_target() {
    let (_copy, root) = fixture_repo("runner-build-output");
    let root = root.join("only");
    let file = "build/isolated.ts";
    let kind = "build-output-imports-skipped";
    let dead = report(&root, &["dead-exports", file, "isolated"]);
    assert_eq!(dead["partial"], true);
    assert_eq!(dead["incompleteFiles"][0]["reason"], kind);
    let reverse = report(&root, &["dependents", file]);
    assert_eq!(reverse["diagnostics"][0]["kind"], kind);
    let plan = report(&root, &["tests", "plan", "vitest", "--changed-file", file]);
    assert!(selected(&plan).is_empty());
    assert_eq!(plan["warnings"][0]["type"], kind);
    let targets = report(
        &root,
        &["tests", "targets", "vitest", "build/isolated.test.ts"],
    );
    assert_eq!(targets["warnings"][0]["type"], kind);
}

#[test]
fn tracked_build_tests_do_not_shadow_ordinary_alias_targets() {
    let (_copy, root) = fixture_repo("runner-build-output");
    let plan = |file: &str| report(&root, &["tests", "plan", "vitest", "--changed-file", file]);
    assert_eq!(selected(&plan("src/fixture.ts")), ["src/ordinary.test.ts"]);
    let test = "src/build/fixture.test.ts";
    assert!(selected(&plan(test)).contains(&test));
    let reverse = report(&root, &["dependents", "only/build/isolated.ts"]);
    assert_eq!(
        reverse["diagnostics"][0]["kind"],
        "build-output-imports-skipped"
    );
}

#[test]
fn vitest_exclusions_distinguish_spread_defaults_from_empty_project_lists() {
    let (_copy, root) = fixture_repo("runner-build-output");
    let test = "src/dist/example.test.ts";
    let modern = report(
        &root,
        &["tests", "targets", "vitest", test, "--config", "spread.yml"],
    );
    assert_eq!(modern["tests"][0]["testFile"], test);
    let (_legacy, root) = fixture_repo("runner-build-output-legacy");
    let targets = |config: &str| {
        report(
            &root,
            &["tests", "targets", "vitest", test, "--config", config],
        )
    };
    for config in ["spread.yml", ".no-mistakes.yml"] {
        assert_eq!(targets(config)["warnings"][0]["type"], "unmatched-test");
    }
    for config in ["inline.yml", "inherited.yml"] {
        let result = targets(config);
        assert_eq!(result["tests"][0]["testFile"], test, "{result}");
    }
}

#[test]
fn directory_skips_do_not_suggest_enabling_output_discovery() {
    let (_copy, root) = fixture_repo("runner-build-output-legacy");
    let test = "src/dist/example.test.ts";
    for args in [
        vec!["tests", "plan", "vitest", "--changed-file", test],
        vec!["tests", "targets", "vitest", test],
    ] {
        let args = [args.as_slice(), &["--config", "skip.yml"]].concat();
        let result = report(&root, &args);
        assert!(
            !result.to_string().contains("followBuildOutput"),
            "{result}"
        );
    }
}
