use crate::CheckFileFactsPostgresExt as _;
#[cfg(test)]
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
#[cfg(test)]
use no_mistakes_core::codebase::check_facts::{
    collect_file_facts_with_request, file_program_with_discovery, CheckFactPlan, CheckFactVariant,
    PlaywrightFactPlan,
};
#[cfg(test)]
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use std::sync::Arc;

#[doc(hidden)]
pub fn importer_evidence_summary(file: &CheckFileFacts) -> (bool, bool) {
    let postgres = file.postgres();
    (
        postgres.importer_evidence.is_some(),
        postgres.embedded_sql.is_empty(),
    )
}

#[cfg(test)]
pub(crate) fn collect_file_facts(
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
) -> Option<CheckFileFacts> {
    let session = AnalysisSession::disabled();
    let inventory = Arc::new(FileInventory::from_paths(&[path.to_path_buf()]));
    let sources = SourceStore::new(inventory);
    collect_file_facts_with_session_and_sources(
        &session, root, path, plan, playwright, &sources, false,
    )
}

#[cfg(test)]
pub(crate) fn collect_file_facts_with_session_and_sources(
    session: &AnalysisSession,
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
    sources: &SourceStore,
    retain_parse: bool,
) -> Option<CheckFileFacts> {
    collect_file_facts_with_request(
        session.into(),
        root,
        path,
        plan,
        playwright,
        sources,
        retain_parse,
    )
}

#[cfg(test)]
pub(crate) fn collect_file_facts_from_program(
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    owned_source: Option<Arc<str>>,
) -> CheckFileFacts {
    file_program_with_discovery(
        None,
        &CheckFactVariant {
            root,
            plan,
            playwright,
            collect_tests: true,
        },
        path,
        source,
        program,
        owned_source,
    )
}
