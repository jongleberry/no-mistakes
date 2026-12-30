use super::{
    GraphBuildPlan, NoMistakesConfig, Path, PathBuf, PlanArgs, PreparedTestPlanInputs, Result,
    TestFramework, TsConfig,
};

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
        .map_or_else(
            GraphBuildPlan::test_impact,
            super::helpers::framework_graph_plan,
        )
        .with_symbols(args.framework.is_none() && args.include_symbols);
    graph_plan.injected_require = true;
    if args.framework == Some(TestFramework::Vitest) && !args.direct_test_owner {
        graph_plan.barrel_reexport_selectors = true;
        graph_plan.vitest_barrel_runtime = true;
    }
    if args.framework.is_none() && !config.tests.rust.packages.is_empty() {
        graph_plan.rust_test_facts = true;
        graph_plan.rust_test_plan = true;
    }
    if no_mistakes::playwright::integration_routes::configured(config) {
        match args.framework {
            Some(TestFramework::Vitest) => graph_plan.playwright_integration_routes = true,
            None => graph_plan.playwright_routes = true,
            _ => {}
        }
    }
    graph_plan
}

impl PreparedTestPlanInputs {
    /// A shared request has no single framework, even when it runs Cargo discovery.
    pub(crate) fn include_cargo_plan(&mut self) {
        self.graph_plan
            .include(super::helpers::framework_graph_plan(TestFramework::Cargo));
    }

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
        let graph_plan = self.graph_plan;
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

// The ordinary inventory prunes fixtures. Let Cargo check workspace membership
// for Rust inputs there while keeping explicit skips and nested exclusions.
pub(super) fn include_cargo_fixtures(
    root: &Path,
    config: &NoMistakesConfig,
    visible: &[PathBuf],
    files: &mut Vec<PathBuf>,
) {
    use no_mistakes::codebase::ts_source::{
        discover_files_from_visible, is_under_configured_skip_directories,
    };
    let fixtures = crate::config::resolve(root, Path::new("fixtures"));
    let inputs: Vec<_> = visible
        .iter()
        .filter(|path| {
            path.starts_with(&fixtures)
                && (path.ends_with("Cargo.toml") || path.extension().is_some_and(|ext| ext == "rs"))
                && !is_under_configured_skip_directories(
                    root,
                    path,
                    &config.filesystem.skip_directories,
                )
        })
        .cloned()
        .collect();
    files.extend(discover_files_from_visible(&fixtures, &[], &inputs));
}
