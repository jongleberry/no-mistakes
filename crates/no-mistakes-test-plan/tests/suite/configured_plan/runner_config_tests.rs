use super::tests::vitest_setup_args;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::tests::configured_plan::runner_config::candidates;
use no_mistakes_core::tests::TestFramework;
use std::path::PathBuf;

#[test]
fn changed_runner_config_selects_its_tests_without_setup_files() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/runner-config-change");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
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
            "jest.list.cjs",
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
        let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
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
    let target = no_mistakes_core::codebase::test_discovery::TestExecutionTarget {
        runner: "vitest".into(),
        cwd: None,
        config: Some(config.to_str().unwrap().into()),
        workspace: false,
        project: None,
        base_command: vec![],
        runner_args: vec![],
    };
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![file.clone()];
    discovered.targets_by_path = [(file, vec![target])].into();
    let selected = candidates(TestFramework::Vitest, &root, &[config], &discovered);
    let reason = &selected[0].reasons[0];
    assert_eq!(reason.changed_file, "vitest.config.ts");
    assert_eq!(reason.path[0].as_str(), "vitest.config.ts");
}

#[test]
fn changed_jest_list_launches_once_even_with_child_and_test_edits() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-list-global-setup");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = vitest_setup_args(root.clone(), vec![root.join("jest.list.cjs")]);
    args.framework = Some(TestFramework::Jest);
    for mixed in [false, true] {
        if mixed {
            args.changed_file.push(root.join("child/jest.config.cjs"));
            args.changed_file.push(root.join("child/total.test.js"));
        }
        let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
        let [test] = plan.selected_tests.as_slice() else {
            panic!("{plan:#?}")
        };
        let [target] = test.targets.as_slice() else {
            panic!("{test:#?}")
        };
        assert_eq!(target.base_command, ["jest"]);
        assert_eq!(target.config.as_deref(), Some("./jest.list.cjs"));
        assert_eq!(
            target.runner_args,
            ["--config", "./jest.list.cjs", "child/total.test.js"]
        );
    }
}

#[test]
fn jest_babel_inputs_follow_the_transform_and_package_boundary() {
    let shared = &["plain/a.test.js", "relative/a.test.js", "up/a.test.js"][..];
    assert_babel_inputs(
        "jest-babel",
        &[
            ("babel.config.js", shared),
            ("babel-options.js", shared),
            ("relative/.babelrc", &["relative/a.test.js"]),
            ("app/.babelrc.js", &["app/a.test.js"]),
            ("other/package.json", &["other/a.test.js"]),
            ("custom-babel.js", &["custom/a.test.js"]),
            ("custom/babel.config.json", &[]),
            ("disabled/babel.config.json", &[]),
            ("swc/babel.config.json", &[]),
            ("ts/babel.config.json", &[]),
            ("up/.babelrc", &[]),
            ("metro.config.js", &[]),
        ],
    );
}

#[test]
fn jest_babel_inputs_respect_overrides_and_first_matching_transform() {
    assert_babel_inputs(
        "jest-babel-options",
        &[
            ("babel.config.cjs", &["pkg/x.test.js"]),
            ("pkg/.babelrc.cjs", &["pkg/x.test.js"]),
            ("pkg/shared.cjs", &["pkg/x.test.js"]),
            ("off/babel.config.json", &[]),
            ("off/.babelrc", &[]),
            ("json/babel.config.json", &["json/x.test.js"]),
            ("json/.babelrc", &[]),
            ("local/explicit.cjs", &["local/x.test.js"]),
            ("local/.babelrc", &["local/x.test.js"]),
        ],
    );
}

fn assert_babel_inputs(name: &str, cases: &[(&str, &[&str])]) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/")
        .join(name);
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for &(changed, expected) in cases {
        let mut args = vitest_setup_args(root.clone(), vec![root.join(changed)]);
        args.framework = Some(TestFramework::Jest);
        let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
        let mut selected: Vec<_> = plan
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect();
        selected.sort_unstable();
        assert_eq!(selected, expected, "{changed}: {plan:#?}");
    }
}
