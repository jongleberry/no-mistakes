use super::application::application_diagnostics;
use super::shared::{
    application_scope, report_dotnet_diagnostics, union_allowed_set, ApplicationScope,
};
use super::{Options, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan_with_config, DepGraph, GraphBuildPlan, GraphFiles,
};
use no_mistakes_core::codebase::ts_resolver::TsConfig;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

/// Same as [`super::check`], but resolves the `DepGraph`'s
/// `GraphConfigOptions` from an explicit `--config` path instead of always
/// falling back to default discovery.
pub fn check_with_config(
    root: &Path,
    config: &NoMistakesConfig,
    config_path: Option<&Path>,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let root = root.as_path();
    let graph_files = GraphFiles::discover(root);
    let tsconfig = no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible(
        tsconfig_path,
        root,
        graph_files.all(),
    );
    let tsconfig = tsconfig?;
    check_with_config_tsconfig_and_files(root, config, config_path, &tsconfig, &graph_files)
}

fn check_with_config_tsconfig_and_files(
    root: &Path,
    config: &NoMistakesConfig,
    config_path: Option<&Path>,
    tsconfig: &TsConfig,
    graph_files: &GraphFiles,
) -> Result<Vec<RuleFinding>> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(Vec::new());
    }
    let opts_list: Vec<Options> = applications
        .iter()
        .map(|rule| rule.try_rule_options())
        .collect::<Result<_>>()?;
    let union_allowed = union_allowed_set(&opts_list);
    let plan = GraphBuildPlan::from_allowed(union_allowed.as_ref()).without_jsdoc_imports();
    let (fact_plan, graph_context) =
        ts_fact_plan_and_context_for_plan_with_config(root, plan, config_path);
    let facts = collect_check_facts(
        root,
        graph_files.all().to_vec(),
        CheckFactPlan {
            graph: fact_plan,
            graph_context,
            ..Default::default()
        },
    );
    let graph = DepGraph::build_with_plan_files_config_and_facts(
        root,
        tsconfig,
        plan,
        graph_files,
        config_path,
        Some(&facts),
    )?;
    let mut findings = Vec::new();
    let mut dotnet_diagnostics = Vec::new();
    for (rule, opts) in applications.iter().zip(opts_list.iter()) {
        let (app, app_diags) = application_diagnostics(
            root,
            config,
            rule,
            opts,
            &graph,
            ApplicationScope {
                facts: Some(&facts),
                ..application_scope(None, None, None)
            },
        )?;
        findings.extend(app.findings);
        dotnet_diagnostics.extend(app_diags);
    }
    report_dotnet_diagnostics(root, dotnet_diagnostics, None)?;
    no_mistakes_rule_kernel::finding::sort_findings(&mut findings);
    Ok(findings)
}
