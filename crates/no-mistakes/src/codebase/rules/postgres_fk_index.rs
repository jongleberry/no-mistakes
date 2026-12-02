use crate::codebase::postgres::{collect_prepared_schema_facts, PostgresSchemaOptions};
use crate::codebase::ts_source::SourceStore;
use anyhow::Context;
use no_mistakes_postgres_rules::fk_index::{
    Options as EvalOptions, DEFAULT_ALLOW_DIRECTIVE,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::fk_index::RULE_ID;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) sql_include: Vec<String>,
    #[serde(default)]
    pub(crate) sql_include_locked: bool,
    pub(crate) allow_directive: String,
    pub(crate) allowed_columns: Vec<String>,
    pub(crate) allowed_tables: Vec<String>,
}

struct CompiledOptions {
    schema: PostgresSchemaOptions,
    eval: EvalOptions,
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    super::run_prepared_file_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| Ok(compile_options(&rule.try_rule_options()?)),
        scan,
    )
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let prepared = collect_prepared_schema_facts(root, files, &opts.schema, facts)
        .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let checked = prepared
        .iter()
        .map(|file| file.ddl_facts())
        .filter(|file| file.unanalyzable_statements.is_empty())
        .map(|file| file.path.clone())
        .collect::<Vec<_>>();
    let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &checked);
    let audit_stale = !opts.schema.sql_include.is_empty()
        && opts
            .schema
            .sql_include
            .iter()
            .all(|pattern| scope.glob(pattern));
    Ok(no_mistakes_postgres_rules::fk_index::evaluate(
        root,
        &prepared,
        sources,
        &opts.eval,
        audit_stale,
    ))
}

fn compile_options(opts: &Options) -> CompiledOptions {
    CompiledOptions {
        schema: super::schema_options(&opts.sql_include, opts.sql_include_locked),
        eval: EvalOptions {
            allow_directive: if opts.allow_directive.is_empty() {
                DEFAULT_ALLOW_DIRECTIVE.to_string()
            } else {
                opts.allow_directive.clone()
            },
            allowed_columns: opts.allowed_columns.iter().cloned().collect(),
            allowed_tables: opts.allowed_tables.iter().cloned().collect(),
        },
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
