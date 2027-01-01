use super::pipeline::{analyze_with_policy_and_optional_facts, standalone_facts};
use super::pipeline_options::AnalysisOptions;
use super::types::{Analysis, UniqueSelectorPolicy};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::syntax_errors::from_root;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::{config, playwright_tests};
use anyhow::Result;
use std::path::Path;

#[doc(hidden)]
pub fn analyze_with_policy_from_snapshot(
    root: &Path,
    settings: &config::Settings,
    test_policy: playwright_tests::TestPolicy,
    unique_selector_policy: UniqueSelectorPolicy,
    one_app_of_several: bool,
    snapshot: &VisiblePathSnapshot,
) -> Result<Analysis> {
    let facts = standalone_facts(root, settings, unique_selector_policy, snapshot)?;
    analyze_with_policy_and_optional_facts(
        root,
        settings,
        test_policy,
        unique_selector_policy,
        AnalysisOptions {
            session: None,
            require_routes: true,
            skip_test_file_errors: false,
            one_app_of_several,
            facts: Some(&facts),
            route_import_candidate: None,
            graph_file_universe: facts.graph_files(),
            occurrence_selection: super::pipeline_occurrences::CachedOccurrenceSelection::Exact,
            snapshot,
        },
    )
    .map_err(|error| from_root(root, error))
}

pub fn analyze_with_policy_and_facts_from_snapshot(
    root: &Path,
    settings: &config::Settings,
    test_policy: playwright_tests::TestPolicy,
    unique_selector_policy: UniqueSelectorPolicy,
    one_app_of_several: bool,
    facts: &dyn crate::codebase::dependencies::graph::TsFactLookup,
    (snapshot, session): (&VisiblePathSnapshot, &AnalysisSession),
) -> Result<Analysis> {
    analyze_with_policy_and_optional_facts(
        root,
        settings,
        test_policy,
        unique_selector_policy,
        AnalysisOptions {
            session: Some(session),
            require_routes: true,
            skip_test_file_errors: false,
            one_app_of_several,
            facts: Some(facts),
            route_import_candidate: None,
            graph_file_universe: facts.graph_files(),
            occurrence_selection: super::pipeline_occurrences::CachedOccurrenceSelection::Exact,
            snapshot,
        },
    )
    .map_err(|error| from_root(root, error))
}
