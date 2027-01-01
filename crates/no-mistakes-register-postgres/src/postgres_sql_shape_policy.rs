use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod audit;
pub(crate) use no_mistakes_postgres_rules::sql_shape_policy::{
    catalog_shapes_configured, configure_embedded_profile, uses_schema_evidence, Options,
};
mod catalog_predicates;
mod lookup;
mod replay;
mod scan;

pub(crate) use replay::replay_probe;
mod union_per_item;

use no_mistakes_core::config::v2::schema::RuleDef;
pub use no_mistakes_postgres_rules::sql_shape_policy::RULE_ID;
use no_mistakes_postgres_rules::sql_shape_policy::{
    banned_shapes, functions, lookup_inserts, select_findings, statement_shapes, verdicts,
    BannedShapes, Evaluator, Policy, DISJOINT_TARGET_OR, UNION_ARM_PER_ITEM, UPDATED_AT_SWEEP,
    UPSERT_OVERWRITES_ALL, VACUOUS_NOT_NULL_OR,
};

pub(crate) fn requires_schema_catalog(rule: &RuleDef) -> Result<bool> {
    let options: Options = rule.try_rule_options()?;
    Ok(banned_shapes(&options.banned_shapes)?.uses_configured_catalog())
}

pub(crate) type CompiledOptions = Policy<audit::SweepAudit>;

trait EvaluatePolicy {
    fn evaluator(&self) -> Evaluator<'_>;
}

impl EvaluatePolicy for CompiledOptions {
    fn evaluator(&self) -> Evaluator<'_> {
        Evaluator {
            default_search_path: &self.default_search_path,
            shapes: &self.shapes,
            iteration: &self.iteration,
            usage: self.audit.as_ref().map(|a| &a.audit.usage),
            banned_functions: &self.banned_functions,
        }
    }
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| {
            let options: Options = rule.try_rule_options()?;
            let mut compiled = compile_options(&options)?;
            if rule.delegate_sql_gaps {
                compiled.fail_unanalyzable = false;
                compiled.advise_unanalyzable = false;
            }
            if compiled.shapes.keyset_only_sweep
                && !options
                    .shape_options
                    .keyset_only_sweep
                    .ignore_tables
                    .is_empty()
            {
                compiled.audit = Some(audit::SweepAudit::new(
                    root, config, rule, all_files, sources, &options, &compiled,
                )?);
            }
            Ok(compiled)
        },
        |compiled, rel| compiled.includes(rel),
        |root, compiled, files, sources, facts| {
            let mut findings = scan::scan(root, compiled, files, sources, facts)?;
            if let Some(audit) = &compiled.audit {
                findings.extend(audit.finish());
            }
            Ok(findings)
        },
    )
}

pub(crate) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    no_mistakes_postgres_rules::sql_shape_policy::compile_options(opts)
}

#[cfg(test)]
mod bounded_iteration_tests;
#[cfg(test)]
mod followup_tests;
#[cfg(test)]
mod fragment_suppression_tests;
#[cfg(test)]
mod function_projection_tests;
#[cfg(test)]
mod function_tests;
#[cfg(test)]
mod implicit_fetch_tests;
#[cfg(test)]
mod plain_return_identity_tests;
#[cfg(test)]
mod prepared_tests;
#[cfg(test)]
mod review_fix_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod table_sweep_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod updated_at_sweep_tests;
