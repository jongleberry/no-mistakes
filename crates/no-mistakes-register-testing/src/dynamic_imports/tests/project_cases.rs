pub fn exclusions() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        // App scope must not add B's unmocked execution when only A is selected.
        (".no-mistakes-a.yml", vec![]),
        (".no-mistakes-a-app.yml", vec![]),
        (".no-mistakes-a-inline-app.yml", vec![]),
        (
            ".no-mistakes-a-b-app.yml",
            vec!["shared/example.test.mts", "shared/setup.test.mts"],
        ),
        (
            ".no-mistakes.yml",
            vec!["shared/example.test.mts", "shared/setup.test.mts"],
        ),
        (
            ".no-mistakes-b.yml",
            vec!["shared/example.test.mts", "shared/setup.test.mts"],
        ),
        (
            ".no-mistakes-inline.yml",
            vec!["shared/example.test.mts", "shared/setup.test.mts"],
        ),
        (
            ".no-mistakes-imported.yml",
            vec!["shared/example.test.mts", "shared/setup.test.mts"],
        ),
        (
            ".no-mistakes-scope.yml",
            vec!["shared/example.test.mts", "shared/setup.test.mts"],
        ),
        (
            ".no-mistakes-rule-exclude.yml",
            vec!["shared/example.test.mts"],
        ),
        (".no-mistakes-include.yml", vec!["shared/example.test.mts"]),
    ]
}

pub fn setups() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        (
            ".no-mistakes.yml",
            vec![
                "web/excluded.test.mts",
                "web/genuine.test.mts",
                "other/uncovered.test.mts",
                "overlap/shared.test.mts",
                "overlap/helper-cut.test.mts",
                "ordered/order.test.mts",
                "nested/nested.test.mts",
                "nested/sibling.test.mts",
                "ordinary/cut.test.mts",
                "ordinary/sibling.test.mts",
            ],
        ),
        (
            ".no-mistakes-both.yml",
            vec![
                "web/excluded.test.mts",
                "web/genuine.test.mts",
                "overlap/helper-cut.test.mts",
                "ordered/order.test.mts",
                "nested/nested.test.mts",
                "nested/sibling.test.mts",
                "ordinary/cut.test.mts",
                "ordinary/sibling.test.mts",
            ],
        ),
        (
            ".no-mistakes-selected.yml",
            vec!["web/genuine.test.mts", "overlap/helper-cut.test.mts"],
        ),
        (
            ".no-mistakes-playwright.yml",
            vec!["overlap/shared.test.mts"],
        ),
        (
            ".no-mistakes-runner-ignored.yml",
            vec!["web/covered.test.mts"],
        ),
        (".no-mistakes-app-project.yml", vec!["web/genuine.test.mts"]),
        (".no-mistakes-ordered.yml", vec![]),
        (".no-mistakes-reversed.yml", vec!["ordered/order.test.mts"]),
        (
            ".no-mistakes-nested-cut.yml",
            vec!["nested/nested.test.mts"],
        ),
        (".no-mistakes-nested-live.yml", vec![]),
        (
            ".no-mistakes-nested-sibling.yml",
            vec!["nested/sibling.test.mts"],
        ),
        (
            ".no-mistakes-ordinary.yml",
            vec!["ordinary/cut.test.mts", "ordinary/sibling.test.mts"],
        ),
        // Repository checks retain implicit Vitest projects beside narrower Jest matchers.
        (
            ".no-mistakes-runner-overlap.yml",
            vec!["web/covered.test.mts", "other/uncovered.test.mts"],
        ),
        (
            ".no-mistakes-runner-reverse.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-runner-vitest-only.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-runner-vitest-config-overlap.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-runner-jest-config-overlap.yml",
            vec![
                "web/covered.test.mts",
                "web/genuine.test.mts",
                "other/uncovered.test.mts",
            ],
        ),
        (
            ".no-mistakes-runner-playwright-only.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-cjs-helper.yml",
            vec!["other/uncovered.test.mts", "web/genuine.test.mts"],
        ),
        (
            ".no-mistakes-mixed-runners.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-disjoint-runners.yml",
            vec!["other/uncovered.test.mts"],
        ),
        (".no-mistakes-inherit.yml", vec![]),
        (".no-mistakes-independent.yml", vec!["web/covered.test.mts"]),
        (".no-mistakes-omitted.yml", vec!["web/covered.test.mts"]),
        (".no-mistakes-cleared.yml", vec!["web/covered.test.mts"]),
        (".no-mistakes-referenced.yml", vec!["web/covered.test.mts"]),
        (
            ".no-mistakes-partial-projects.yml",
            vec!["web/covered.test.mts"],
        ),
        (".no-mistakes-partial-app.yml", vec!["web/covered.test.mts"]),
        (".no-mistakes-partial-selected.yml", vec![]),
        (".no-mistakes-chained-cuts.yml", vec![]),
        (
            ".no-mistakes-policy-widened.yml",
            vec!["policy/genuine.case.mts"],
        ),
        (
            ".no-mistakes-policy-broad.yml",
            vec!["policy/covered.case.mts", "policy/genuine.case.mts"],
        ),
        (
            ".no-mistakes-policy-default.yml",
            vec!["policy/genuine.case.mts"],
        ),
        (
            ".no-mistakes-lazy-requires.yml",
            vec!["lazy/ordinary.case.cjs", "lazy/setup.case.cjs"],
        ),
        (
            ".no-mistakes-playwright-custom.yml",
            vec!["custom/sample.case.mts"],
        ),
        (
            ".no-mistakes-repository-playwright.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-app-playwright.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-shared-runner-path.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-playwright-invalid-vitest.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-playwright-config.yml",
            vec!["web/covered.test.mts"],
        ),
        (
            ".no-mistakes-mixed-config-runners.yml",
            vec!["web/covered.test.mts"],
        ),
    ]
}
