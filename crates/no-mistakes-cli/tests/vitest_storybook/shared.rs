use super::{assert_story_warning, report, selected_files};

#[test]
fn shared_story_keeps_fallback_for_a_second_unread_project() {
    for checks in [false, true] {
        for (file, fallback) in [
            ("shared.stories.ts", true),
            ("known.stories.ts", false),
            ("ordinary.test.ts", false),
        ] {
            let result = report("vitest-storybook-shared", file, checks);
            assert_story_warning(&result);
            assert_eq!(result["fallback_triggered"], fallback, "{file}: {result}");
            if !checks {
                assert_eq!(selected_files(&result), [file], "{result}");
            }
        }
    }
}

#[test]
fn imported_story_projects_keep_the_runner_config() {
    for config in ["pair.yml", "three.yml", "spread.yml", "external.yml"] {
        for checks in [false, true] {
            for (file, fallback) in [("shared.stories.ts", true), ("known.stories.ts", false)] {
                let args: &[&str] = if checks {
                    &["impacted-checks", file]
                } else {
                    &["tests", "plan", "vitest", "--changed-file", file]
                };
                let result = super::parse_report(super::invoke(
                    "vitest-storybook-imported",
                    args,
                    Some(config),
                ));
                assert_story_warning(&result);
                assert_eq!(result["fallback_triggered"], fallback, "{config}: {result}");
                if !checks {
                    assert_eq!(selected_files(&result), [file], "{result}");
                }
            }
        }
    }
}
