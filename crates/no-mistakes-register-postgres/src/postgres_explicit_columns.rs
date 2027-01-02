use crate::postgres::{
    record_sql_policy_verdicts, EmbeddedSqlFileFacts, SchemaCatalog, SqlPolicyVerdictContext,
};
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, SqlFactContext};
use no_mistakes_core::codebase::rules::{PostgresFindings, VariantFindingDedup};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::explicit_columns::{
    evaluate_file_fragments, evaluate_statement_file, evaluate_unanalyzable_calls, judge,
    verdict_checks,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod replay;
pub(crate) use replay::replay_probe;

pub(crate) use no_mistakes_postgres_rules::explicit_columns::CompiledOptions;
pub use no_mistakes_postgres_rules::explicit_columns::RULE_ID;
pub(crate) use no_mistakes_postgres_rules::explicit_columns::{
    compile_options, RuleOptions as Options,
};

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_sql_rule_with_glob_filters(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        compile_options,
        |opts: &Options| (&opts.include, &opts.exclude),
        |root, compiled, files, sources, facts, _rule| {
            scan(root, compiled, files, sources, Some(facts))
        },
    )
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    prepared: Option<&dyn SqlFactContext>,
) -> Result<PostgresFindings> {
    // Every entrypoint prepares request-owned SQL facts before reaching this scan.
    let prepared =
        prepared.ok_or_else(|| anyhow::anyhow!("prepared PostgreSQL facts are required"))?;
    let inputs = super::collect_prepared_sql_inputs(
        root,
        files,
        &opts.schema,
        &opts.schema_catalog_path,
        &opts.policy.embedded,
        Some(prepared),
    )?;
    let catalog = inputs.catalog;
    let mut findings = PostgresFindings::default();
    if prepared.wants_sql_verdicts() {
        record_verdicts(root, opts, &inputs.embedded, catalog, prepared)?;
    }
    let unanalyzable_message = prepared.unrecoverable_sql_message(
        "executed SQL is not statically recoverable for explicit columns",
    );
    findings.extend(evaluate_unanalyzable_calls(
        root,
        opts,
        &inputs.embedded,
        &unanalyzable_message,
        |file, index, finding| crate::query_gap::unread(prepared, file, index, finding),
    ));
    let mut dedup = VariantFindingDedup::for_root(root, sources);
    for (file_index, file) in inputs.statements.iter().copied().enumerate() {
        let is_native = file_index < inputs.native_statement_count;
        let evaluation = evaluate_statement_file(root, file, is_native, opts, catalog, sources);
        for advisory in evaluation.advisories {
            prepared.record_sql_advisory(advisory);
        }
        for item in evaluation.findings {
            let before = findings.len();
            let invalid = matches!(
                item.site,
                no_mistakes_postgres_sql::statements::SqlFactSite::ParseFailure(_)
            );
            let baseline_pos = item.baseline_position;
            dedup.push_and_record(
                &mut findings,
                file,
                item.site,
                item.source.as_deref(),
                item.finding,
                |recorded| {
                    if let Some(pos) = baseline_pos {
                        prepared
                            .prepared()
                            .record_baseline_native_finding(recorded, &file.path, pos);
                    }
                },
            );
            if !is_native && invalid && findings.len() > before {
                crate::query_gap::invalid(
                    prepared,
                    file,
                    findings.get_mut(before),
                    &relative_slash_path(root, &file.path),
                );
            }
        }
    }
    for file in &inputs.embedded {
        let Some(evaluation) = evaluate_file_fragments(root, file, sources, &opts.policy, catalog)
        else {
            continue;
        };
        findings.extend(evaluation.findings);
        for advisory in evaluation.advisories {
            prepared.record_sql_advisory(advisory);
        }
    }
    findings.sort();
    Ok(findings)
}

fn record_verdicts(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    catalog: &SchemaCatalog,
    facts: &dyn SqlFactContext,
) -> Result<()> {
    let checks = verdict_checks(opts);
    for file in embedded {
        record_sql_policy_verdicts(
            SqlPolicyVerdictContext {
                facts,
                embedded: file,
                statements: facts.postgres_statements(&file.path, Some(&opts.policy.embedded))?,
            },
            RULE_ID,
            &relative_slash_path(root, &file.path),
            &opts.policy.embedded,
            &checks,
            opts.advise_unanalyzable,
            |check, _, statement| judge(check, statement, &opts.policy, catalog),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
