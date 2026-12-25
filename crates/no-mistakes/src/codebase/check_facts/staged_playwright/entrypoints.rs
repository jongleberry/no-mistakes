use super::{CheckFactMap, CheckFactPlan, PlaywrightFactPlan};
use crate::codebase::ts_source::FileIdMap;
use std::path::{Path, PathBuf};

pub(crate) struct PrecollectedRouteFacts {
    pub(crate) ts: crate::codebase::ts_source::facts::TsFactMap,
    pub(crate) routes: std::collections::BTreeMap<
        PathBuf,
        Vec<crate::codebase::playwright_facts::integration::RouteOccurrence>,
    >,
}

pub(crate) fn collect_precollected_route_facts(
    session: &crate::codebase::analysis_session::AnalysisSession,
    root: &Path,
    file_scope: (Vec<PathBuf>, Vec<PathBuf>, bool),
    plan: CheckFactPlan,
    playwright: PlaywrightFactPlan,
    precollected: PrecollectedRouteFacts,
    sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
) -> CheckFactMap {
    let files = FileIdMap::with_inventory(std::sync::Arc::clone(sources.inventory()));
    collect_precollected_route_and_file_facts(
        session,
        root,
        file_scope,
        plan,
        playwright,
        precollected,
        files,
        sources,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn collect_precollected_route_and_file_facts(
    session: &crate::codebase::analysis_session::AnalysisSession,
    root: &Path,
    file_scope: (Vec<PathBuf>, Vec<PathBuf>, bool),
    plan: CheckFactPlan,
    playwright: PlaywrightFactPlan,
    precollected: PrecollectedRouteFacts,
    precollected_files: FileIdMap<super::super::CheckFileFacts>,
    sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
) -> CheckFactMap {
    super::collect_with_precollected_ts_sources_and_session(
        session.into(),
        root,
        file_scope,
        plan,
        playwright,
        super::super::SupplementalFactInput {
            facts: super::PrecollectedFacts {
                ts: precollected.ts,
                files: precollected_files,
                routes: precollected.routes,
            },
            call_sites: &[],
        },
        sources,
    )
}
