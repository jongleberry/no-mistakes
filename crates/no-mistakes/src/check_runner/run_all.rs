use super::{fact_collection, finite_set_plan, prepared, results, CheckResults};
use crate::check_discovery::{discover_check_file_views_from_snapshot, select_graph_files};
use anyhow::Result;
use no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives;
use no_mistakes::codebase::rules::rule_selectors::RuleSelection;
use no_mistakes::diagnostics::{measure_if_enabled, TimingKind};
use no_mistakes::invocation::{check_timeout, set_timeout_phase};
use std::{path::PathBuf, sync::Arc};
mod baseline;
mod entry;
mod execute;
mod playwright;
mod setup;
pub(crate) use entry::run_all_with_session_options;
pub use entry::{run_all_with_evidence, run_all_with_options, run_all_with_sql_verdicts};
pub use entry::{write_baseline, write_baseline_allow_growth, AnalysisOptions};
fn run(
    session: &Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
    root: PathBuf,
    (config_path, tsconfig_path): (Option<PathBuf>, Option<PathBuf>),
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
    options: AnalysisOptions,
    (check_discovery_deadline, write_mode): (fn() -> Result<()>, baseline::BaselineWriteMode),
) -> Result<CheckResults> {
    let selection = RuleSelection::parse(&options.only, &options.skip)?;
    let session = session.scoped_checks();
    session.enable_partial_checks();
    set_timeout_phase("check.prepare");
    check_timeout()?;
    let root = root.canonicalize().unwrap_or(root);
    let prepared = prepared::prepare_with_session(
        &session,
        &root,
        config_path.as_deref(),
        tsconfig_path.as_deref(),
        options.effort,
        &selection,
        prepared::PrepareFlags {
            deadlines: include_runner_config_deadlines,
            allow_shrink_base: options.base.as_deref(),
        },
    )?;
    let (config_path, config) = (prepared.config_path.clone(), &prepared.config);
    let sources = prepared.visible_paths.source_store_for(&root);
    let baseline = baseline::load_baseline(&root, &prepared, &sources, write_mode)?;
    let mut check_plan = setup::build(
        &session,
        &root,
        &prepared,
        (
            include_runner_config_deadlines,
            options.connection_env.is_some(),
        ),
        baseline.as_ref(),
    )?;
    let runner_deadline_plan = include_runner_config_deadlines
        .then(|| check_plan.plan.integration_runner_configs.clone())
        .flatten();
    set_timeout_phase("check.discovery");
    check_discovery_deadline()?;
    let (views, discover_duration) = measure_if_enabled("discovery", TimingKind::Serial, || {
        discover_check_file_views_from_snapshot(
            &root,
            config,
            &config.filesystem.skip_directories,
            check_plan.unique_exports_enabled,
            prepared.visible_paths.as_ref(),
        )
    });
    let mut disable_directives = PreparedDisableDirectives::prepare_with_deferred_duplicate_bodies(
        &root,
        config,
        &views.filesystem,
        &prepared.visible_paths.paths_for(&root),
        &sources,
        Some(&session),
        &prepared.test_body_selection.paths,
    )?;
    if finite_set_plan::no_analysis_requested(
        check_plan.fact_demand.needs_shared_facts(),
        check_plan.filesystem_rules_enabled,
        no_mistakes::playwright::rules::configured(config),
    ) && !crate::check_parallel::catalog_checks_requested(config, &options)
        && !config.audits_disable_directives()
        && disable_directives.is_empty()
    {
        return baseline::finish_empty(
            &session,
            config,
            include_suppressed,
            options.include_sql_verdicts,
            runner_deadline_plan.as_ref(),
            baseline,
        );
    }
    check_plan.fact_demand.include_discovered_files(
        &root,
        config,
        &views.filesystem,
        &sources,
        Some(&session),
        &mut check_plan.plan,
    )?;
    let needs_shared_facts = check_plan.fact_demand.needs_shared_facts();
    let coverage = baseline::coverage(
        baseline.as_ref(),
        config,
        &check_plan.plan,
        &views.filesystem,
        &session,
        &disable_directives,
    )?;
    let (discovered, graph_files) = select_graph_files(
        views,
        needs_shared_facts,
        check_plan.graph_requires_full_file_universe,
        check_plan.playwright_fact_plan.is_some(),
        check_plan.dynamic_import_rules,
    );
    set_timeout_phase("check.parse");
    check_timeout()?;
    let plan = std::mem::take(&mut check_plan.plan);
    let playwright_fact_plan = check_plan.playwright_fact_plan.take();
    // Filesystem checks share the graph only when it is built before them.
    let needs_early_graph = !plan.legacy_ownerless_helper_paths.is_empty()
        || config.rule_configured(no_mistakes::codebase::rules::REACT_NO_NESTED_BUTTONS_AND_LINKS);
    let ((fs_files, mut facts), facts_duration) =
        fact_collection::collect(fact_collection::CollectInput {
            session: &session,
            root: &root,
            discovered,
            graph_files,
            needs_shared_facts,
            filesystem_rules_enabled: check_plan.filesystem_rules_enabled
                || config.audits_disable_directives(),
            fact_demand: &check_plan.fact_demand,
            plan,
            playwright_fact_plan,
            sources: Arc::clone(&sources),
        });
    disable_directives.complete_deferred_audit(&sources, &session)?;
    let graph_plan = check_plan.canonical_graph_plan;
    let prepared_graph = check_plan.prepared_graph.as_ref();
    if graph_plan.is_some_and(|p| p.rust_test_facts) && check_plan.filesystem_rules_enabled {
        no_mistakes::codebase::rules::test_no_live_repository_scan::prepare_rust_scans(
            &root, config, &fs_files, &sources,
        )?;
    }
    let dependency_graph = baseline::prepare_after_collect(
        &root,
        &prepared,
        (needs_early_graph, graph_plan, prepared_graph),
        (baseline.is_some(), options.include_sql_verdicts),
        &mut facts,
        session.clone(),
    );
    set_timeout_phase("check.analysis");
    check_timeout()?;
    let inputs = execute::ExecuteInputs {
        session: &session,
        root: &root,
        config_path: &config_path,
        tsconfig_path: &tsconfig_path,
        prepared: &prepared,
        check_plan: &check_plan,
        fs_files: &fs_files,
        dependency_graph: dependency_graph.clone(),
        sources: &sources,
        defer_suppression: include_suppressed
            || config.audits_disable_directives()
            || baseline.is_some(),
        options: &options,
    };
    let completed_checks = execute::run_domain_checks(&mut facts, baseline.is_none(), inputs)?;
    check_timeout()?;
    baseline::finalize(
        &root,
        completed_checks,
        baseline,
        coverage,
        baseline::FinalizeBaseline {
            config,
            facts: &facts,
            graph: dependency_graph.as_deref(),
            graph_plan,
            sources: &sources,
            session: &session,
            live_catalog: options.connection_env.is_some(),
            runner_deadline_plan: runner_deadline_plan.as_ref(),
            filesystem_files: &fs_files,
            disable_directives: &disable_directives,
            filesystem_rules_enabled: check_plan.filesystem_rules_enabled,
            discover_duration,
            facts_duration,
            include_suppressed,
            include_sql_verdicts: options.include_sql_verdicts,
        },
    )
}
