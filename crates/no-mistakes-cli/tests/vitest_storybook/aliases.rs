use super::{invoke, parse_report, report, selected_files};
use serde_json::json;

const VITE_FIXTURE: &str = "vitest-storybook-vite-aliases";
const ARRAY_FIXTURE: &str = "vitest-storybook-array-alias";
const OBJECT_FIXTURE: &str = "vitest-storybook-object-alias";
const MERGE_CONFIG_FIXTURE: &str = "vitest-storybook-vite-merge-config";
const MUTATE_ALIAS_FIXTURE: &str = "vitest-storybook-vite-mutate-alias";
const ALL_STORIES: &[&str] = &[
    "src/Banner.stories.tsx",
    "src/Button.stories.tsx",
    "src/Card.stories.tsx",
    "src/Tag.stories.tsx",
];

fn assert_project_selection(name: &str, changed: &str, expected: &[&str]) {
    for checks in [false, true] {
        let result = report(name, changed, checks);
        assert_eq!(result["warnings"], json!([]), "{name} {changed}: {result}");
        if checks {
            let mut actual: Vec<&str> = result["checks"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|check| check["files"].as_array().unwrap())
                .map(|file| file.as_str().unwrap())
                .collect();
            actual.sort_unstable();
            assert_eq!(actual, expected, "{name} {changed}: {result}");
        } else {
            assert_eq!(
                result["fallback_triggered"], false,
                "{name} {changed}: {result}"
            );
            assert_eq!(
                selected_files(&result),
                expected,
                "{name} {changed}: {result}"
            );
        }
    }
}

fn assert_three_target_forms(fixture: &str) {
    for (changed, story) in [
        ("src/components/PanelDetail.tsx", "src/Panel.stories.tsx"),
        ("mocks/panel-stub.tsx", "src/Panel.stories.tsx"),
        ("src/components/CardDetail.tsx", "src/Card.stories.tsx"),
        ("mocks/card-stub.tsx", "src/Card.stories.tsx"),
        ("src/components/BannerDetail.tsx", "src/Banner.stories.tsx"),
        ("mocks/banner-stub.tsx", "src/Banner.stories.tsx"),
    ] {
        assert_project_selection(fixture, changed, &[story]);
    }
}

#[test]
fn vite_final_alias_replacements_select_only_importing_stories() {
    for (changed, story) in [
        ("src/components/Detail.tsx", "src/Card.stories.tsx"),
        ("mocks/card-stub.tsx", "src/Card.stories.tsx"),
        ("src/components/BannerDetail.tsx", "src/Banner.stories.tsx"),
        ("mocks/banner-stub.tsx", "src/Banner.stories.tsx"),
    ] {
        assert_project_selection(VITE_FIXTURE, changed, &[story]);
    }
}

#[test]
fn alias_coverage_requires_both_entries_generated_by_one_map_call() {
    for changed in ["mocks/tag-stub.tsx", "src/components/TagDetail.tsx"] {
        assert_project_selection(VITE_FIXTURE, changed, ALL_STORIES);
    }
}

#[test]
fn storybook_config_and_real_reads_still_select_all_stories() {
    for file in [".storybook/main.ts", ".storybook/aliases.ts", "data/theme.json"] {
        assert_project_selection(VITE_FIXTURE, file, ALL_STORIES);
    }
}

#[test]
fn vitest_object_resolve_alias_selects_only_importing_stories() {
    assert_three_target_forms(OBJECT_FIXTURE);
}

#[test]
fn vitest_array_and_regex_resolve_alias_select_only_importing_stories() {
    for (changed, story) in [
        ("src/components/CardDetail.tsx", "src/Card.stories.tsx"),
        ("mocks/card-stub.tsx", "src/Card.stories.tsx"),
        ("src/components/BannerDetail.tsx", "src/Banner.stories.tsx"),
        ("mocks/banner-stub.tsx", "src/Banner.stories.tsx"),
        ("src/components/TagDetail.tsx", "src/Tag.stories.tsx"),
        ("mocks/tag-stub.tsx", "src/Tag.stories.tsx"),
    ] {
        let result = parse_report(invoke(
            ARRAY_FIXTURE,
            &["tests", "plan", "vitest", "--changed-file", changed],
            None,
        ));
        assert_eq!(result["warnings"], json!([]), "{changed}: {result}");
        assert_eq!(result["fallback_triggered"], false, "{changed}: {result}");
        assert_eq!(selected_files(&result), [story], "{changed}: {result}");
        assert_project_selection(ARRAY_FIXTURE, changed, &[story]);
    }
}

#[test]
fn vite_final_merge_config_selects_only_importing_stories() {
    assert_three_target_forms(MERGE_CONFIG_FIXTURE);
}

#[test]
fn vite_final_config_assignment_selects_only_importing_stories() {
    assert_three_target_forms(MUTATE_ALIAS_FIXTURE);
}
