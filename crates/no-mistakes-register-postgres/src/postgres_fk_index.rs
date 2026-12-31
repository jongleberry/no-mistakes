use no_mistakes_core::codebase::ts_source::SourceStore;
pub(crate) use no_mistakes_postgres_rules::fk_index::{
    compile_options, CompiledOptions, RuleOptions as Options,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::fk_index::RULE_ID;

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
            let mut compiled = compile_options(&rule.try_rule_options()?);
            compiled.eval.config =
                super::config_diagnostic::config_entries(root, config, sources, rule);
            Ok((compiled, facts.django_migrations(&rule.projects)))
        },
        |root, (opts, django), files, sources, facts| {
            scan(root, opts, files, sources, facts, *django)
        },
    )
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    django: Option<&[no_mistakes_core::codebase::postgres::SqlSchemaFileFacts]>,
) -> anyhow::Result<Vec<RuleFinding>> {
    let (mut prepared, audit_stale) = super::collect_schema_facts_with_stale_audit(
        root,
        files,
        &opts.schema,
        sources,
        facts,
        RULE_ID,
    )?;
    if let Some(extra) = django {
        prepared.extend(extra);
    }
    Ok(no_mistakes_postgres_rules::fk_index::evaluate(
        root,
        &prepared,
        sources,
        &opts.eval,
        audit_stale,
        facts.migration_histories(),
    ))
}
