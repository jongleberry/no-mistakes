use super::context::{DiscoveredTestFile, TestAnalysisContext};
use super::test_occurrence_edges::analyze_direct_test_occurrences;
use super::text_edges::{append_locator_text_edges, AppTextIndex, TextEdgeContext};
use super::types::TestFileAnalysis;
use crate::facts::paths::relative_string;
use crate::facts::test_file_occurrences::TestFileOccurrences;
use rayon::prelude::*;
use std::sync::Arc;

pub struct PreparedTestFile {
    pub possible_only: bool,
    pub test_file: DiscoveredTestFile,
    pub occurrences: TestFileOccurrences,
}

pub struct PendingTestFileAnalysis {
    possible_only: bool,
    test_file: DiscoveredTestFile,
    analysis: TestFileAnalysis,
    occurrences: TestFileOccurrences,
}

pub fn analyze_direct_test_files(
    prepared: Vec<PreparedTestFile>,
    context: &TestAnalysisContext<'_>,
) -> Vec<PendingTestFileAnalysis> {
    prepared
        .into_par_iter()
        .map(|prepared| {
            let analysis = analyze_direct_test_occurrences(
                &prepared.test_file,
                context,
                &prepared.occurrences,
            );
            PendingTestFileAnalysis {
                possible_only: prepared.possible_only,
                test_file: prepared.test_file,
                analysis,
                occurrences: prepared.occurrences,
            }
        })
        .collect()
}

pub fn has_text_locator_candidate(
    pending: &[PendingTestFileAnalysis],
    app_text_targets: &[super::text_types::AppTextTarget],
    app_text_index: &AppTextIndex,
    test_policy: crate::playwright_tests::TestPolicy,
) -> bool {
    pending.iter().any(|file| {
        file.occurrences.text_locators().iter().any(|locator| {
            test_policy.allows(locator.status)
                && locator.scope != crate::playwright_tests::TestOccurrenceScope::TeardownHook
                && super::text_edges::locator_has_app_text_candidate(
                    app_text_targets,
                    app_text_index,
                    &locator.value,
                )
        })
    })
}

pub fn has_route_reachability_demand(
    root: &std::path::Path,
    pending: &[PendingTestFileAnalysis],
    app_text_targets: &[super::text_types::AppTextTarget],
    app_text_index: &AppTextIndex,
    test_policy: crate::playwright_tests::TestPolicy,
) -> bool {
    pending.iter().any(|file| {
        let test_file = relative_string(root, &file.test_file.path);
        file.occurrences.text_locators().iter().any(|locator| {
            test_policy.allows(locator.status)
                && locator.scope != crate::playwright_tests::TestOccurrenceScope::TeardownHook
                && super::text_edges::locator_has_app_text_candidate(
                    app_text_targets,
                    app_text_index,
                    &locator.value,
                )
                && file.analysis.edges.iter().any(|edge| {
                    super::text_edges::route_signal_matches_locator(
                        edge,
                        &test_file,
                        locator.test_name.as_deref(),
                        &locator.describe_path,
                        locator.scope,
                        locator.line,
                    )
                })
        })
    })
}

pub fn finish_test_file_analysis(
    pending: Vec<PendingTestFileAnalysis>,
    context: &TestAnalysisContext<'_>,
    text_context: Option<&TextEdgeContext<'_>>,
) -> TestFileAnalysis {
    pending
        .into_par_iter()
        .map(|mut pending| {
            if let Some(text_context) = text_context {
                append_locator_text_edges(
                    &mut pending.analysis.edges,
                    &Arc::new(relative_string(context.root, &pending.test_file.path)),
                    &pending.test_file.test_id_attributes(),
                    text_context,
                    pending.occurrences.text_locators(),
                );
            }
            // Route reachability and locator matching both need the direct
            // routes before we demote them and their dependent text edges.
            if pending.possible_only
                || pending
                    .test_file
                    .contexts
                    .iter()
                    .any(|context| context.uncertain)
            {
                pending
                    .analysis
                    .possible_edges
                    .append(&mut pending.analysis.edges);
                pending.analysis.helper_references.clear();
            }
            pending.analysis
        })
        .reduce(TestFileAnalysis::default, |mut left, mut right| {
            left.uncertain_next_visit |= right.uncertain_next_visit;
            left.possible_edges.append(&mut right.possible_edges);
            left.edges.append(&mut right.edges);
            left.helper_references.append(&mut right.helper_references);
            left.browser_setting_uses
                .append(&mut right.browser_setting_uses);
            left
        })
}
