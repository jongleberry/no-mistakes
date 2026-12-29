use super::open_root;
use anyhow::{bail, Result};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_dynamodb_engine::budgets::model::{
    DynamoMetricsInput, DynamoScenarioBudget, DynamodbAccessBudgetsOptions, DynamodbBudgetsReport,
};
use no_mistakes_dynamodb_engine::budgets::{
    evaluate_metrics_report, sanitize::parse_sanitized_metrics,
};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamodbBudgetsApiOptions {
    pub root: Option<PathBuf>,
    pub metrics_paths: Vec<PathBuf>,
    pub metrics: Option<DynamoMetricsInput>,
    pub budget_config: Option<PathBuf>,
    pub budgets: Vec<DynamoScenarioBudget>,
    pub default_budget: Option<DynamoScenarioBudget>,
}

/// Evaluate sanitized runtime/synthetic DynamoDB metrics against configured cost and contention budgets.
pub fn budgets(options: &DynamodbBudgetsApiOptions) -> Result<DynamodbBudgetsReport> {
    no_mistakes_core::invocation::check_timeout()?;
    let (root, _session, sources) = open_root(options.root.as_deref())?;
    let mut eval_opts = match &options.budget_config {
        Some(cfg) => serde_yaml::from_str(
            &sources.read_source_path(&no_mistakes_core::config::resolve(&root, cfg))?,
        )?,
        None => DynamodbAccessBudgetsOptions::default(),
    };
    if !options.budgets.is_empty() {
        eval_opts.budgets = options.budgets.clone();
    }
    eval_opts.default_budget = options.default_budget.clone().or(eval_opts.default_budget);
    eval_opts.metrics = options.metrics.clone().or(eval_opts.metrics);
    let metric_paths = if options.metrics_paths.is_empty() {
        eval_opts.metrics_paths.iter().map(PathBuf::from).collect()
    } else {
        options.metrics_paths.clone()
    };
    if metric_paths.is_empty() && eval_opts.metrics.is_none() {
        bail!("dynamodb budgets requires --metrics / metricsPaths or inline metrics");
    }
    let mut inputs = Vec::with_capacity(metric_paths.len());
    for p in metric_paths {
        let resolved = no_mistakes_core::config::resolve(&root, &p);
        let raw = sources.read_source_path(&resolved)?;
        inputs.push((
            relative_slash_path(&root, &resolved),
            parse_sanitized_metrics(&resolved, &raw)?,
        ));
    }
    evaluate_metrics_report(&inputs, &eval_opts)
}
