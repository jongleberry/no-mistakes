// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, run, stdout};

#[test]
fn nested_module_collisions_only_narrow_complete_libtest_lists() {
    let root = cargo_workspace_fixture().with_file_name("nested-filter");
    let config = root.join("nextest.yml");
    let first = ["--changed-file", "tests/suite/first.rs"];
    let uncertain = ["--changed-file", "tests/suite/uncertain.rs"];
    for (name, args) in [
        ("ordinary", first.to_vec()),
        ("uncertain", uncertain.to_vec()),
        ("mixed", [first, uncertain].concat()),
        (
            "nextest",
            [first, ["--config", config.to_str().unwrap()]].concat(),
        ),
    ] {
        let plan = plan_cargo_in(&root, &args);
        insta::assert_snapshot!(name, serde_json::to_string_pretty(&plan).unwrap());
    }
}

#[test]
fn compiled_test_spelling_and_conditional_paths_keep_broad_filters() {
    let root = cargo_workspace_fixture().with_file_name("uncertain-filter");
    for module in ["redundant", "type", "outer/match", "redirected", "plain"] {
        let changed = format!("tests/suite/{module}.rs");
        let plan = plan_cargo_in(&root, &["--changed-file", &changed]);
        let target = &plan["execution_targets"][0]["runner_args"];
        assert_eq!(target[7] == "--exact", module == "plain", "{plan:#}");
        insta::assert_snapshot!(
            module.replace('/', "-"),
            serde_json::to_string_pretty(&plan).unwrap()
        );
    }
}

#[test]
fn cargo_filters_keep_recall_when_exact_selection_is_uncertain_or_too_long() {
    let root = cargo_workspace_fixture().with_file_name("filter-precision");
    let nextest = root.join("nextest.yml");
    for (name, module, config) in [
        ("oversized-filters", "oversized", None),
        ("mid-name-collision", "first", None),
        ("uncertain-mid-name-collision", "uncertain", None),
        ("unicode-test-spelling", "unicode_spelling", None),
        ("unicode-module-spelling", "unicode_module", None),
        ("disjoint-module", "disjoint", None),
        ("nextest-lint-attribute", "outer/selected", Some(&nextest)),
        ("nextest-path-attribute", "outer/redirected", Some(&nextest)),
    ] {
        let changed = format!("tests/suite/{module}.rs");
        let mut args = vec![
            "tests",
            "plan",
            "cargo",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            &changed,
            "--format",
            "commands",
        ];
        if let Some(config) = config {
            args.extend(["--config", config.to_str().unwrap()]);
        }
        let output = run(&args);
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        insta::assert_snapshot!(name, stdout(&output));
    }
}

#[test]
fn merged_module_filters_respect_the_command_budget() {
    let root = cargo_workspace_fixture().with_file_name("merged-filter-budget");
    let nextest = root.join("nextest.yml");
    for (name, edge_module, config, expected_units) in [
        ("at-limit", "tests/suite/boundary.rs", None, 8_000),
        ("over-limit", "tests/suite/overflowed.rs", None, 61),
        (
            "nextest-over-limit",
            "tests/suite/overflowed.rs",
            Some(&nextest),
            68,
        ),
    ] {
        let mut args = vec![
            "tests",
            "plan", "cargo",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "tests/suite/collision.rs",
            "--changed-file",
            "tests/suite/left.rs",
            "--changed-file",
            "tests/suite/right.rs",
            "--changed-file",
            edge_module,
            "--format",
            "commands",
        ];
        if let Some(config) = config {
            args.extend(["--config", config.to_str().unwrap()]);
        }
        let output = run(&args);
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let commands = stdout(&output);
        assert_eq!(commands.trim_end().encode_utf16().count(), expected_units);
        insta::assert_snapshot!(name, commands);
    }
}
