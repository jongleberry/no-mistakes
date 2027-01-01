// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const STORY: &str = "packages/ui/Action.stories.tsx";
const UNIT: &str = "packages/ui/action.test.ts";
const SAMPLE: &str = "examples/card.sample.tsx";

fn report(name: &str, changed: &str, checks: bool) -> Value {
    let args: &[&str] = if checks {
        &["impacted-checks", changed]
    } else {
        &["tests", "plan", "vitest", "--changed-file", changed]
    };
    parse_report(invoke(name, args, None))
}

fn parse_report(output: std::process::Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn invoke(name: &str, input: &[&str], config: Option<&str>) -> std::process::Output {
    let root = fixture(name);
    let mut args = input.to_vec();
    if args[0] == "tests" {
        args.extend(["--full-suite-threshold", "off"]);
    }
    args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let config = config.map(|file| root.join(file));
    if let Some(path) = &config {
        args.extend(["--config", path.to_str().unwrap()]);
    }
    run(&args)
}

fn assert_selection(changed: &str, expected: &[(&str, &str)]) {
    for checks in [false, true] {
        let result = report("vitest-storybook", changed, checks);
        assert_eq!(result["warnings"], json!([]), "{changed}: {result}");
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
    assert_story_warning(&result);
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
            assert_eq!(result["warnings"], json!([]), "{name}: {result}");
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
        assert_story_warning(&result);
        assert_eq!(selected_files(&result), ["plain.test.ts"], "{result}");
    }
}

#[test]
fn storybook_review_preserves_merged_plugins_and_reports_mutated_lists() {
    assert_unread_tags("vitest-storybook-merged");
    let mutated = report("vitest-storybook-mutation", "second/card.stories.ts", false);
    assert_story_warning(&mutated);
    assert_eq!(mutated["selected_tests"], json!([]), "{mutated}");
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
    assert_eq!(sibling["selected_tests"], json!([]), "{sibling}");
    assert_story_selected(name, "[ui]/card.stories.ts");
}

#[test]
fn storybook_metadata_warns_for_unreadable_tags_and_reexports() {
    for name in [
        "imported-tags",
        "preview-spread",
        "meta-reexport",
        "preview-alias",
        "preview-local",
    ] {
        assert_unread_tags(&format!("vitest-storybook-{name}"));
    }
    assert_story_selected("vitest-storybook-local-alias", "card.stories.ts");
}

#[test]
fn storybook_component_metadata_uses_tag_text_on_parse_failure() {
    for extension in ["svelte", "vue"] {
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
}

fn assert_story_warning(result: &Value) {
    assert!(
        result["warnings"].to_string().contains("Storybook stories"),
        "{result}"
    );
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
    for args in [
        &[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "status.stories.ts",
        ][..],
        &["impacted-checks", "status.stories.ts"],
    ] {
        let output = invoke("vitest-storybook-strict", args, None);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        for field in ["Storybook stories", "Storybook test tags"] {
            assert!(error.contains(field), "{error}");
        }
    }
}

fn assert_story_selected(name: &str, changed: &str) {
    let result = report(name, changed, false);
    assert_eq!(result["warnings"], json!([]), "{name}: {result}");
    assert_eq!(selected_files(&result), [changed], "{name}: {result}");
}

#[test]
fn include_source_below_a_nested_project_root_keeps_its_directory() {
    for file in ["packages/ui/src/widget.ts", "packages/ui/card.stories.ts"] {
        assert_story_selected("vitest-storybook-nested-source", file);
    }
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

#[test]
fn storybook_plan_config_paths_and_conditional_plugins() {
    for name in [
        "vitest-storybook-literal",
        "vitest-storybook-dirname",
        "vitest-storybook-cwd",
        "vitest-storybook-conditional",
    ] {
        for (changed, expected) in [
            (ROW_UNIT, ROW_UNIT),
            (ROW_STORY, ROW_STORY),
            ("web/shared.ts", ROW_STORY),
            ("web/.storybook/main.ts", ROW_STORY),
        ] {
            let result = report(name, changed, false);
            assert_eq!(result["warnings"], json!([]), "{name}: {result}");
            assert_eq!(result["fallback_triggered"], false, "{name}: {result}");
            assert_eq!(selected_files(&result), [expected], "{name}: {result}");
        }
    }
}

fn selected_files(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn storybook_plan_alternate_branch() {
    for name in ["vitest-storybook-literal", "vitest-storybook-dirname"] {
        let plan = parse_report(invoke(
            name,
            &["tests", "plan", "vitest", "--changed-file", "web/shared.ts"],
            Some("conditional.yml"),
        ));
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(selected_files(&plan), [ROW_STORY], "{plan}");
    }
}

#[test]
fn storybook_plan_all_plugin_branches() {
    for story in [ROW_STORY, "web/other.stories.ts", "web/third.stories.ts"] {
        assert_story_selected("vitest-storybook-branches", story);
    }
}

#[test]
fn storybook_plan_unreadable_keeps_explicit_candidates_and_warns() {
    for (changed, expected, fallback) in [
        (ROW_UNIT, ROW_UNIT, false),
        (ROW_STORY, ROW_STORY, false),
        ("web/shared.ts", ROW_STORY, true),
    ] {
        let result = report("vitest-storybook-unread", changed, false);
        assert_story_warning(&result);
        assert_eq!(selected_files(&result), [expected], "{result}");
        assert_eq!(result["fallback_triggered"], fallback, "{result}");
    }
}

#[path = "vitest_storybook/aliases.rs"]
mod aliases;
#[path = "vitest_storybook/aliases_safety.rs"]
mod aliases_safety;
#[path = "vitest_storybook/aliases_shapes.rs"]
mod aliases_shapes;
#[path = "vitest_storybook/shared.rs"]
mod shared;

#[test]
fn storybook_plan_command_directory_differs_from_root_and_config() {
    assert_story_selected("vitest-storybook-command", "runner/item.stories.ts");
}

#[test]
fn storybook_plan_strict_rejects_even_a_targeted_warning() {
    let output = invoke(
        "vitest-storybook-unread",
        &["tests", "plan", "vitest", "--changed-file", ROW_UNIT],
        Some("strict.yml"),
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("Storybook stories"));
}

#[test]
fn optional_storybook_keeps_ordinary_discovery_only_where_needed() {
    for (file, projects) in [
        ("ordinary.test.mdx", vec!["and", "choice", "or", "spread"]),
        ("ordinary.check.ts", vec!["and", "choice", "or", "spread"]),
        ("regular.test.ts", vec!["defaults"]),
        (
            "example.stories.ts",
            vec![
                "and", "both", "choice", "defaults", "direct", "or", "spread",
            ],
        ),
    ] {
        let result = report("vitest-storybook-optional", file, false);
        assert_eq!(result["warnings"], json!([]), "{result}");
        assert_eq!(result["fallback_triggered"], false, "{result}");
        let test = &result["selected_tests"][0];
        assert_eq!(test["test_file"], file, "{result}");
        let actual: BTreeSet<_> = test["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|target| target["project"].as_str().unwrap())
            .collect();
        assert_eq!(actual, projects.into_iter().collect(), "{result}");
    }
}

#[test]
fn unknown_storybook_branch_warns_and_keeps_both_candidates() {
    for file in ["ordinary.check.ts", "example.stories.ts"] {
        let result = report("vitest-storybook-unknown-branch", file, false);
        assert_story_warning(&result);
        assert_eq!(result["selected_tests"][0]["test_file"], file, "{result}");
        assert_eq!(result["fallback_triggered"], false, "{result}");
    }
}

#[test]
fn only_an_untraceable_plugin_list_leaves_storybook_discovery_incomplete() {
    for (name, incomplete) in [
        ("vitest-storybook-react-sibling", false),
        ("vitest-storybook-react-choice", false),
        ("vitest-storybook-react-spread", false),
        ("vitest-storybook-unknown-branch", true),
        ("vitest-storybook-unknown-spread", true),
    ] {
        let result = report(name, "shared.ts", false);
        assert_eq!(
            selected_files(&result),
            ["example.stories.ts", "ordinary.check.ts"],
            "{name}: {result}"
        );
        assert_eq!(result["fallback_triggered"], incomplete, "{name}: {result}");
        if incomplete {
            assert_story_warning(&result);
        } else {
            assert_eq!(result["warnings"], json!([]), "{name}: {result}");
        }
    }
}

#[test]
fn storybook_entrypoints_guard_against_hidden_stories() {
    let name = "vitest-storybook-unread";
    for entry in ["web/shared.ts", "web/shared.ts#title"] {
        let plan = parse_report(invoke(
            name,
            &["tests", "plan", "vitest", "--entrypoint", entry],
            None,
        ));
        assert_story_warning(&plan);
        assert_eq!(plan["fallback_triggered"], true, "{plan}");
    }
    let plan = parse_report(invoke(
        name,
        &["tests", "plan", "--entrypoint", ROW_UNIT],
        None,
    ));
    assert_story_warning(&plan);
    assert_eq!(selected_files(&plan), [ROW_UNIT]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
}

#[test]
fn storybook_docs_and_always_enabled_merged_plugins_skip_ordinary_files() {
    let merged = "vitest-storybook-merged-optional";
    for (name, file) in [
        ("vitest-storybook-optional", "guide.mdx"),
        (merged, "ordinary.test.ts"),
    ] {
        let plan = report(name, file, false);
        assert_eq!(plan["selected_tests"], json!([]), "{plan}");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
    }
    for file in ["base.stories.ts", "extra.stories.ts"] {
        assert_story_selected(merged, file);
    }
}
