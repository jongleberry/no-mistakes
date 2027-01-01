use crate::codebase::check_facts::PlaywrightOccurrenceKey;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::analysis::{
    context::{DiscoveredTestFile, TestAnalysisContext},
    test_file,
    types::Edge as PlaywrightEdge,
};
use crate::playwright::config::Settings;
use rayon::prelude::*;

pub(super) fn direct_test_edges(
    test_files: &[DiscoveredTestFile],
    facts: Option<&dyn TsFactLookup>,
    settings: &Settings,
    test_analysis: &TestAnalysisContext<'_>,
) -> Vec<PlaywrightEdge> {
    test_files
        .par_iter()
        .filter_map(|test_file| {
            match facts.and_then(|facts| facts.get_playwright_facts(&test_file.path)) {
                Some(playwright) => {
                    let attributes = test_file.test_id_attributes();
                    let key = PlaywrightOccurrenceKey::new(
                        &settings.navigation_helpers,
                        &settings.selector_wrappers,
                        &settings.selector_attributes,
                        &settings.component_selector_attributes,
                        settings.html_ids,
                        &attributes,
                    );
                    playwright
                        .suite_occurrences(&key, settings.playwright_configs.is_empty())
                        .map(|occurrences| {
                            test_file::analyze_test_occurrences(
                                test_file,
                                test_analysis,
                                &occurrences,
                            )
                            .edges
                        })
                }
                None => {
                    if facts.is_some_and(|facts| {
                        facts.get_playwright_parse_error(&test_file.path).is_some()
                    }) {
                        return None;
                    }
                    test_file::analyze_test_file(test_file, test_analysis)
                        .ok()
                        .map(|analysis| analysis.edges)
                }
            }
        })
        .flatten()
        .collect()
}
