use super::report;
use std::collections::BTreeSet;

#[test]
fn optional_storybook_keeps_ordinary_discovery_only_where_needed() {
    for (file, projects) in [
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
        assert_eq!(result["warnings"], serde_json::json!([]), "{result}");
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
        assert!(
            result["warnings"].to_string().contains("Storybook stories"),
            "{result}"
        );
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
        let selected: Vec<_> = result["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(
            selected,
            ["example.stories.ts", "ordinary.check.ts"],
            "{name}: {result}"
        );
        assert_eq!(result["fallback_triggered"], incomplete, "{name}: {result}");
        if incomplete {
            assert!(
                result["warnings"].to_string().contains("Storybook stories"),
                "{result}"
            );
        } else {
            assert_eq!(
                result["warnings"],
                serde_json::json!([]),
                "{name}: {result}"
            );
        }
    }
}
