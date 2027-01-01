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

#[test]
fn storybook_review_data_props_and_unrelated_plugins_do_not_trigger_fallback() {
    for (name, file) in [
        ("vitest-storybook-props", "card.stories.ts"),
        ("vitest-storybook-external", "plain.test.ts"),
        ("vitest-storybook-cleared", "plain.test.ts"),
    ] {
        for checks in [false, true] {
            let result = report(name, file, checks);
            assert_eq!(
                result["warnings"],
                serde_json::json!([]),
                "{name}: {result}"
            );
            assert_eq!(result["fallback_triggered"], false, "{name}: {result}");
            let selected = if checks {
                &result["checks"][0]["files"][0]
            } else {
                &result["selected_tests"][0]["test_file"]
            };
            assert_eq!(selected, file, "{name}: {result}");
        }
    }
}

#[test]
fn storybook_review_indirect_addon_keeps_known_tests_and_warns() {
    for form in [
        "namespace",
        "spread",
        "wrapper",
        "factory",
        "named",
        "reexport",
    ] {
        let name = format!("vitest-storybook-{form}");
        let result = report(&name, "plain.test.ts", false);
        assert!(
            result["warnings"].to_string().contains("Storybook stories"),
            "{name}: {result}"
        );
        assert_eq!(
            result["selected_tests"][0]["test_file"], "plain.test.ts",
            "{result}"
        );
    }
}

#[test]
fn storybook_review_preserves_merged_plugins_and_reports_mutated_lists() {
    let merged = report("vitest-storybook-merged", "card.stories.ts", false);
    assert!(
        merged["warnings"]
            .to_string()
            .contains("Storybook test tags"),
        "{merged}"
    );
    assert_eq!(
        merged["selected_tests"][0]["test_file"], "card.stories.ts",
        "{merged}"
    );
    let mutated = report("vitest-storybook-mutation", "second/card.stories.ts", false);
    assert!(
        mutated["warnings"]
            .to_string()
            .contains("Storybook stories"),
        "{mutated}"
    );
    assert_eq!(
        mutated["selected_tests"],
        serde_json::json!([]),
        "{mutated}"
    );
    let first = report("vitest-storybook-mutation", "first/card.stories.ts", false);
    assert_eq!(
        first["selected_tests"][0]["test_file"], "first/card.stories.ts",
        "{first}"
    );
}

#[test]
fn storybook_config_directory_with_glob_characters_still_matches() {
    let name = "vitest-storybook-glob-dir";
    let sibling = report(name, "u/card.stories.ts", false);
    assert_eq!(
        sibling["selected_tests"],
        serde_json::json!([]),
        "{sibling}"
    );
    assert_story_selected(name, "[ui]/card.stories.ts");
}

#[test]
fn storybook_imported_default_object_warns_about_unread_tags() {
    assert_unread_tags("vitest-storybook-imported-tags");
}

#[test]
fn storybook_preview_spread_warns_about_unread_tags() {
    assert_unread_tags("vitest-storybook-preview-spread");
}

#[test]
fn storybook_metadata_svelte_uses_tag_text_on_parse_failure() {
    assert_component_tags("svelte");
}

#[test]
fn storybook_metadata_vue_uses_tag_text_on_parse_failure() {
    assert_component_tags("vue");
}

fn assert_component_tags(extension: &str) {
    let name = format!("vitest-storybook-{extension}");
    let file = format!("card.stories.{extension}");
    let tagged = report(&format!("{name}-tags"), &file, false);
    assert!(
        tagged["warnings"]
            .to_string()
            .contains("Storybook test tags"),
        "{tagged}"
    );
    assert_story_selected(&name, &file);
}

#[test]
fn storybook_metadata_reexport_warns_but_local_alias_is_readable() {
    assert_story_selected("vitest-storybook-local-alias", "card.stories.ts");
    assert_unread_tags("vitest-storybook-meta-reexport");
}

#[test]
fn storybook_metadata_imported_preview_alias_warns() {
    assert_unread_tags("vitest-storybook-preview-alias");
}

#[test]
fn storybook_metadata_local_preview_alias_reads_skip_tags() {
    assert_unread_tags("vitest-storybook-preview-local");
}

fn assert_unread_tags(name: &str) {
    let result = report(name, "card.stories.ts", false);
    assert!(
        result["warnings"]
            .to_string()
            .contains("Storybook test tags"),
        "{result}"
    );
    assert_eq!(
        result["selected_tests"][0]["test_file"], "card.stories.ts",
        "{result}"
    );
}

#[test]
fn storybook_review_strict_policy_fails_for_unreadable_stories_and_tags() {
    let root = fixture("vitest-storybook-strict");
    for mut args in [
        vec!["tests", "plan", "vitest", "--changed-file"],
        vec!["impacted-checks"],
    ] {
        args.extend([
            "status.stories.ts",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        for field in ["Storybook stories", "Storybook test tags"] {
            assert!(error.contains(field), "{error}");
        }
    }
}

fn assert_story_selected(name: &str, changed: &str) {
    let result = report(name, changed, false);
    assert_eq!(
        result["warnings"],
        serde_json::json!([]),
        "{name}: {result}"
    );
    assert_eq!(
        result["selected_tests"][0]["test_file"], changed,
        "{name}: {result}"
    );
}

#[test]
fn include_source_below_a_nested_project_root_keeps_its_directory() {
    assert_story_selected(
        "vitest-storybook-nested-source",
        "packages/ui/src/widget.ts",
    );
    assert_story_selected(
        "vitest-storybook-nested-source",
        "packages/ui/card.stories.ts",
    );
}

#[test]
fn storybook_plugin_from_a_named_extends_config_selects_its_stories() {
    assert_story_selected("vitest-storybook-extends", "card.stories.ts");
    // Vite joins the base's plugins with the project's own.
    assert_story_selected("vitest-storybook-extends-plugins", "card.stories.ts");
}

#[test]
fn object_entry_directory_with_glob_characters_is_matched_literally() {
    assert_story_selected("vitest-storybook-object-dir", "[ui]/card.stories.ts");
}

const ROW_STORY: &str = "web/storybook/a.stories.tsx";
const ROW_UNIT: &str = "src/u1.test.ts";

fn assert_storybook_row(name: &str) {
    for changed in [
        ROW_UNIT,
        ROW_STORY,
        "web/shared.ts",
        "web/.storybook/main.ts",
    ] {
        let result = report(name, changed, false);
        assert_eq!(
            result["warnings"],
            serde_json::json!([]),
            "{name}: {result}"
        );
        assert_eq!(result["fallback_triggered"], false, "{name}: {result}");
        let tests = result["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{name}: {result}");
        let expected = if changed == ROW_UNIT {
            ROW_UNIT
        } else {
            ROW_STORY
        };
        assert_eq!(tests[0]["test_file"], expected, "{name}: {result}");
    }
}

fn assert_alternate_branch(name: &str) {
    let root = fixture(name);
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--changed-file",
        "web/shared.ts",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("conditional.yml").to_str().unwrap(),
        "--format",
        "json",
        "--full-suite-threshold",
        "off",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(plan["selected_tests"][0]["test_file"], ROW_STORY, "{plan}");
}

#[test]
fn storybook_plan_literal() {
    assert_storybook_row("vitest-storybook-literal");
    assert_alternate_branch("vitest-storybook-literal");
}

#[test]
fn storybook_plan_dirname() {
    assert_storybook_row("vitest-storybook-dirname");
    assert_alternate_branch("vitest-storybook-dirname");
}

#[test]
fn storybook_plan_cwd() {
    assert_storybook_row("vitest-storybook-cwd");
}

#[test]
fn storybook_plan_conditional() {
    assert_storybook_row("vitest-storybook-conditional");
}

#[test]
fn storybook_plan_all_plugin_branches() {
    for story in [ROW_STORY, "web/other.stories.ts", "web/third.stories.ts"] {
        assert_story_selected("vitest-storybook-branches", story);
    }
}

#[test]
fn storybook_plan_unreadable_keeps_explicit_candidates_and_warns() {
    for changed in [ROW_UNIT, ROW_STORY, "web/shared.ts"] {
        let result = report("vitest-storybook-unread", changed, false);
        assert!(
            result["warnings"].to_string().contains("Storybook stories"),
            "{result}"
        );
        let expected = if changed == ROW_UNIT {
            ROW_UNIT
        } else {
            ROW_STORY
        };
        assert_eq!(
            result["selected_tests"][0]["test_file"], expected,
            "{result}"
        );
        assert_eq!(
            result["fallback_triggered"],
            changed == "web/shared.ts",
            "{result}"
        );
    }
}

#[test]
fn storybook_plan_command_directory_differs_from_root_and_config() {
    assert_story_selected("vitest-storybook-command", "runner/item.stories.ts");
}

#[test]
fn storybook_plan_strict_rejects_even_a_targeted_warning() {
    let root = fixture("vitest-storybook-unread");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--changed-file",
        ROW_UNIT,
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("strict.yml").to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("Storybook stories"));
}

#[path = "vitest_storybook_optional.rs"]
mod optional;
