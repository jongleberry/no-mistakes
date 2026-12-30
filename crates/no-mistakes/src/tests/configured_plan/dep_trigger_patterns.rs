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

use crate::codebase::dependencies::graph::LinkedPatterns;

fn linked_patterns<'a>(
    sources: &'a crate::codebase::ts_source::SourceStore,
    patterns: &[OrderedPattern],
    tasks: Option<&crate::tests::task_inputs::CompiledTaskInputs>,
) -> Result<Option<LinkedPatterns<'a>>> {
    let Some(links) = sources.plan_links.get() else { return Ok(None) };
    let mut expressions: Vec<_> = patterns.iter()
        .map(|pattern| pattern.matcher.glob().regex().to_owned()).collect();
    if let Some(tasks) = tasks {
        tasks.prefix_patterns(&mut expressions);
    }
    Ok(Some(LinkedPatterns::new(links, &links.root, false, &expressions)?))
}

fn matches_change(
    aliases: Option<&LinkedPatterns<'_>>,
    changed: &Path,
    relative: &str,
    matches: impl Fn(&str) -> bool,
) -> bool {
    matches(relative) || aliases.is_some_and(|paths| {
        paths.any(changed, |alias| matches(&relative_path(paths.root(), alias)))
    })
}
