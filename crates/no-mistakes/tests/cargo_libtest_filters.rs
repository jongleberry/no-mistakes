// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in};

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
