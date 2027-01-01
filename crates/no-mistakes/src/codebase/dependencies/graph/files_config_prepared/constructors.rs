impl PreparedGraphConfig {
    pub(crate) fn lang_frontend_config(
        &self,
    ) -> Option<crate::codebase::lang_frontends::LangFrontendConfig> {
        let config = lang_config_from_options(self.options.as_ref()?);
        (!config_is_empty(&config)).then_some(config)
    }

    /// Join TypeScript and JavaScript producers and workers whatever
    /// `projects.<name>.queues` selects (Kafka and other languages still follow
    /// `queues.enqueues` and `queues.workers`). For test planning only, where a
    /// missed test costs more than an extra one.
    #[doc(hidden)]
    pub fn with_all_queue_edges(mut self) -> Self {
        if let Some(options) = self.options.as_mut() {
            options.plan_project_queues = options.project_queues_configured;
            options.queue_file_scope = Default::default();
        }
        self
    }

    #[doc(hidden)]
    pub fn has_project_routes(&self) -> bool {
        self.options
            .as_ref()
            .is_some_and(|options| options.project_route_globset.is_some() || options.next_metadata_active)
    }

    /// True when configuration can expose TypeScript or JavaScript server
    /// routes to a native HTTP client.
    #[doc(hidden)]
    pub fn has_ts_route_targets(&self) -> bool {
        self.options.as_ref().is_some_and(|options| {
            options.project_route_globset.is_some()
                || options.next_metadata_active
                || (resolved_backend_pattern(options).is_some()
                    && resolved_backend_register_object(options).is_some())
                || !options.route.frontend_root.is_empty()
        })
    }

    /// True when configuration lets a Swift HTTP call resolve to a non-Swift
    /// route: configured project or backend routes, a Next.js frontend root,
    /// or another language's configured frontend. .NET routes depend on
    /// extracted facts and are decided separately.
    #[doc(hidden)]
    pub fn has_non_swift_route_targets_configured(&self) -> bool {
        self.has_ts_route_targets()
            || self
                .options
                .as_ref()
                .is_some_and(|options| !config_is_empty(&lang_config_from_options(options)))
    }

    /// Mirror of the graph's route-file eligibility: without configured
    /// project route globs every file may serve routes, with them only
    /// matching files do.
    #[doc(hidden)]
    pub fn route_file_may_serve(&self, root: &Path, path: &Path) -> bool {
        self.options
            .as_ref()
            .is_none_or(|options| route_file_allowed(root, path, options))
    }

    #[doc(hidden)]
    pub fn has_kafka_queues(&self) -> bool {
        self.options.as_ref().is_some_and(|options| {
            !options.queue_enqueues.is_empty() || !options.queue_workers.is_empty()
        })
    }
}

#[doc(hidden)]
pub fn prepare_graph_config_with_test_filter_and_shared_workspace(
    root: &Path,
    plan: GraphBuildPlan,
    codebase_config: &crate::codebase::config::Config,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    inputs: (
        crate::codebase::testing_analysis::test_filter::TestFileFilter,
        Option<std::sync::Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>>,
    ),
    partial: bool,
) -> anyhow::Result<PreparedGraphConfig> {
    let (test_filter, workspace) = inputs;
    prepare_graph_config_inner(
        root,
        plan,
        codebase_config,
        config,
        visible_paths,
        PreparedGraphOptions {
            test_filter: Some(test_filter),
            workspace,
            partial,
        },
    )
}

#[derive(Default)]
struct PreparedGraphOptions {
    test_filter: Option<crate::codebase::testing_analysis::test_filter::TestFileFilter>,
    workspace: Option<std::sync::Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>>,
    partial: bool,
}

#[doc(hidden)]
pub fn prepare_graph_config(
    root: &Path,
    plan: GraphBuildPlan,
    codebase_config: &crate::codebase::config::Config,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
) -> anyhow::Result<PreparedGraphConfig> {
    prepare_graph_config_inner(
        root,
        plan,
        codebase_config,
        config,
        visible_paths,
        PreparedGraphOptions::default(),
    )
}

#[doc(hidden)]
pub fn prepare_graph_config_with_test_filter(
    root: &Path,
    plan: GraphBuildPlan,
    codebase_config: &crate::codebase::config::Config,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    test_filter: crate::codebase::testing_analysis::test_filter::TestFileFilter,
) -> anyhow::Result<PreparedGraphConfig> {
    prepare_graph_config_inner(
        root,
        plan,
        codebase_config,
        config,
        visible_paths,
        PreparedGraphOptions {
            test_filter: Some(test_filter),
            ..Default::default()
        },
    )
}
pub(crate) fn prepare_graph_config_with_test_filter_and_workspace(
    root: &Path,
    plan: GraphBuildPlan,
    codebase_config: &crate::codebase::config::Config,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    test_filter: crate::codebase::testing_analysis::test_filter::TestFileFilter,
    workspace: std::sync::Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
) -> anyhow::Result<PreparedGraphConfig> {
    prepare_graph_config_inner(
        root,
        plan,
        codebase_config,
        config,
        visible_paths,
        PreparedGraphOptions {
            test_filter: Some(test_filter),
            workspace: Some(workspace),
            partial: false,
        },
    )
}

#[doc(hidden)]
pub fn prepare_graph_config_with_test_filter_partial(
    root: &Path,
    plan: GraphBuildPlan,
    codebase_config: &crate::codebase::config::Config,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    test_filter: crate::codebase::testing_analysis::test_filter::TestFileFilter,
) -> anyhow::Result<PreparedGraphConfig> {
    prepare_graph_config_inner(
        root,
        plan,
        codebase_config,
        config,
        visible_paths,
        PreparedGraphOptions {
            test_filter: Some(test_filter),
            partial: true,
            ..Default::default()
        },
    )
}
