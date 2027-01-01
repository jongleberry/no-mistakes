use super::{Arc, Path, Result, Settings, TsFactLookup, VisiblePathSnapshot};
use crate::codebase::check_facts::PreparedPlaywrightTests;
use crate::codebase::ts_resolver::TsConfig;
use crate::playwright::analysis::discover::discover_test_files_from_visible;
use crate::playwright::playwright_config;

#[doc(hidden)]
pub fn discover_playwright_test_files(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
    test_policy: crate::playwright::playwright_tests::TestPolicy,
) -> Result<PreparedPlaywrightTests> {
    let (tests, mut warnings) = discover_graph_tests(root, settings, facts, snapshot, None)?;
    for test in tests.iter() {
        let Some(prepared) = facts.and_then(|facts| facts.get_playwright_facts(&test.path)) else {
            continue;
        };
        for usage in prepared
            .suite_uses
            .iter()
            .filter(|usage| usage.affects(test_policy))
        {
            let path = no_mistakes_playwright::facts::paths::relative_string(root, &test.path);
            Arc::make_mut(&mut warnings).push(format!(
                "{path}:{}: cannot determine whether {} changes the project page. Use a statically bound test and literal options.",
                usage.line, usage.label()
            ));
        }
    }
    Ok((tests, warnings))
}

pub(crate) fn discover_graph_tests(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
    tsconfig: Option<(
        &TsConfig,
        Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
        Option<&crate::codebase::playwright_hooks::UnresolvedProjects>,
    )>,
) -> Result<PreparedPlaywrightTests> {
    if let Some((files, warnings)) =
        facts.and_then(|facts| facts.get_playwright_test_selection(settings))
    {
        return Ok((Arc::clone(files), Arc::clone(warnings)));
    }
    if let Some(test_files) =
        facts.and_then(|facts| facts.get_playwright_test_files(settings.project.as_deref()))
    {
        let warnings = facts
            .map(|facts| {
                facts
                    .playwright_matcher_warnings(settings.project.as_deref())
                    .to_vec()
            })
            .unwrap_or_default();
        return Ok((test_files, Arc::new(warnings)));
    }
    let sources = snapshot.source_store_for(root);
    let paths = &settings.playwright_configs;
    let selected = settings.project.as_deref();
    let playwright = if let Some((tsconfig, catalog, unresolved)) = tsconfig {
        let mut graph = playwright_config::GraphProjects::new(tsconfig, Arc::clone(&sources));
        graph.catalog = catalog;
        graph.unresolved = unresolved;
        playwright_config::load_selected(root, paths, selected, Some(&sources), Some(&graph))?
    } else {
        playwright_config::load_many_with_sources(root, paths, selected, Some(&sources))?
    };
    let warnings = playwright.matcher_warnings(root);
    let files = crate::perf_trace::trace("playwright.discover_test_files", || {
        discover_test_files_from_visible(root, settings, &playwright, snapshot)
    })?;
    Ok((Arc::new(files), Arc::new(warnings)))
}
