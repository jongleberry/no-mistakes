use super::{fact_collection, finite_set_plan, prepared, results, CheckResults};
use crate::check_discovery::{discover_check_file_views_from_snapshot, select_graph_files};
use crate::check_parallel::{run_domain_checks_with_catalogs, DomainCheckInputs};
use anyhow::Result;
use no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives;
use no_mistakes::codebase::rules::rule_selectors::RuleSelection;
use no_mistakes::diagnostics::{measure_if_enabled, TimingKind};
use no_mistakes::invocation::{check_timeout, set_timeout_phase};
use std::{path::PathBuf, sync::Arc};
mod baseline;
mod entry;
mod playwright;
mod setup;
pub(super) use entry::run_all_with_session_options;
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
        include_runner_config_deadlines,
    )?;
    let (config_path, config) = (prepared.config_path.clone(), &prepared.config);
    let setup_options = (
        include_runner_config_deadlines,
        options.connection_env.is_some(),
    );
    let mut check_plan = setup::build(&session, &root, &prepared, setup_options)?;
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
    let sources = prepared.visible_paths.source_store_for(&root);
    let baseline = baseline::load_baseline(&root, &prepared, &sources, write_mode)?;
    let mut disable_directives = PreparedDisableDirectives::prepare_with_deferred_duplicate_bodies(
        &root,
        config,
        &views.filesystem,
        &prepared.visible_paths.paths_for(&root),
        &sources,
        Some(&session),
        &prepared.test_body_selection.paths,
    )?;
    let needs_shared_facts = check_plan.fact_demand.needs_shared_facts();
    if finite_set_plan::no_analysis_requested(
        needs_shared_facts,
        check_plan.filesystem_rules_enabled,
        no_mistakes::playwright::rules::configured(config),
    ) && !crate::check_parallel::catalog_checks_requested(config, &options)
        && !config.audits_disable_directives()
        && disable_directives.is_empty()
    {
        fact_collection::release_extract_programs(&session);
        let mut results =
            baseline::empty_results(config, include_suppressed, options.include_sql_verdicts);
        results.runner_config_deadlines = runner_deadline_plan
            .as_ref()
            .map(|plan| plan.deadline_evidence(&Default::default()));
        baseline::finish_incomplete(&mut results, baseline)?;
        return Ok(results);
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
    let mut coverage = baseline::coverage(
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
            plan: check_plan.plan,
            playwright_fact_plan: check_plan.playwright_fact_plan,
            sources: Arc::clone(&sources),
        });
    disable_directives.complete_duplicate_body_audit(&sources, &session)?;
    if baseline.is_some() {
        facts.enable_baseline_evidence();
    }
    if options.include_sql_verdicts || no_mistakes::codebase::postgres::has_sql_advice(config) {
        facts.enable_sql_verdicts();
    }
    set_timeout_phase("check.analysis");
    check_timeout()?;
    let inputs = DomainCheckInputs {
        session: session.clone(),
        root: &root,
        config_path: &config_path,
        tsconfig_path: &tsconfig_path,
        react_enabled: check_plan.react_enabled,
        queues_enabled: check_plan.queues_enabled,
        integration_enabled: check_plan.integration_enabled,
        unique_exports_enabled: check_plan.unique_exports_enabled,
        filesystem_rules_enabled: check_plan.filesystem_rules_enabled,
        discovered_files: &fs_files,
        facts: &facts,
        prepared_playwright: prepared.playwright.as_ref(),
        prepared_react: &prepared.react,
        prepared_graph: check_plan.prepared_graph.as_ref(),
        dependency_graph: None,
        prepared_tsconfig: &prepared.tsconfig,
        prepared_tsconfig_catalog: &prepared.tsconfig_catalog,
        visible_paths: prepared.visible_paths.as_ref(),
        sources: Arc::clone(&sources),
        inferred_roots: &prepared.inferred_roots,
        config,
        codebase_config: &prepared.codebase_config,
        vitest_projects: prepared.vitest_projects.as_ref(),
        playwright_projects: prepared.playwright_projects.as_ref(),
        workflow_documents: prepared.workflow_documents.as_deref(),
        tsconfig_gate_project_inputs: prepared.tsconfig_gate_project_inputs.as_ref(),
        defer_suppression: include_suppressed
            || config.audits_disable_directives()
            || baseline.is_some(),
    };
    let domain_checks = no_mistakes::perf_trace::trace("check.analysis", || {
        run_domain_checks_with_catalogs(inputs, &options)
    })?;
    check_timeout()?;
    let completed = results::retain_domain_checks(&session, domain_checks);
    let mut results = results::finalize_domain_checks(results::FinalizeInput {
        root: &root,
        facts: &facts,
        runner_config_deadlines: runner_deadline_plan
            .as_ref()
            .map(|plan| plan.deadline_evidence(&facts)),
        config,
        filesystem_files: &fs_files,
        disable_directives: &disable_directives,
        sources: &sources,
        filesystem_rules_enabled: check_plan.filesystem_rules_enabled,
        react_warning: None,
        discover_duration,
        facts_duration,
        completed,
        include_suppressed,
        unproven_member_query_sql: facts.unproven_member_query_sql(),
        sql_verdicts: facts.sql_verdicts(),
        include_sql_verdicts: options.include_sql_verdicts,
        session: session.as_ref(),
    })?;
    results.incomplete.extend(session.check_failures());
    coverage.set_runner_directory_covered(session.runner_bare_required_covered());
    results.finish_baseline(baseline, coverage)?;
    Ok(results)
}
