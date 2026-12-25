use super::super::{CheckFactMap, CheckFactPlan, PlaywrightFactPlan};
use crate::codebase::analysis_session::AnalysisSession;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn collect_check_facts_with_precollected_graph_facts_and_sources(
    root: &Path,
    graph_files: Vec<PathBuf>,
    mut plan: CheckFactPlan,
    playwright: PlaywrightFactPlan,
    (precollected_ts, precollected_routes, precollected_files): (
        crate::codebase::ts_source::facts::TsFactMap,
        std::collections::BTreeMap<
            PathBuf,
            Vec<crate::codebase::playwright_facts::integration::RouteOccurrence>,
        >,
        crate::codebase::ts_source::FileIdMap<super::super::super::CheckFileFacts>,
    ),
    sources: Arc<crate::codebase::ts_source::SourceStore>,
) -> CheckFactMap {
    if plan.graph_context.visible_files.is_none() {
        let mut visible_files = graph_files.clone();
        visible_files.extend(playwright.source_files().iter().cloned());
        plan.graph_context.set_visible_files(visible_files);
    }
    super::super::super::collect_precollected_route_and_file_facts(
        &AnalysisSession::disabled(),
        root,
        (Vec::new(), graph_files, true),
        plan,
        playwright,
        (
            super::super::super::PrecollectedRouteFacts {
                ts: precollected_ts,
                routes: precollected_routes,
            },
            precollected_files,
        ),
        sources,
    )
}

pub(crate) fn collect_wave_check_file_facts(
    root: &Path,
    files: &[PathBuf],
    plan: &CheckFactPlan,
    playwright: &PlaywrightFactPlan,
    sources: &crate::codebase::ts_source::SourceStore,
) -> crate::codebase::ts_source::FileIdMap<super::super::super::CheckFileFacts> {
    let session = AnalysisSession::disabled();
    super::super::collect_fact_map_with_sources(
        session.as_ref().into(),
        root,
        files,
        plan,
        Some(playwright),
        sources,
    )
}
