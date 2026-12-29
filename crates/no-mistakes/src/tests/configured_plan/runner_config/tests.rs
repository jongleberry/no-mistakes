use super::super::tests::vitest_setup_args;
use super::*;

#[test]
fn changed_runner_config_selects_its_tests_without_setup_files() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/runner-config-change");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for (runner, config, expected) in [
        (TestFramework::Vitest, "vitest.config.ts", "sum.test.ts"),
        (TestFramework::Jest, "jest.config.cjs", "count.test.js"),
    ] {
        let mut args = vitest_setup_args(root.clone(), vec![root.join(config)]);
        args.framework = Some(runner);
        let plan = crate::tests::plan::detailed_plan(&args).unwrap();
        let [test] = plan.selected_tests.as_slice() else {
            panic!("{plan:#?}")
        };
        assert_eq!(test.test_file, expected);
        assert_eq!(test.targets[0].config.as_deref(), Some(config));
        assert_eq!(test.reasons[0].changed_file, config);
        assert_eq!(test.reasons[0].via, ["runner-config"]);
    }
}
