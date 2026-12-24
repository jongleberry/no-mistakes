use crate::check_tasks::{run_react_check_with_session, CheckTask};
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::import_lookup::{file_list, ImportInputs};
use no_mistakes::react_traits;

pub(super) struct Inputs<'a> {
    pub(super) session: &'a no_mistakes::codebase::analysis_session::AnalysisSession,
    pub(super) root: &'a std::path::Path,
    pub(super) enabled: bool,
    pub(super) facts: &'a CheckFactMap,
    pub(super) prepared: &'a react_traits::PreparedReactCheck,
    pub(super) sources: &'a no_mistakes::codebase::ts_source::SourceStore,
    pub(super) defer_suppression: bool,
    pub(super) catalog: &'a no_mistakes::codebase::ts_resolver::TsConfigCatalog,
    pub(super) visible_paths: &'a no_mistakes::codebase::ts_source::VisiblePathSnapshot,
}

pub(super) fn run(inputs: Inputs<'_>) -> anyhow::Result<CheckTask<Vec<react_traits::Violation>>> {
    let Inputs {
        session,
        root,
        enabled,
        facts,
        prepared,
        sources,
        defer_suppression,
        catalog,
        visible_paths,
    } = inputs;
    // A check that does not run needs no file list.
    let files = match enabled {
        true => file_list(&visible_paths.paths_for(root)),
        false => file_list(&[]),
    };
    run_react_check_with_session(
        root,
        enabled,
        facts,
        prepared,
        sources,
        defer_suppression,
        &ImportInputs {
            catalog,
            files: &files,
            workspace: &session.workspace(root),
            session,
        },
    )
}
