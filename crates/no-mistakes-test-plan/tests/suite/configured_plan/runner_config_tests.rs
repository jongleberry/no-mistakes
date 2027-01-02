use super::tests::vitest_setup_args;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::tests::TestFramework;
use no_mistakes_test_plan::configured_plan::runner_config::candidates;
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

#[test]
fn jest_babel_inputs_follow_local_descriptors_and_transformers() {
    let chain = &["chain/file.test.js"][..];
    assert_babel_inputs(
        "jest-babel-local",
        &[
            ("chain/base.babel.json", chain),
            ("factory/options.json", &["factory/file.test.js"]),
            ("factory/babel.config.json", &[]),
            (
                "shared/deep.json",
                &[
                    "chain/file.test.js",
                    "manifest/file.test.js",
                    "rc/file.test.js",
                ],
            ),
            ("chain/test.json", chain),
            ("chain/override.json", chain),
            ("chain/my-plugin.js", chain),
            ("chain/my-preset.js", chain),
            ("chain/env-plugin.js", chain),
            ("chain/override-preset.js", chain),
            ("chain/external-preset.js", &[]),
            ("spread/babel.config.json", &["spread/file.test.js"]),
            ("spread/table.js", &["spread/file.test.js"]),
            ("named/babel.config.json", &[]),
            ("esm/plugin.js", &["esm/file.test.js"]),
            ("esm/tf.mjs", &["esm/file.test.js"]),
            ("dynamic/babel.config.json", &["dynamic/file.test.js"]),
            ("value/babel.config.json", &["value/file.test.js"]),
            ("wrapper/tf.js", &["wrapper/file.test.js"]),
            ("wrapper/babel.config.json", &["wrapper/file.test.js"]),
            ("other/babel.config.json", &[]),
            ("disabled/babel.config.json", &[]),
            ("swc/babel.config.json", &[]),
            ("ts/babel.config.json", &[]),
            ("README.md", &[]),
        ],
    );
}

#[test]
fn jest_babel_inputs_replay_removals_in_both_planners() {
    use no_mistakes_test_plan::impacted_checks::{generate_impacted_checks, ImpactedChecksArgs};
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-babel-removed");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for file in [
        "babel.config.js.diff",
        "src-.babelrc.diff",
        "package.json.diff",
    ] {
        let diff = std::fs::read_to_string(root.join(file)).unwrap();
        let mut args = vitest_setup_args(root.clone(), vec![]);
        args.framework = Some(TestFramework::Jest);
        args.diff_content = Some(diff.clone());
        let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
        let tests = plan
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(tests, ["src/file.test.js"], "{file}: {plan:#?}");
        let report = generate_impacted_checks(&ImpactedChecksArgs {
            files: vec![],
            root: root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            changed_file: vec![],
            changed_files: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            diff_content: Some(diff),
            format: None,
            json: false,
            environment: "pre-push".into(),
            configuration: None,
            generic_only: false,
            skip_always: false,
            timings: false,
            full_warning_files: false,
            diagnose_empty: false,
        })
        .unwrap();
        let tests = report
            .checks
            .iter()
            .filter(|c| c.name == "jest")
            .flat_map(|c| c.files.iter().map(String::as_str))
            .collect::<Vec<_>>();
        assert_eq!(tests, ["src/file.test.js"], "{file}: {report:#?}");
    }
}

#[test]
fn jest_babel_inputs_reach_source_and_setup_modules_and_inline_projects() {
    assert_babel_inputs(
        "jest-babel-review",
        &[
            ("imports/src/.babelrc", &["imports/a.test.ts"]),
            (
                "imports/babel.config.js",
                &["imports/a.test.ts", "imports/b.test.ts"],
            ),
            (
                "imports/setup/.babelrc",
                &["imports/a.test.ts", "imports/b.test.ts"],
            ),
            (
                "parent/child/babel.config.json",
                &["parent/child/file.test.js"],
            ),
            ("options/babel.config.json", &[]),
            ("partial.json", &["partial/file.test.js"]),
            ("partial/babel.config.json", &["partial/file.test.js"]),
            (
                "custom.json",
                &["options/file.test.js", "wrapper/file.test.js"],
            ),
            ("collision/babel.config.json", &["collision/file.test.js"]),
            ("reexport/plugin.js", &["reexport/file.test.js"]),
            ("esm/shared.json", &["esm/file.test.js"]),
        ],
    );
}

#[test]
fn jest_babel_inputs_replay_removed_local_descriptors_and_source_configs() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-babel-review");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = vitest_setup_args(root.clone(), vec![]);
    args.framework = Some(TestFramework::Jest);
    args.diff_content = Some(std::fs::read_to_string(root.join("removed.diff")).unwrap());
    let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
    let mut tests = plan
        .selected_tests
        .iter()
        .map(|t| t.test_file.as_str())
        .collect::<Vec<_>>();
    tests.sort_unstable();
    assert_eq!(
        tests,
        ["deleted/file.test.js", "imports/a.test.ts"],
        "{plan:#?}"
    );
    assert!(plan.unaccounted_changed_files.is_empty(), "{plan:#?}");
}

#[test]
fn jest_babel_inputs_stay_inside_project_roots_and_skip_preset_matcher_gaps() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/jest-babel");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = vitest_setup_args(root.clone(), vec![root.join("custom-babel.js")]);
    args.framework = Some(TestFramework::Jest);
    let prepared =
        no_mistakes_test_plan::prepared_plan::PreparedTestPlanRequest::prepare(&args).unwrap();
    let projects = prepared.setup_projects(TestFramework::Jest).unwrap();
    let project = projects
        .iter()
        .find(|p| p.config.as_deref() == Some("jest.config.js"))
        .unwrap();
    let inputs = &project.jest.as_ref().unwrap().transform_inputs;
    assert!(inputs.contains_key(&root.join("plain/a.test.js")));
    assert!(inputs.contains_key(&root.join("relative/a.test.js")));
    assert!(!inputs.contains_key(&root.join("app/jest.config.js")));
    let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert_eq!(plan.selected_tests.len(), 1);
}

#[test]
fn jest_babel_factory_and_spread_inputs() {
    let spread: &[&str] = &["spread/file.test.js"];
    let dynamic: &[&str] = &["dynamic/file.test.js"];
    assert_babel_inputs(
        "jest-babel-factories",
        &[
            ("custom.json", &["cjs/file.test.js", "esm/file.test.js"]),
            (
                "own.json",
                &[
                    "assigned/file.test.js",
                    "built/file.test.js",
                    "fallback/file.test.js",
                    "named/file.test.js",
                ],
            ),
            ("assigned/wrapper.js", &["assigned/file.test.js"]),
            ("assigned/preset.js", &["assigned/file.test.js"]),
            ("fallback/wrapper.js", &["fallback/file.test.js"]),
            ("fallback/babel.config.json", &["fallback/file.test.js"]),
            ("spread/extra.js", spread),
            ("spread/imported.js", spread),
            ("bare/babel.config.json", &["bare/file.test.js"]),
            ("dynamic/.babelrc", dynamic),
            ("babel.config.json", dynamic),
            ("old/root/babel.config.json", dynamic),
            ("root/babel.config.json", dynamic),
            ("old/explicit.json", dynamic),
            ("explicit.json", dynamic),
            ("spread/base.json", spread),
            ("spread/plugin.js", spread),
            ("spread/preset.js", spread),
            ("spread/env.js", spread),
            ("spread/override.js", spread),
            ("unrelated.json", &[]),
        ],
    );
}

#[test]
fn jest_babel_return_branches_and_wrappers() {
    let branch: &[&str] = &["branches/pkg/file.test.js"];
    assert_babel_inputs(
        "jest-babel-functions",
        &[
            ("arrow/plugin.js", &["arrow/file.test.js"]),
            ("branches/plugin.js", branch),
            ("branches/base.json", branch),
            ("branches/pkg/.babelrc", branch),
            ("esm/preset.js", &["esm/file.test.js"]),
            ("conditional/plugin.js", &["conditional/file.test.js"]),
            ("conditional/preset.js", &["conditional/file.test.js"]),
            ("opaque/plugin.js", &["opaque/file.test.js"]),
            ("mixed/plugin.js", &["mixed/file.test.js"]),
            ("mixed/unused.js", &[]),
            ("forwarded.json", &["forwarded/file.test.js"]),
            ("dynamic/babel.config.js", &["dynamic/file.test.js"]),
            ("indirect/babel.config.js", &["indirect/file.test.js"]),
            ("first.json", &["multiple/file.test.js"]),
            ("second.json", &["multiple/file.test.js"]),
        ],
    );
}

#[test]
fn jest_babel_return_branches_warn_on_unknown_options_and_array_spreads() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-babel-functions");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = vitest_setup_args(root.clone(), vec![root.join("opaque/plugin.js")]);
    args.framework = Some(TestFramework::Jest);
    let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
    for path in [
        "opaque/babel.config.js",
        "unread/babel.config.js",
        "mixed/babel.config.js",
    ] {
        assert!(
            plan.warnings
                .iter()
                .any(|warning| warning.file == path && warning.message.contains("Babel")),
            "{:?}",
            plan.warnings
        );
    }
}

mod babel_revision;
