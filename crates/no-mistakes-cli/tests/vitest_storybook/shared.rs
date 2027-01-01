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
