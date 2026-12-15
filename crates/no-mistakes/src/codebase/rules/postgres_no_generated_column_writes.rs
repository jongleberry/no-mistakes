use super::path_filter::GlobMatcher;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{fail_unanalyzable_sql, EmbeddedSqlOptions, PostgresSchemaOptions};
use crate::codebase::ts_source::{discover_files, relative_slash_path};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::no_generated_column_writes::{ExtraGeneratedColumn, Policy};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};
mod scan;
pub use no_mistakes_postgres_rules::no_generated_column_writes::RULE_ID;
const DEFAULT_DML_EXTENSIONS: &[&str] = &["ts", "mts", "tsx", "js", "sql"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) sql_include: Vec<String>,
    pub(crate) schema_catalog_path: String,
    pub(crate) sql_include_locked: bool,
    pub(crate) include: Vec<String>,
    pub(crate) import_specifier: Option<String>,
    pub(crate) executor_names: Vec<String>,
    pub(crate) extra_executor_names: Option<Vec<String>>,
    pub(crate) exclude_executor_names: Vec<String>,
    pub(crate) executor_factory_names: Vec<String>,
    pub(crate) executor_type_names: Vec<String>,
    pub(crate) trusted_sql_tags: Vec<crate::codebase::postgres::TrustedSqlTag>,
    pub(crate) extra_generated_columns: Vec<ExtraGeneratedColumn>,
    pub(crate) trigger_maintained_columns: Vec<String>,
    pub(crate) unanalyzable_sql: String,
}

pub(in crate::codebase::rules) struct CompiledOptions {
    include: GlobMatcher,
    schema: PostgresSchemaOptions,
    schema_catalog_path: String,
    embedded: EmbeddedSqlOptions,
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
    Ok(CompiledOptions {
        include,
        schema_catalog_path: opts.schema_catalog_path.clone(),
        schema: PostgresSchemaOptions {
            sql_include: crate::codebase::postgres::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        embedded: embedded_options(opts),
        policy: Policy::new(
            &opts.extra_generated_columns,
            &opts.trigger_maintained_columns,
        )?,
        fail_unanalyzable: fail_unanalyzable_sql(RULE_ID, &opts.unanalyzable_sql)?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
        delegate_sql_gaps: false,
    })
}

fn embedded_options(opts: &Options) -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured(
        opts.import_specifier.as_deref().unwrap_or_default(),
        &opts.executor_names,
    )
    .with_extra_executor_names(opts.extra_executor_names.as_deref())
    .with_exclude_executor_names(&opts.exclude_executor_names)
    .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
    .with_trusted_sql_tags(&opts.trusted_sql_tags)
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
