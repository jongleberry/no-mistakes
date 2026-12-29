use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::NoMistakesConfig;
pub(crate) use no_mistakes_postgres_rules::idempotent_insert::Options;
pub(crate) use no_mistakes_postgres_rules::idempotent_insert::{compile_options, CompiledOptions};
pub use no_mistakes_postgres_rules::idempotent_insert::{
    BatchPolicyOptions, BatchReport, SqlInput, SqlParseDiagnostic, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
mod scan;

/// Judges SQL texts without a repository. Disable comments work as they do in a file.
pub fn evaluate_sql_batch(
    inputs: &[SqlInput],
    catalog: &no_mistakes_core::codebase::postgres::SchemaCatalog,
    options: &BatchPolicyOptions,
) -> Result<BatchReport> {
    no_mistakes_postgres_rules::idempotent_insert::evaluate_sql_batch(
        inputs,
        catalog,
        options,
        no_mistakes_core::codebase::ts_source::SourceDisableComments::for_sql,
    )
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    let facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
        root,
        all_files,
        std::sync::Arc::clone(&sources),
        config,
        &[RULE_ID],
    )?;
    let mut findings =
        check_with_files_sources_and_facts(root, config, all_files, &sources, &facts)?;
    findings.extend(
        super::postgres_unanalyzable_schema::diagnostics_for_rule(
            root, config, all_files, &facts, RULE_ID,
        )?
        .findings,
    );
    super::sort_findings(&mut findings);
    Ok(findings)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_sources_and_optional_facts(root, config, all_files, sources, None)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    check_with_files_sources_and_optional_facts(root, config, all_files, sources, Some(facts))
}

fn check_with_files_sources_and_optional_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: Option<&no_mistakes_core::codebase::check_facts::CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    let mut findings = super::PostgresFindings::default();
    for (index, rule) in config.rule_applications(RULE_ID).into_iter().enumerate() {
        let opts: Options = rule.try_rule_options()?;
        let mut compiled = compile_options(&opts)?;
        compiled.declared_schema = config.postgres_catalog.schema.clone();
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let files: Vec<PathBuf> = files
            .into_iter()
            .filter(|path| compiled.includes(&relative_slash_path(root, path)))
            .collect();
        findings.extend(match facts {
            Some(facts) => {
                let replay =
                    no_mistakes_core::codebase::postgres::has_migration_scope(config, rule)
                        .then(|| ConfigAnchor::resolve(root, config, Some(sources), rule));
                let view = facts.for_sql_application(index, rule.name.as_deref());
                scan::prepared(
                    root,
                    config.requested_rule_analysis(rule)?.effort
                        != no_mistakes_core::config::v2::Effort::Low,
                    &compiled,
                    &files,
                    sources,
                    view.as_ref()
                        .map_or(facts as &dyn SqlFactContext, |view| view),
                    replay.as_ref(),
                )?
            }
            None => scan::scan(root, &compiled, &files, sources)?,
        });
    }
    Ok(findings.finish())
}

#[cfg(test)]
mod tests;
