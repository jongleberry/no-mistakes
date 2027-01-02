mod accepted_bounds;
pub use accepted_bounds::AcceptedStatementBound;
mod companion_imports;
pub(crate) use companion_imports::merge_companion_import_plans;
#[doc(hidden)]
pub use companion_imports::{CompanionImportSourceCheck, PreparedCompanionImportPlan};
#[doc(hidden)]
pub mod batch;
mod collect;
mod collect_helpers;
mod family_scope;
mod request;
pub(crate) use request::FactRequest;
#[doc(hidden)]
pub mod file;
mod file_parse_error;
pub(crate) use file_parse_error::panic_facts as panicked_file_facts;
mod map;
pub use map::PreparedPlaywrightTests;
mod flow_scope;
mod plan;
mod playwright_facts;
mod playwright_plan;
mod playwright_provenance;
mod runner;
#[doc(hidden)]
pub mod sql_scope;
mod staged_playwright;
pub mod workspace_setup;
#[doc(hidden)]
pub use staged_playwright::{collect_precollected_route_facts, PrecollectedRouteFacts};
pub mod sql_source_prerequisites;
mod stats;
#[doc(hidden)]
pub use sql_source_prerequisites::SqlSourcePrerequisites;

use rustc_hash::FxHashSet;
use std::path::{Path, PathBuf};

pub(super) struct SupplementalFactInput<'a, T> {
    pub(super) facts: T,
    pub(super) call_sites: &'a [PathBuf],
}

/// Borrowed path membership used by request-scoped finite-set projections.
#[doc(hidden)]
pub struct PathMembership<'a> {
    index: FxHashSet<&'a Path>,
}

impl<'a> PathMembership<'a> {
    /// Build one index without cloning the existing path universe.
    #[inline]
    pub fn new(paths: &'a [PathBuf]) -> Self {
        Self {
            index: paths.iter().map(PathBuf::as_path).collect(),
        }
    }

    /// Return whether `path` is present in the borrowed index.
    #[inline]
    pub fn contains(&self, path: &Path) -> bool {
        self.index.contains(path)
    }
}

/// Keep candidates in their original order, including duplicate matches.
#[doc(hidden)]
pub fn ordered_path_intersection(candidates: &[PathBuf], scope: &[PathBuf]) -> Vec<PathBuf> {
    let scope = PathMembership::new(scope);
    candidates
        .iter()
        .filter(|path| scope.contains(path))
        .cloned()
        .collect()
}

/// Exclude paths present in either indexed scope, preserving order/duplicates.
#[doc(hidden)]
pub fn ordered_path_exclusion(
    candidates: &[PathBuf],
    primary: &[PathBuf],
    graph: &[PathBuf],
) -> Vec<PathBuf> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let primary = PathMembership::new(primary);
    let graph = PathMembership::new(graph);
    candidates
        .iter()
        .filter(|path| !primary.contains(path) && !graph.contains(path))
        .cloned()
        .collect()
}

pub fn into_ordered_path_exclusion(
    candidates: Vec<PathBuf>,
    primary: &[PathBuf],
    graph: &[PathBuf],
) -> Vec<PathBuf> {
    if candidates.is_empty() {
        return candidates;
    }
    let primary = PathMembership::new(primary);
    let graph = PathMembership::new(graph);
    candidates
        .into_iter()
        .filter(|path| !primary.contains(path) && !graph.contains(path))
        .collect()
}

mod query_gaps;
#[doc(hidden)]
pub use query_gaps::QueryApplication;
pub(crate) use query_gaps::QueryGap;
mod sql_verdicts;
pub use batch::{collect_check_fact_batch_with_session, BatchCheckFactRequest};
pub(crate) use collect::graph_only_files;
pub use collect::{
    collect_check_facts, collect_check_facts_with_graph_files_and_playwright,
    collect_check_facts_with_graph_files_playwright_and_session,
    collect_check_facts_with_graph_files_playwright_and_sources,
    collect_check_facts_with_graph_files_playwright_sources_and_session,
    collect_check_facts_with_playwright, collect_check_facts_with_playwright_and_session,
    collect_check_facts_with_supplemental_call_sites, collect_prepared_check_facts,
};
#[doc(hidden)]
pub use collect::{
    collect_check_facts_with_precollected_file_facts,
    collect_check_facts_with_precollected_graph_facts_and_sources, collect_wave_check_file_facts,
};
#[doc(hidden)]
pub use family_scope::{
    configure_family_path_scopes, configure_nextjs_api_route_source_scope,
    configure_nextjs_caching_scope, FamilyPathScope,
};
pub(crate) use family_scope::{quoted_specifiers, QUEUE_PACKAGES};
pub(crate) use file::is_mdx_file;
pub(crate) use map::PlaywrightTestFilesByProject;
pub use map::{CheckFactMap, CheckFileFacts};
pub use plan::CheckFactPlan;
pub(crate) use playwright_facts::PlaywrightTestFacts;
pub use playwright_plan::PlaywrightFactPlan;
#[doc(hidden)]
pub use playwright_plan::PlaywrightFactSelection;
pub(crate) use playwright_plan::{
    PlaywrightModuleResolution, PlaywrightOccurrenceKey, PlaywrightSettingsKey,
};
#[doc(hidden)]
pub use runner::RunnerConfigFacts;
pub(crate) use runner::{collect_prepared_runner_facts, runner_config_facts};
pub(crate) use sql_verdicts::LOW_SQL_REWRITE;
pub use sql_verdicts::{SqlApplicationFacts, SqlFactContext};
#[doc(hidden)]
pub use stats::unproven_member_query_warning;
pub use stats::CheckFactStats;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod path_membership_tests;
#[cfg(test)]
pub(crate) mod tests;

pub use family_scope::applies as discovery_applies;
#[doc(hidden)]
pub use file::collect_file_facts_from_program_with_discovery as file_program_with_discovery;
#[doc(hidden)]
pub use file::collect_file_facts_with_request;
#[doc(hidden)]
pub use file::collect_with_postgres;

#[doc(hidden)]
pub use file::CheckFactVariant;
