use super::*;

impl SharedTraversalContext {
    pub(crate) fn prepare(
        root: PathBuf,
        tsconfig_path: Option<&Path>,
        config_path: Option<&Path>,
        build_plan: graph::GraphBuildPlan,
    ) -> Result<Self> {
        Self::prepare_with_framework_plan(
            root,
            tsconfig_path,
            config_path,
            build_plan,
            crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(build_plan),
        )
    }

    pub(crate) fn prepare_with_session(
        root: PathBuf,
        tsconfig_path: Option<&Path>,
        config_path: Option<&Path>,
        build_plan: graph::GraphBuildPlan,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        let framework_plan =
            crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(build_plan);
        Self::prepare_with_session_and_framework_plan(
            root,
            tsconfig_path,
            config_path,
            build_plan,
            session,
            framework_plan,
            TraversalGraphOptions {
                needs_reverse_graph: false,
                covering_ownership: false,
            },
        )
    }

    pub(crate) fn prepare_covering_with_session(
        root: PathBuf,
        tsconfig_path: Option<&Path>,
        config_path: Option<&Path>,
        build_plan: graph::GraphBuildPlan,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        let framework_plan =
            crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(build_plan);
        Self::prepare_with_session_and_framework_plan(
            root,
            tsconfig_path,
            config_path,
            build_plan,
            session,
            framework_plan,
            TraversalGraphOptions {
                needs_reverse_graph: true,
                covering_ownership: true,
            },
        )
    }
}
