use super::PreparedTestPlanRequest;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::{
    build_output_imports_skipped_message, GraphFiles, OmittedBuildOutputProbe, TsFactLookup,
};
use crate::codebase::ts_source::facts::TsFactPlan;
use crate::tests::Warning;
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn discovery_lookup(request: &PreparedTestPlanRequest) -> GraphFiles {
    if !request.seed_inventory.needs_import_closure {
        let mut files = super::closure_repo::build_final_graph_files(
            request,
            request.seed_inventory.seed_files.clone(),
        );
        configure(request, &mut files);
        return files;
    }
    let mut files = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        request.discovery_files.clone(),
        Vec::new(),
        &request.excluded_configs,
    );
    configure(request, &mut files);
    files
}

pub(super) fn configure(request: &PreparedTestPlanRequest, files: &mut GraphFiles) {
    files.set_deferred_skipped_candidates(
        &request.root,
        Arc::clone(&request.root_visible_paths),
        request.config.filesystem.skip_directories.clone(),
        request.config.filesystem.follow_build_output,
    );
}

pub(super) fn warning(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    discovery: &GraphFiles,
    included: &GraphFiles,
    facts: &dyn TsFactLookup,
) -> Option<Warning> {
    if !fact_plan.imports {
        return None;
    }
    let session = AnalysisSession::disabled();
    let count = discovery.count_omitted_build_output_imports(
        included.indexable().iter().map(PathBuf::as_path),
        &OmittedBuildOutputProbe {
            tsconfig: &request.tsconfig,
            tsconfig_catalog: Some(&request.tsconfig_catalog),
            workspace: request.prepared_graph_config.workspace(),
            import_resolution_cache: None,
            session: &session,
        },
        |path, visit| {
            if let Some(file) = facts.get_ts_facts(path) {
                visit(file);
            }
        },
    );
    (count > 0).then(|| Warning {
        r#type: "build-output-imports-skipped".into(),
        file: ".".into(),
        message: build_output_imports_skipped_message(count),
        line: None,
    })
}

impl PreparedTestPlanRequest {
    pub(crate) fn skipped_warning(&self) -> Option<&Warning> {
        self.graph.get()?.as_ref().ok()?.skipped_warning.as_ref()
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_tests.rs"]
mod tests;
