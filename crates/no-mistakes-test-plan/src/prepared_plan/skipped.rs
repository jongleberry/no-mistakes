use super::PreparedTestPlanRequest;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::graph::{
    build_output_imports_skipped_message, GraphFiles, OmittedBuildOutputProbe, TsFactLookup,
};
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use no_mistakes_core::tests::Warning;
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn discovery_lookup(request: &PreparedTestPlanRequest) -> GraphFiles {
    if !request.seed_inventory.needs_import_closure {
        // Runner seeds are starting points, not ordinary import targets.
        // Keep the resolver's first pass identical to repository discovery.
        let mut ordinary = request.seed_inventory.seed_files.clone();
        if request.config.filesystem.follow_build_output {
            ordinary.retain(|path| {
                !no_mistakes_core::codebase::ts_source::build_output_source(&request.root, path)
            });
        }
        let mut files = super::closure_repo::build_final_graph_files(request, ordinary);
        configure(request, &mut files);
        return files;
    }
    let mut files = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        request.discovery_files.clone(),
        Vec::new(),
        &request.excluded_configs,
    );
    files.linked_inputs = request.linked_targets.inputs.clone();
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
    if request.graph_plan.emitted_outputs {
        files.set_emitted_outputs(&request.tsconfig_catalog);
    }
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
    pub fn skipped_warnings(&self) -> Vec<Warning> {
        if let Some(warning) = self
            .graph
            .get()
            .and_then(|graph| graph.as_ref().ok())
            .and_then(|graph| graph.skipped_warning.as_ref())
        {
            return vec![warning.clone()];
        }
        if self.config.filesystem.follow_build_output
            || !super::javascript_dependency_framework(self.args.framework)
        {
            return Vec::new();
        }
        use no_mistakes_core::codebase::ts_source::{
            build_output_candidates, relative_slash_path, BUILD_OUTPUT_SKIPPED,
        };
        build_output_candidates(
            &self.root,
            &self.changed_files,
            &self.config.filesystem.skip_directories,
        )
        .map(|path| Warning {
            r#type: "build-output-imports-skipped".into(),
            file: relative_slash_path(&self.root, path),
            message: BUILD_OUTPUT_SKIPPED.into(),
            line: None,
        })
        .collect()
    }
}

#[cfg(test)]
#[path = "skipped_tests.rs"]
mod tests;
