use anyhow::{Context, Result};
use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;
use std::sync::Arc;

mod catalog;
pub(crate) use catalog::candidate_roots;
pub mod consumers;
mod independent;
mod parallel;
mod test_bodies;
#[doc(hidden)]
pub use test_bodies::prepare_test_body_selection;

pub struct PreparedCheckInputs {
    pub visible_paths: Arc<VisiblePathSnapshot>,
    pub test_body_selection:
        Arc<no_mistakes::codebase::rules::test_no_duplicate_bodies::TestBodySelection>,
    pub inferred_roots: no_mistakes::codebase::config::InferredRoots,
    pub config: NoMistakesConfig,
    pub config_path: Option<std::path::PathBuf>,
    pub codebase_config: no_mistakes::codebase::config::Config,
    pub workspace: Option<Arc<no_mistakes::codebase::workspaces::IndexedWorkspaceMap>>,
    pub playwright: Option<no_mistakes::playwright::rules::PreparedPlaywrightRules>,
    pub playwright_failure: Option<String>,
    pub react: no_mistakes::react_traits::PreparedReactCheck,
    pub tsconfig: no_mistakes::codebase::ts_resolver::TsConfig,
    pub tsconfig_catalog: Arc<no_mistakes::codebase::ts_resolver::TsConfigCatalog>,
    pub vitest_projects: Option<no_mistakes::codebase::rules::PreparedVitestProjectCatalog>,
    pub playwright_projects: Option<no_mistakes::codebase::rules::PreparedPlaywrightProjectCatalog>,
    pub workflow_documents:
        Option<Arc<no_mistakes::codebase::ci_workflows::PreparedWorkflowTopologyInputs>>,
    pub tsconfig_gate_project_inputs:
        Option<no_mistakes::codebase::rules::tsconfig_gate_coverage::ProjectSourceInputs>,
}

pub fn prepare_from_shared(
    root: &Path,
    config_path: Option<&Path>,
    tsconfig_path: Option<&Path>,
    visible_paths: Arc<VisiblePathSnapshot>,
    mut config: NoMistakesConfig,
    tsconfig: no_mistakes::codebase::ts_resolver::TsConfig,
    workspace: SharedWorkspace,
) -> Result<PreparedCheckInputs> {
    let root_paths = visible_paths.paths_for(root);
    let sources = visible_paths.source_store_for(root);
    no_mistakes::codebase::rules::analysis_policy::prepare_rule_analysis(
        root,
        &mut config,
        &root_paths,
        &sources,
    )?;
    no_mistakes::codebase::rules::prepare_runner_projects(
        root,
        &mut config,
        &root_paths,
        &sources,
        &tsconfig,
    );
    if config.baseline_ratchet.is_some() {
        config.delegate_sql_gaps_to_baseline()?;
    }
    if config.rule_configured(no_mistakes::codebase::rules::REQUIRE_STORYBOOK_STORIES) {
        no_mistakes::codebase::rules::require_storybook_stories::authorize_configured_sources(
            root, &config, &sources,
        );
    }
    let observer = no_mistakes::diagnostics::current();
    // Branches must stay AST-free: REQUEST_PARSE_CACHES, runner REQUEST_CACHES, and the SPANS stacks are not propagated.
    let (
        tsconfig_catalog,
        (inferred_roots, codebase_config, react, workflow_documents, tsconfig_gate_project_inputs),
    ) = no_mistakes::diagnostics::measure_if_enabled(
        "check.prepare",
        no_mistakes::diagnostics::TimingKind::Serial,
        || {
            rayon::join(
                || {
                    parallel::branch(observer.clone(), "check.prepare.catalog", || {
                        catalog::prepare(
                            root,
                            tsconfig_path,
                            &tsconfig,
                            &config,
                            root_paths.as_ref(),
                            &sources,
                            &workspace,
                        )
                    })
                },
                || {
                    parallel::branch(observer.clone(), "check.prepare.independent", || {
                        independent::prepare(
                            root,
                            config_path,
                            root_paths.as_ref(),
                            &config,
                            visible_paths.as_ref(),
                            &sources,
                            &workspace,
                        )
                    })
                },
            )
        },
    )
    .0;
    let test_body_selection = match workspace.test_body_selection {
        Some(selection) => selection,
        None => prepare_test_body_selection(root, &config, &visible_paths)?,
    };
    let (playwright, playwright_failure, vitest_projects, playwright_projects) =
        no_mistakes::ast::with_token_paths(Arc::clone(&test_body_selection.paths), || {
            let playwright =
                no_mistakes::playwright::rules::configured(&config)
                    .then(|| {
                        no_mistakes::playwright::rules::prepare_from_snapshot_with_catalog_partial(
                            root,
                            config_path,
                            &config,
                            Arc::clone(&visible_paths),
                            Arc::new(tsconfig.clone()),
                            Arc::clone(&tsconfig_catalog),
                            Arc::clone(workspace.map.as_ref().expect(
                                "configured Playwright rules require a workspace projection",
                            )),
                        )
                        .context("failed to prepare Playwright shared facts")
                    })
                    .transpose();
            let (playwright, playwright_failure) = match playwright {
                Ok(value) => (value.flatten(), None),
                Err(error) => (None, Some(format!("{error:#}"))),
            };
            if let Some(playwright) = &playwright {
                config
                    .analysis_warnings
                    .extend(playwright.warnings().iter().cloned());
            }
            let (vitest_from_calls, playwright_projects) =
                no_mistakes::codebase::rules::forbidden_calls::prepare_root_catalogs(
                    root,
                    &config,
                    visible_paths.as_ref(),
                    &tsconfig_catalog,
                );
            if let Some(projects) = &playwright_projects {
                for warning in projects.matcher_warnings() {
                    if !config.analysis_warnings.contains(warning) {
                        config.analysis_warnings.push(warning.clone());
                    }
                }
            }
            let vitest_projects = vitest_from_calls.or_else(|| {
                (config.rule_configured(no_mistakes::codebase::rules::VITEST_PROJECT_MAPPING)
                    || config
                        .rule_configured(no_mistakes::codebase::rules::VITEST_CI_PATH_COVERAGE))
                .then(|| {
                    no_mistakes::codebase::rules::prepare_vitest_project_catalog(
                        root,
                        &config,
                        visible_paths.as_ref(),
                        &tsconfig_catalog,
                    )
                })
            });
            (
                playwright,
                playwright_failure,
                vitest_projects,
                playwright_projects,
            )
        });
    Ok(PreparedCheckInputs {
        visible_paths,
        test_body_selection,
        inferred_roots,
        config,
        config_path: config_path.map(Path::to_path_buf),
        codebase_config,
        workspace: workspace.map,
        playwright,
        playwright_failure,
        react,
        tsconfig,
        tsconfig_catalog,
        vitest_projects,
        playwright_projects,
        workflow_documents,
        tsconfig_gate_project_inputs,
    })
}

pub mod failures;

include!("prepared/workspace.rs");

include!("prepared/session_entry.rs");
