use super::*;

pub(super) fn resolve_plan_tsconfig(
    args: &PlanArgs,
    root: &Path,
    root_visible_paths: &[PathBuf],
) -> Result<TsConfig> {
    no_mistakes::codebase::ts_resolver::resolve_tsconfig_from_visible(
        args.tsconfig.as_deref(),
        root,
        root_visible_paths,
    )
    .or_else(|error| {
        if args.tsconfig.is_some() {
            Err(error)
        } else {
            Ok(TsConfig {
                dir: root.to_path_buf(),
                paths: Vec::new(),
                paths_dir: root.to_path_buf(),
                base_url: None,
            })
        }
    })
}

pub(super) fn plan_graph_build_plan(args: &PlanArgs, config: &NoMistakesConfig) -> GraphBuildPlan {
    // Only generic plans opt into the full symbol graph.
    let mut graph_plan = args
        .framework
        .map_or_else(GraphBuildPlan::all, super::helpers::framework_graph_plan)
        .with_symbols(args.framework.is_none() && args.include_symbols);
    if args.framework == Some(TestFramework::Vitest) && !args.direct_test_owner {
        graph_plan.barrel_reexport_selectors = true;
        graph_plan.vitest_barrel_runtime = true;
    }
    if args.framework.is_none() && !config.tests.rust.packages.is_empty() {
        graph_plan.rust_test_facts = true;
        graph_plan.rust_test_plan = true;
    }
    if no_mistakes::playwright::integration_routes::configured(config)
        && matches!(args.framework, None | Some(TestFramework::Vitest))
    {
        graph_plan.playwright_routes = true;
    }
    graph_plan
}

impl PreparedTestPlanInputs {
    /// Runs the input checks `finish` performs (explicit `--tsconfig`, graph
    /// and Playwright config) without discovery, so a run that never needs the
    /// graph still fails early on invalid input.
    pub(crate) fn validate_inputs(&self) -> Result<()> {
        let Self {
            args,
            root,
            config,
            visible_paths,
            root_visible_paths,
            ..
        } = self;
        let tsconfig = resolve_plan_tsconfig(args, root, root_visible_paths)?;
        let graph_plan = plan_graph_build_plan(args, config);
        let codebase_config = no_mistakes::codebase::config::config_from_loaded_v2(
            root,
            args.config.as_deref(),
            config,
        );
        let graph_config =
            no_mistakes::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
                root,
                graph_plan,
                &codebase_config,
                config,
                visible_paths,
                no_mistakes::codebase::test_filter::TestFileFilter::fallback_only(),
            )?;
        if no_mistakes::playwright::integration_routes::configured(config) {
            graph_config.playwright_fact_plan(root, &tsconfig, visible_paths)?;
        }
        Ok(())
    }
}
