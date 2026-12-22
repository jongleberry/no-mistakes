use super::path_filter::GlobMatcher;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{EmbeddedSqlOptions, PostgresSchemaOptions};
use crate::codebase::ts_source::{discover_files, relative_slash_path};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::no_generated_column_writes as evaluator;
use no_mistakes_postgres_rules::no_generated_column_writes::Policy;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
mod scan;
pub use no_mistakes_postgres_rules::no_generated_column_writes::RULE_ID;
const DEFAULT_DML_EXTENSIONS: &[&str] = &["ts", "mts", "tsx", "js", "sql"];

pub(crate) use evaluator::Options;

pub(in crate::codebase::rules) struct CompiledOptions {
    include: GlobMatcher,
    schema: PostgresSchemaOptions,
    schema_catalog_path: String,
    embedded: EmbeddedSqlOptions,
    allow_rust: bool,
    policy: Policy,
    fail_unanalyzable: bool,
    advise_unanalyzable: bool,
    delegate_sql_gaps: bool,
}

impl CompiledOptions {
    fn includes_dml(&self, root: &Path, path: &Path) -> bool {
        let rel = relative_slash_path(root, path);
        if self.include.is_empty() {
            is_default_dml_path(path)
                || (self.allow_rust
                    && crate::codebase::postgres::prepared::rust_sql::supports(
                        path,
                        &self.embedded,
                    ))
        } else {
            self.include.is_match(&rel)
        }
    }
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let all: Result<Vec<super::PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| -> Result<super::PostgresFindings> {
            let mut compiled = compile_options(&rule.try_rule_options()?)?;
            compiled.allow_rust =
                config.requested_rule_analysis(rule)?.effort != crate::config::v2::Effort::Low;
            compiled.delegate_sql_gaps = rule.delegate_sql_gaps;
            let view = facts.for_sql_application(index, rule.name.as_deref());
            let anchor =
                super::config_diagnostic::ConfigAnchor::resolve(root, config, Some(sources), rule);
            scan::scan(
                root,
                &compiled,
                &super::selected_rule_files(root, config, rule, all_files)?,
                sources,
                view.as_ref()
                    .map_or(facts as &dyn SqlFactContext, |view| view),
                &anchor,
            )
        })
        .collect();
    let findings: super::PostgresFindings = all?.into_iter().flatten().collect();
    Ok(findings.finish())
}

pub(in crate::codebase::rules) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
    let policy = evaluator::compile_options(opts)?;
    Ok(CompiledOptions {
        include,
        schema_catalog_path: policy.schema_catalog_path,
        schema: policy.schema,
        embedded: policy.embedded,
        allow_rust: false,
        policy: policy.policy,
        fail_unanalyzable: policy.fail_unanalyzable,
        advise_unanalyzable: policy.advise_unanalyzable,
        delegate_sql_gaps: false,
    })
}

fn is_default_dml_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| DEFAULT_DML_EXTENSIONS.contains(&extension))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod followups_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod prepared_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod trigger_tests;
