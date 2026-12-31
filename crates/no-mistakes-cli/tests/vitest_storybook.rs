// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::Value;

const STORY: &str = "packages/ui/Action.stories.tsx";
const UNIT: &str = "packages/ui/action.test.ts";
const SAMPLE: &str = "examples/card.sample.tsx";

fn report(name: &str, changed: &str, checks: bool) -> Value {
    let root = fixture(name);
    let mut args = if checks {
        vec!["impacted-checks", changed]
    } else {
        vec![
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            changed,
            "--full-suite-threshold",
            "off",
        ]
    };
    args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn assert_selection(changed: &str, expected: &[(&str, &str)]) {
    for checks in [false, true] {
        let result = report("vitest-storybook", changed, checks);
        assert_eq!(
            result["warnings"],
            serde_json::json!([]),
            "{changed}: {result}"
        );
        let mut actual = Vec::new();
        if checks {
            for check in result["checks"].as_array().unwrap() {
                let args = check["command"].as_array().unwrap();
                let project = args.iter().position(|arg| arg == "--project").unwrap();
                for file in check["files"].as_array().unwrap() {
                    actual.push((args[project + 1].as_str().unwrap(), file.as_str().unwrap()));
                }
            }
        } else {
            for test in result["selected_tests"].as_array().unwrap() {
                for target in test["targets"].as_array().unwrap() {
                    actual.push((
                        target["project"].as_str().unwrap(),
                        test["test_file"].as_str().unwrap(),
                    ));
                }
            }
        }
        actual.sort_unstable();
        assert_eq!(actual, expected, "{changed}: {result}");
    }
}

#[test]
fn mixed_projects_keep_browser_and_unit_targets_separate() {
    assert_selection(STORY, &[("stories", STORY)]);
    assert_selection(UNIT, &[("unit", UNIT)]);
    for file in [
        "packages/ui/Action.tsx",
        "packages/ui/token.ts",
        "packages/ui/action.module.css",
        "common.ts",
    ] {
        assert_selection(file, &[("stories", STORY), ("unit", UNIT)]);
    }
}

#[test]
fn config_changes_select_only_their_stories() {
    for file in [
        ".storybook/main.ts",
        ".storybook/preview.ts",
        ".storybook/vitest.setup.ts",
    ] {
        assert_selection(file, &[("stories", STORY)]);
    }
    for file in ["custom/main.ts", "custom/preview.ts", SAMPLE] {
        assert_selection(file, &[("examples", SAMPLE)]);
    }
}

#[test]
fn incomplete_patterns_and_tags_warn_without_losing_known_stories() {
    for checks in [false, true] {
        let result = report("vitest-storybook-unknown", "status.stories.tsx", checks);
        let warnings = result["warnings"].to_string();
        assert!(
            warnings.contains("Storybook stories") && warnings.contains("Storybook test tags"),
            "{result}"
        );
        assert!(
            result[if checks { "checks" } else { "selected_tests" }]
                .to_string()
                .contains("status.stories.tsx"),
            "{result}"
        );
    }
}

#[test]
fn missing_config_warns_and_keeps_unit_owner() {
    let result = report("vitest-storybook-missing", "plain.test.ts", false);
    assert!(
        result["warnings"].to_string().contains("Storybook stories"),
        "{result}"
    );
    let targets = result["selected_tests"][0]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1, "{result}");
    assert_eq!(targets[0]["project"], "unit");
}

#[test]
fn storybook_dir_and_partial_exclude_keep_only_the_visible_story() {
    for checks in [false, true] {
        let result = report("vitest-storybook-dir", ".storybook/main.ts", checks);
        assert!(
            result["warnings"].to_string().contains("exclude"),
            "{result}"
        );
        let files = if checks {
            result["checks"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|check| check["files"].as_array().unwrap())
                .collect::<Vec<_>>()
        } else {
            result["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|test| &test["test_file"])
                .collect()
        };
        assert_eq!(files.len(), 1, "{result}");
        assert_eq!(files[0], "stories/Keep.stories.ts", "{result}");
    }
}
