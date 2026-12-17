use crate::codebase::ts_source::SourceStore;
pub(crate) use no_mistakes_postgres_rules::fk_index::{
    compile_options, CompiledOptions, RuleOptions as Options,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::fk_index::RULE_ID;

struct ApplicationOptions {
    compiled: CompiledOptions,
    columns: super::allow_audit::AllowAudit,
    tables: super::allow_audit::AllowAudit,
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
            let compiled = compile_options(&opts);
            let columns = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allowedColumns",
                compiled.eval.allowed_columns.len(),
            );
            let tables = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allowedTables",
                compiled.eval.allowed_tables.len(),
            );
            Ok(ApplicationOptions {
                compiled,
                columns,
                tables,
            })
        },
        scan,
    )
}

fn scan(
    root: &Path,
    opts: &ApplicationOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let (prepared, audit_stale) = super::collect_schema_facts_with_stale_audit(
        root,
        files,
        &opts.compiled.schema,
        sources,
        facts,
        RULE_ID,
    )?;
    let evaluation = no_mistakes_postgres_rules::fk_index::evaluate(
        root,
        &prepared,
        sources,
        &opts.compiled.eval,
    );
    opts.columns.usage.suppress(
        opts.compiled
            .eval
            .allowed_columns
            .iter()
            .map(|entry| evaluation.used_columns.contains(entry)),
    );
    opts.tables.usage.suppress(
        opts.compiled
            .eval
            .allowed_tables
            .iter()
            .map(|entry| evaluation.used_tables.contains(entry)),
    );
    let complete = audit_stale
        && !evaluation
            .findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("unanalyzable"));
    let mut findings = evaluation.findings;
    findings.extend(opts.columns.finish(
        |_| complete,
        |index| {
            opts.compiled
                .eval
                .allowed_columns
                .iter()
                .nth(index)
                .unwrap()
                .clone()
        },
    ));
    findings.extend(opts.tables.finish(
        |_| complete,
        |index| {
            opts.compiled
                .eval
                .allowed_tables
                .iter()
                .nth(index)
                .unwrap()
                .clone()
        },
    ));
    Ok(findings)
}
