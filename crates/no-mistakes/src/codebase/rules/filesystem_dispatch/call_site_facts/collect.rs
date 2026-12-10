use super::{AnalysisSession, Arc, CheckFactMap, CheckFactPlan, Path, PathBuf, SourceStore};
use crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_sources_and_session;

pub(super) fn collect(
    root: &Path,
    files: Vec<PathBuf>,
    plan: CheckFactPlan,
    sources: &Arc<SourceStore>,
    session: Option<&AnalysisSession>,
) -> CheckFactMap {
    let default_session;
    let session = if let Some(session) = session {
        session
    } else {
        default_session = AnalysisSession::new(crate::diagnostics::current());
        &default_session
    };
    crate::ast::with_request_parse_cache(|| {
        crate::ast::with_token_paths(Arc::clone(&plan.test_body_paths), || {
            sources.prepare_duplicate_body_suppressions(plan.test_body_paths.iter(), Some(session));
            collect_check_facts_with_graph_files_playwright_sources_and_session(
                session,
                root,
                (files, Vec::new()),
                plan,
                None,
                Arc::clone(sources),
            )
        })
    })
}
