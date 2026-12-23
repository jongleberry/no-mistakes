use crate::codebase::check_facts::{CheckFactMap, SqlFactContext};
use crate::codebase::postgres::{
    record_sql_policy_verdicts, EmbeddedSqlFileFacts, SchemaCatalog, SqlPolicyVerdictContext,
};
use crate::codebase::rules::empty_replay::{Application, Probe};
use crate::codebase::rules::{PostgresFindings, VariantFindingDedup};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::explicit_columns::{
    evaluate_file_fragments, evaluate_statement_file, evaluate_unanalyzable_calls, judge,
    needs_table_facts, verdict_checks,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_postgres_rules::explicit_columns::CompiledOptions;
pub use no_mistakes_postgres_rules::explicit_columns::RULE_ID;
pub(in crate::codebase::rules) use no_mistakes_postgres_rules::explicit_columns::{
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
    let unanalyzable_message = prepared.sql_unanalyzable_message(
        "executed SQL is not statically recoverable for explicit columns",
    );
    findings.extend(evaluate_unanalyzable_calls(
        root,
        opts,
        &inputs.embedded,
        &unanalyzable_message,
    ));
    let mut dedup = VariantFindingDedup::for_root(root, sources);
    for (file_index, file) in inputs.statements.iter().copied().enumerate() {
        let is_native = file_index < inputs.native_statement_count;
        let evaluation = evaluate_statement_file(root, file, is_native, opts, catalog, sources);
        for advisory in evaluation.advisories {
            prepared.record_sql_advisory(advisory);
        }
        for item in evaluation.findings {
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

/// Whether a selected `*` expands a table the replay does not declare.
pub(crate) fn replay_probe(application: &Application<'_>, index: usize) -> Result<Probe> {
    let options: Options = application.rule.try_rule_options()?;
    let compiled = compile_options(&options)?;
    let files = no_mistakes_postgres_rules::sql_glob_rules::filter_files(
        application.root,
        RULE_ID,
        application.rule_files()?,
        &options.include,
        &options.exclude,
    )?;
    let sql_paths = crate::codebase::postgres::postgres_sql_paths(
        application.root,
        &files,
        &compiled.schema,
    )?;
    let view = application.view(index)?;
    let judged = super::prepared_statements(&files, &sql_paths, &compiled.policy.embedded, &view)?
        .statements
        .iter()
        .any(|file| needs_table_facts(file, &compiled.policy, application.catalog));
    Ok(Probe { sql_paths, judged })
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
