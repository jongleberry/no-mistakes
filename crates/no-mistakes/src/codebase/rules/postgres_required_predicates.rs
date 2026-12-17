use super::path_filter::GlobMatcher;
use crate::codebase::postgres::PostgresSchemaOptions;
use crate::config::v2::NoMistakesConfig;
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod scan;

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
    partition_audit: Option<super::allow_audit::AllowAudit>,
    allow_audit: Option<super::allow_audit::AllowAudit>,
    partition_selectors: Vec<String>,
    allow_selectors: Vec<String>,
    application_unfiltered: bool,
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
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| {
            let opts: Options = rule.try_rule_options()?;
            let mut compiled = compile_options(&opts)?;
            compiled.partition_audit = Some(super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "partitionKeyExemptions",
                opts.partition_key_exemptions.len(),
            ));
            compiled.allow_audit = Some(super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allow",
                opts.allow.len(),
            ));
            compiled.partition_selectors = opts
                .partition_key_exemptions
                .iter()
                .map(|entry| entry.table.clone())
                .collect();
            compiled.allow_selectors = opts
                .allow
                .iter()
                .map(|entry| entry.object.clone())
                .collect();
            compiled.application_unfiltered = rule.include.is_empty()
                && rule.exclude.is_empty()
                && rule.projects.is_empty();
            Ok(compiled)
        },
        |compiled, rel| compiled.includes(rel),
        |root, compiled, files, sources, facts| {
            scan::scan(root, compiled, files, sources, Some(facts))
        },
    )
}

pub(in crate::codebase::rules) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    crate::codebase::postgres::compile_sql_include(&opts.sql_include)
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
        partition_audit: None,
        allow_audit: None,
        partition_selectors: Vec::new(),
        allow_selectors: Vec::new(),
        application_unfiltered: true,
        schema: PostgresSchemaOptions {
            sql_include: crate::codebase::postgres::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod columns_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod options_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod scoped_tagged_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tagged_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod trusted_tag_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod deferred_tests;
