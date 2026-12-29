pub mod api;
mod budgets;
mod cli;
mod safety;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::DynamodbRules;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_dynamodb_engine::budgets::model::DynamodbAccessBudgetsOptions;
use no_mistakes_dynamodb_engine::evaluate::DynamodbAccessSafetyOptions;
use no_mistakes_dynamodb_engine::ts::{extract_ts_program_facts_with_bindings, PreparedDynamoFile};
use oxc_ast::ast::Program;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) static RULES: DynamodbRules = DynamodbRules {
    validate_safety_options,
    validate_budgets_options,
    budgets_explicit_inputs,
    required_scans: safety::required_scans,
    extract_ts_program,
    safety_check_with_files: safety::check_with_files,
    safety_diagnostics_prepared: safety::diagnostics_prepared,
    budgets_check_with_files: budgets::check_with_files,
    budgets_diagnostics_prepared: budgets::diagnostics_prepared,
    run_cli: cli::run,
};

fn validate_safety_options(rule: &RuleDef) -> Result<()> {
    let options: DynamodbAccessSafetyOptions = rule.strict_rule_options()?;
    options.validate()
}

fn validate_budgets_options(rule: &RuleDef) -> Result<()> {
    let options: DynamodbAccessBudgetsOptions = rule.strict_rule_options()?;
    options.validate()
}

fn budgets_explicit_inputs(root: &Path, rule: &RuleDef) -> Result<Vec<PathBuf>> {
    let options: DynamodbAccessBudgetsOptions = rule.try_rule_options()?;
    Ok(options
        .metrics_paths
        .iter()
        .map(|path| no_mistakes_core::config::resolve(root, Path::new(path)))
        .collect())
}

fn extract_ts_program(
    rel: &str,
    program: &Program<'_>,
    source: &str,
    wrapper_sets: &[Vec<String>],
    bindings: Arc<no_mistakes_core::fx::FxHashMap<u32, u32>>,
) -> Box<dyn std::any::Any + Send + Sync> {
    let prepared: Vec<(Vec<String>, PreparedDynamoFile)> = wrapper_sets
        .iter()
        .map(|wrappers| {
            (
                wrappers.clone(),
                extract_ts_program_facts_with_bindings(
                    rel,
                    program,
                    source,
                    wrappers,
                    Arc::clone(&bindings),
                ),
            )
        })
        .collect();
    Box::new(prepared)
}
