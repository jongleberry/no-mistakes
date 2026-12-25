use super::{TsFactContext, TsFactPlan};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::FunctionCall;
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

pub(crate) fn extract_function_calls_for_injected(
    session: &AnalysisSession,
    sources: &SourceStore,
    path: &Path,
) -> Vec<FunctionCall> {
    let context = TsFactContext {
        injected_require: true,
        ..TsFactContext::default()
    };
    let plan = TsFactPlan {
        function_calls: true,
        ..TsFactPlan::default()
    };
    super::collect::collect_file_facts_with_sources_and_session(
        session, path, plan, &context, sources, false,
    )
    .map(|facts| facts.function_calls.into_vec())
    .unwrap_or_default()
}
