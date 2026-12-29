use anyhow::Context;
use no_mistakes_core::codebase::postgres::collect_prepared_schema_facts;
use no_mistakes_core::codebase::ts_source::SourceStore;
pub(crate) use no_mistakes_postgres_rules::no_add_column::{
    compile_options, CompiledOptions, RuleOptions as Options,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::no_add_column::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    super::run_prepared_file_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| {
            let opts: Options = rule.try_rule_options()?;
            let mut compiled = compile_options(&opts);
            compiled.config = super::config_diagnostic::config_entries(root, config, sources, rule);
            let selection = std::sync::OnceLock::new();
            compiled.missing = super::allow_audit::missing_file_findings(
                root,
                config,
                rule,
                sources,
                "allowedMigrations",
                opts.allowed_migrations.iter().map(|entry| {
                    let globs = selection.get_or_init(|| {
                        no_mistakes_core::codebase::postgres::compile_sql_include(
                            &compiled.schema.sql_include,
                        )
                    });
                    let selected = globs.as_ref().is_ok_and(|globs| {
                        no_mistakes_core::codebase::postgres::matches_sql_include(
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
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let prepared = collect_prepared_schema_facts(root, files, &opts.schema, facts)
        .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let mut findings = no_mistakes_postgres_rules::no_add_column::evaluate(
        root,
        &prepared,
        &opts.allowed_migrations,
        &opts.config,
    );
    findings.extend(opts.missing.iter().cloned());
    Ok(findings)
}

#[cfg(test)]
mod tests;
