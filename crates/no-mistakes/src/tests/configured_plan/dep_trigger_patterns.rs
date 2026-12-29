pub(super) struct OrderedPattern {
    negated: bool,
    matcher: GlobMatcher,
}

pub(super) fn compile_ordered_patterns(patterns: &[String]) -> Result<Vec<OrderedPattern>> {
    patterns
        .iter()
        .map(|pattern| {
            let trimmed = pattern.trim();
            let (negated, pattern) = trimmed
                .strip_prefix('!')
                .map_or((false, trimmed), |pattern| (true, pattern.trim()));
            let matcher = GlobBuilder::new(&normalize_trigger_glob(pattern))
                .literal_separator(false)
                .build()?
                .compile_matcher();
            Ok(OrderedPattern { negated, matcher })
        })
        .collect()
}

/// Apply every matching entry in order; the final matching entry decides.
pub(super) fn matches_ordered(patterns: &[OrderedPattern], path: &str) -> bool {
    let mut matched = false;
    for pattern in patterns {
        if pattern.matcher.is_match(path) {
            matched = !pattern.negated;
        }
    }
    matched
}

fn normalize_trigger_glob(pattern: &str) -> String {
    let mut part = pattern.trim().to_string();
    while let Some(rest) = part.strip_prefix("./") {
        part = rest.trim().to_string();
    }
    part
}

pub(in crate::tests) use crate::tests::prepared_plan::test_runner;

pub(in crate::tests) fn ignored_runner(
    framework: TestPlanIgnoredChangedTestsFramework,
) -> TestRunner {
    match framework {
        TestPlanIgnoredChangedTestsFramework::Dotnet => TestRunner::Dotnet,
        TestPlanIgnoredChangedTestsFramework::Playwright => TestRunner::Playwright,
        TestPlanIgnoredChangedTestsFramework::Vitest => TestRunner::Vitest,
        TestPlanIgnoredChangedTestsFramework::Swift => TestRunner::Swift,
        TestPlanIgnoredChangedTestsFramework::Python => TestRunner::Python,
        TestPlanIgnoredChangedTestsFramework::Go => TestRunner::Go,
        TestPlanIgnoredChangedTestsFramework::Cargo => TestRunner::Cargo,
        TestPlanIgnoredChangedTestsFramework::Rails => TestRunner::Rails,
        TestPlanIgnoredChangedTestsFramework::Php => TestRunner::Php,
        TestPlanIgnoredChangedTestsFramework::Java => TestRunner::Java,
        TestPlanIgnoredChangedTestsFramework::Kotlin => TestRunner::Kotlin,
        TestPlanIgnoredChangedTestsFramework::Elixir => TestRunner::Elixir,
        TestPlanIgnoredChangedTestsFramework::Dart => TestRunner::Dart,
        TestPlanIgnoredChangedTestsFramework::Bun => TestRunner::Bun,
        TestPlanIgnoredChangedTestsFramework::Node => TestRunner::Node,
        TestPlanIgnoredChangedTestsFramework::Jest => TestRunner::Jest,
    }
}

fn matches_change(
    sources: &crate::codebase::ts_source::SourceStore,
    changed: &Path,
    relative: &str,
    matches: impl Fn(&str) -> bool,
) -> bool {
    matches(relative) || sources.plan_links.get().is_some_and(|links| {
        links.spellings(changed).any(|alias| matches(&relative_path(&links.root, &alias)))
    })
}
