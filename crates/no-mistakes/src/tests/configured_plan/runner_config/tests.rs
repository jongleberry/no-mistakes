use super::super::tests::vitest_setup_args;
use super::*;

#[test]
fn changed_runner_config_selects_its_tests_without_setup_files() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/runner-config-change");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for (runner, config, expected, command) in [
        (
            TestFramework::Vitest,
            "vitest.config.ts",
            "sum.test.ts",
            "./vitest.config.ts",
        ),
        (
            TestFramework::Jest,
            "jest.config.cjs",
            "count.test.js",
            "./jest.config.cjs",
        ),
        (
            TestFramework::Vitest,
            "child/vitest.config.ts",
            "child/value.test.ts",
            "vitest.list.ts",
        ),
        (
            TestFramework::Vitest,
            "vitest.list.ts",
            "child/value.test.ts",
            "vitest.list.ts",
        ),
        (
            TestFramework::Jest,
            "jest.list.cjs",
            "child/total.test.js",
            "child/jest.config.cjs",
        ),
        (
            TestFramework::Jest,
            "child/jest.config.cjs",
            "child/total.test.js",
            "child/jest.config.cjs",
        ),
    ] {
        let mut args = vitest_setup_args(root.clone(), vec![root.join(config)]);
        args.framework = Some(runner);
        let plan = crate::tests::plan::detailed_plan(&args).unwrap();
        let [test] = plan.selected_tests.as_slice() else {
            panic!("{config}: {plan:#?}")
        };
        assert_eq!(test.test_file, expected);
        assert_eq!(test.targets[0].config.as_deref(), Some(command));
        assert_eq!(test.reasons[0].changed_file, config);
        assert_eq!(test.reasons[0].path[0].as_str(), config);
        assert_eq!(test.reasons[0].via, ["runner-config"]);
    }
}

#[test]
fn absolute_runner_config_reports_relative_identity() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let file = root.join("sum.test.ts");
    let config = root.join("vitest.config.ts");
    let target = crate::codebase::test_discovery::TestExecutionTarget {
        runner: "vitest".into(),
        cwd: None,
        config: Some(config.to_str().unwrap().into()),
        workspace: false,
        project: None,
        base_command: vec![],
        runner_args: vec![],
    };
    let discovered = DiscoveredTests {
        tests: vec![file.clone()],
        targets_by_path: [(file, vec![target])].into(),
        ..Default::default()
    };
    let selected = candidates(TestFramework::Vitest, &root, &[config], &discovered);
    let reason = &selected[0].reasons[0];
    assert_eq!(reason.changed_file, "vitest.config.ts");
    assert_eq!(reason.path[0].as_str(), "vitest.config.ts");
}
