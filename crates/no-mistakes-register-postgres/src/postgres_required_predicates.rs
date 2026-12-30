use super::path_filter::GlobMatcher;
use anyhow::{Context, Result};
use no_mistakes_core::codebase::postgres::PostgresSchemaOptions;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod replay;
mod scan;

pub(crate) use replay::replay_probe;

pub(crate) use no_mistakes_postgres_rules::required_predicates::Options;
pub use no_mistakes_postgres_rules::required_predicates::RULE_ID;
use no_mistakes_postgres_rules::required_predicates::{
    compile_with_scope, CompiledOptions as Policy,
};

pub(crate) struct CompiledOptions {
    include: GlobMatcher,
    exclude: GlobMatcher,
    schema: PostgresSchemaOptions,
    policy: Policy,
}

impl CompiledOptions {
    fn includes(&self, rel: &str) -> bool {
        (self.include.is_empty() || self.include.is_match(rel))
            && (self.exclude.is_empty() || !self.exclude.is_match(rel))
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
            let mut compiled = compile_options(&rule.try_rule_options()?)?;
            let entries = super::config_diagnostic::config_entries(root, config, sources, rule);
            compiled.policy = compiled.policy.with_config_entries(entries);
            Ok(compiled)
        },
        |compiled, rel| compiled.includes(rel),
        |root, compiled, files, sources, facts| {
            scan::scan(root, compiled, files, sources, Some(facts))
        },
    )
}

pub(crate) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    no_mistakes_core::codebase::postgres::compile_sql_include(&opts.sql_include)
        .with_context(|| format!("{RULE_ID}: options.sqlInclude"))?;
    let ((include, exclude), policy) = compile_with_scope(opts, || {
        let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
        let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
        Ok((include, exclude))
    })?;
    Ok(CompiledOptions {
        include,
        exclude,
        policy,
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_core::codebase::postgres::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
    })
}

#[cfg(test)]
mod columns_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod scoped_tagged_tests;
#[cfg(test)]
mod tagged_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trusted_tag_tests;

#[cfg(test)]
mod deferred_tests;
