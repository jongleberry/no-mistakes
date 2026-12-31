use crate::codebase::dependencies::graph::{
    graph_config_options, graph_plan_needs_config, merge_import_target_for_kind,
    ts_fact_context_from_options, DepGraph, GraphBuildPlan, GraphConfigOptions, GraphFiles,
    ImportKind, ImportTargetMap, ImportTargetRecord, Path, Result, TsConfig, TsFactContext,
    TsFactLookup,
};
use std::path::PathBuf;

pub use crate::codebase::dependencies::graph::{from_raw_maps, from_typed_maps};

pub fn merge_import_target(
    map: &mut ImportTargetMap,
    importer: &Path,
    specifier: impl Into<String>,
    next: impl Into<ImportTargetRecord>,
) {
    merge_import_target_for_kind(
        map,
        std::sync::Arc::from(importer),
        std::sync::Arc::from(specifier.into()),
        ImportKind::Static,
        next,
        true,
    );
}

impl DepGraph {
    pub fn build_with_plan_file_list_config_and_check_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        files: Vec<PathBuf>,
        config_path: Option<&Path>,
        facts: &crate::codebase::check_facts::CheckFactMap,
    ) -> Result<Self> {
        let graph_files = GraphFiles::from_files(files);
        Self::build_with_plan_files_config_and_facts(
            root,
            tsconfig,
            plan,
            &graph_files,
            config_path,
            Some(facts as &dyn TsFactLookup),
        )
    }

    pub fn build_with_plan_file_list_and_check_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        files: Vec<PathBuf>,
        facts: &crate::codebase::check_facts::CheckFactMap,
    ) -> Result<Self> {
        Self::build_with_plan_file_list_config_and_check_facts(
            root, tsconfig, plan, files, None, facts,
        )
    }

    pub fn build_with_plan_files_and_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        graph_files: &GraphFiles,
        facts: Option<&dyn TsFactLookup>,
    ) -> Result<Self> {
        Self::build_with_plan_files_config_and_facts(root, tsconfig, plan, graph_files, None, facts)
    }
}

pub fn ts_fact_context_for_plan(root: &Path, plan: GraphBuildPlan) -> TsFactContext {
    let options = graph_config_options_for_plan(root, plan);
    ts_fact_context_from_options(root, plan, options.as_ref())
}

include!("config_plan.rs");
