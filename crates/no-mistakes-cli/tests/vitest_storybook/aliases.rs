use super::{invoke, parse_report, report, selected_files};
use serde_json::json;

const VITE_FIXTURE: &str = "vitest-storybook-vite-aliases";
const ARRAY_FIXTURE: &str = "vitest-storybook-array-alias";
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
            assert_eq!(result["fallback_triggered"], false, "{name} {changed}: {result}");
            assert_eq!(selected_files(&result), expected, "{name} {changed}: {result}");
        }
    }
}

#[test]
fn vite_final_alias_replacements_select_only_importing_stories() {
    assert_project_selection(VITE_FIXTURE, "src/components/Detail.tsx", &["src/Card.stories.tsx"]);
    assert_project_selection(VITE_FIXTURE, "mocks/card-stub.tsx", &["src/Card.stories.tsx"]);
    assert_project_selection(VITE_FIXTURE, "mocks/banner-stub.tsx", &["src/Banner.stories.tsx"]);
    assert_project_selection(VITE_FIXTURE, "mocks/tag-stub.tsx", &["src/Tag.stories.tsx"]);
}

#[test]
fn storybook_config_and_real_reads_still_select_all_stories() {
    for file in [".storybook/main.ts", ".storybook/aliases.ts", "data/theme.json"] {
        assert_project_selection(VITE_FIXTURE, file, ALL_STORIES);
    }
}

#[test]
fn vitest_array_resolve_alias_selects_only_importing_story() {
    let result = parse_report(invoke(
        ARRAY_FIXTURE,
        &["tests", "plan", "vitest", "--changed-file", "mocks/card-stub.tsx"],
        None,
    ));
    assert_eq!(result["warnings"], json!([]), "{result}");
    assert_eq!(result["fallback_triggered"], false, "{result}");
    assert_eq!(selected_files(&result), ["src/Card.stories.tsx"], "{result}");
    assert_project_selection(ARRAY_FIXTURE, "mocks/card-stub.tsx", &["src/Card.stories.tsx"]);
}
