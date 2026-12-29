use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod bodies;
mod column_bound_advice;
use no_mistakes_postgres_rules::bounded_statements::declared;
mod redundant_allow;
mod replay;
mod scan;

pub(crate) use replay::replay_probe;

pub(crate) use bodies::body_advice_requested;
use no_mistakes_postgres_rules::bounded_statements::{
    column_bounds, complete_sets, evaluate, view_bounds,
};

pub(crate) use no_mistakes_postgres_rules::bounded_statements::CompiledOptions;
pub use no_mistakes_postgres_rules::bounded_statements::RULE_ID;
pub(crate) use no_mistakes_postgres_rules::bounded_statements::{
    compile_options, RuleOptions as Options,
};

pub(crate) fn application_advice_requested(
    options: &no_mistakes_core::config::v2::schema::RuleOptions,
) -> bool {
    body_advice_requested(options)
        || options
            .get("reportUnverifiedColumnBounds")
            .and_then(|value| value.as_bool())
            == Some(true)
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_sql_rule_with_glob_filters(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        compile_options,
        |opts: &Options| (&opts.include, &opts.exclude),
        |root, compiled, files, sources, facts, rule| {
            let anchor =
                no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor::resolve(
                    root,
                    config,
                    Some(sources),
                    rule,
                );
            scan::scan(root, compiled, files, sources, Some(facts), &anchor)
        },
    )
}

#[cfg(test)]
mod benchmark_tests;
#[cfg(test)]
mod catalog_scalar_tests;
#[cfg(test)]
mod tests;

/// Unstable adapter for the prepared evaluator's Criterion harness.
pub(crate) fn benchmark_offenders(
    facts: &no_mistakes_core::codebase::postgres::SqlStatementFileFacts,
    catalog: &no_mistakes_core::codebase::postgres::SchemaCatalog,
) -> usize {
    let views = view_bounds::ViewBounds::default();
    facts
        .bounds
        .iter()
        .map(|fact| evaluate::offenders_with_views(fact, catalog, &views).len())
        .sum()
}
