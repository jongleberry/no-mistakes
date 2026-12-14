use crate::codebase::postgres::{collect_prepared_schema_facts, PostgresSchemaOptions};
use crate::codebase::ts_source::SourceStore;
use anyhow::Context;
use no_mistakes_postgres_rules::no_add_column::AllowedMigration as RuleAllowedMigration;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::no_add_column::RULE_ID;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) sql_include: Vec<String>,
    #[serde(default)]
    pub(crate) sql_include_locked: bool,
    pub(crate) allowed_migrations: Vec<AllowedMigration>,
}

#[derive(Clone, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AllowedMigration {
    pub(crate) path: String,
    pub(crate) table: String,
    pub(crate) column: String,
    #[serde(rename = "type")]
    pub(crate) data_type: String,
    pub(crate) nullable: bool,
    pub(crate) default: Option<String>,
}

struct CompiledOptions {
    schema: PostgresSchemaOptions,
    allowed_migrations: Vec<RuleAllowedMigration>,
    missing: Vec<RuleFinding>,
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
        |rule| {
            let opts: Options = rule.try_rule_options()?;
            let mut compiled = compile_options(&opts);
            let selection = std::sync::OnceLock::new();
            compiled.missing = super::allow_audit::missing_file_findings(
                root,
                config,
                rule,
                sources,
                "allowedMigrations",
                opts.allowed_migrations.iter().map(|entry| {
                    let globs = selection.get_or_init(|| {
                        crate::codebase::postgres::compile_sql_include(&compiled.schema.sql_include)
                    });
                    let selected = globs.as_ref().is_ok_and(|globs| {
                        crate::codebase::postgres::matches_sql_include(
                            root,
                            &no_mistakes_invocation::RepoPath::resolve_os_path(root, &entry.path),
                            globs,
                        )
                    });
                    (
                        if selected {
                            entry.path.clone()
                        } else {
                            String::new()
                        },
                        entry.path.clone(),
                    )
                }),
            );
            Ok(compiled)
        },
        scan,
    )
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    _sources: &SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let prepared = collect_prepared_schema_facts(root, files, &opts.schema, facts)
        .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let mut findings = no_mistakes_postgres_rules::no_add_column::evaluate(
        root,
        &prepared,
        &opts.allowed_migrations,
    );
    findings.extend(opts.missing.iter().cloned());
    Ok(findings)
}

fn compile_options(opts: &Options) -> CompiledOptions {
    CompiledOptions {
        schema: super::schema_options(&opts.sql_include, opts.sql_include_locked),
        allowed_migrations: opts
            .allowed_migrations
            .iter()
            .map(|entry| RuleAllowedMigration {
                path: entry.path.clone(),
                table: entry.table.clone(),
                column: entry.column.clone(),
                data_type: entry.data_type.clone(),
                nullable: entry.nullable,
                default: entry.default.clone(),
            })
            .collect(),
        missing: Vec::new(),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
