use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod bodies;
mod column_bound_advice;
use no_mistakes_postgres_rules::bounded_statements::declared;
mod scan;

pub(in crate::codebase) use bodies::{body_advice_requested, body_bounds_requested};
use no_mistakes_postgres_rules::bounded_statements::{
    column_bounds, complete_sets, evaluate, view_bounds,
};

pub(crate) use no_mistakes_postgres_rules::bounded_statements::CompiledOptions;
pub use no_mistakes_postgres_rules::bounded_statements::RULE_ID;
pub(in crate::codebase::rules) use no_mistakes_postgres_rules::bounded_statements::{
    compile_options, RuleOptions as Options,
};

pub(in crate::codebase) fn application_advice_requested(options: &serde_yaml::Value) -> bool {
    body_advice_requested(options)
        || options
            .get("reportUnverifiedColumnBounds")
            .and_then(serde_yaml::Value::as_bool)
            == Some(true)
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_sql_rule_with_glob_filters(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        compile_options,
        |opts: &Options| (&opts.include, &opts.exclude),
        |root, compiled, files, sources, facts, rule| {
            let anchor = crate::codebase::rules::config_diagnostic::ConfigAnchor::resolve(
                root,
                config,
                Some(sources),
                rule,
            );
            let audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allow",
                compiled.allow.entry_objects().count(),
            );
            scan::scan(
                root,
                compiled,
                files,
                sources,
                Some(facts),
                scan::ScanRuleContext {
                    anchor: &anchor,
                    rule,
                    audit: &audit,
                },
            )
        },
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod catalog_scalar_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

/// Unstable adapter for the prepared evaluator's Criterion harness.
#[cfg(feature = "test-instrumentation")]
pub(crate) fn benchmark_offenders(
    facts: &crate::codebase::postgres::SqlStatementFileFacts,
    catalog: &crate::codebase::postgres::SchemaCatalog,
) -> usize {
    let views = view_bounds::ViewBounds::default();
    facts
        .bounds
        .iter()
        .map(|fact| evaluate::offenders_with_views(fact, catalog, &views).len())
        .sum()
}
