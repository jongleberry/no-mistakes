use crate::codebase::postgres::collect_prepared_schema_facts;
use crate::codebase::ts_source::SourceStore;
use anyhow::Context;
pub(crate) use no_mistakes_postgres_rules::no_add_column::{
    compile_options, CompiledOptions, RuleOptions as Options,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::no_add_column::RULE_ID;

struct ApplicationOptions {
    compiled: CompiledOptions,
    audit: super::allow_audit::AllowAudit,
    first_occurrence: Vec<bool>,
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
            let audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allowedMigrations",
                compiled.allowed_migrations.len(),
            );
            let mut seen = BTreeSet::new();
            let first_occurrence = compiled
                .allowed_migrations
                .iter()
                .map(|migration| seen.insert(migration.clone()))
                .collect();
            Ok(ApplicationOptions {
                compiled,
                audit,
                first_occurrence,
            })
        },
        scan,
    )
}

fn scan(
    root: &Path,
    opts: &ApplicationOptions,
    files: &[PathBuf],
    _sources: &SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let prepared = collect_prepared_schema_facts(root, files, &opts.compiled.schema, facts)
        .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let checked = prepared
        .iter()
        .filter(|file| file.unanalyzable_statements.is_empty())
        .map(|file| crate::codebase::ts_source::relative_slash_path(root, &file.path))
        .collect::<BTreeSet<_>>();
    let compiled = &opts.compiled;
    let mut findings = no_mistakes_postgres_rules::no_add_column::evaluate(
        root,
        &prepared,
        &compiled.allowed_migrations,
        &opts.audit.usage,
    );
    findings.extend(opts.audit.finish(
        |index| {
            opts.first_occurrence[index] && checked.contains(&compiled.allowed_migrations[index].path)
        },
        |index| {
            no_mistakes_postgres_rules::no_add_column::allowed_migration_target(
                &compiled.allowed_migrations[index],
            )
        },
    ));
    findings.extend(compiled.missing.iter().cloned());
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
