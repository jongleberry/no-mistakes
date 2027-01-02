use super::CompiledOptions;
use crate::postgres::{record_sql_policy_verdicts, EmbeddedSqlOptions, SqlPolicyVerdictContext};
use crate::CheckFactMapPostgresExt as _;
use anyhow::Context;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::no_generated_column_writes::{
    self as positional, extend_unanalyzable, extend_writes, judge, Catalogs, Evaluation,
};
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &dyn SqlFactContext,
    anchor: &ConfigAnchor,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let prepared = facts.prepared();
    let schema_files =
        crate::postgres::postgres_sql_paths(root, files, &opts.schema).map_err(|error| {
            anyhow::anyhow!(
                "{} failed to collect PostgreSQL facts: {error}",
                super::RULE_ID
            )
        })?;
    let schema: Vec<_> = schema_files
        .iter()
        .map(|path| prepared.postgres_readable_schema(path))
        .collect::<anyhow::Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let snapshot = (!opts.schema_catalog_path.trim().is_empty())
        .then(|| prepared.postgres_ordering_catalog(&opts.schema_catalog_path))
        .transpose()?;
    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let evaluation = Evaluation::prepare(
        &schema,
        snapshot,
        &opts.policy,
        |key, index, message, import, target| {
            findings.push(anchor.emit(
                super::RULE_ID,
                anchor.option_item_line(key, index),
                message,
                import,
                target,
            ));
        },
    )
    .with_context(|| format!("schemaCatalogPath `{}`", opts.schema_catalog_path))?;
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    if evaluation.should_scan() || facts.wants_sql_verdicts() {
        for path in files {
            if !opts.includes_dml(root, path) {
                continue;
            }
            let profile = (is_indexable(path)
                || (opts.allow_rust
                    && crate::postgres::prepared::rust_sql::supports(path, &opts.embedded)))
            .then_some(&opts.embedded);
            if profile.is_none() && path.extension().and_then(|ext| ext.to_str()) != Some("sql") {
                continue;
            }
            // Source/TS parse failures keep the rule's existing per-file tolerance.
            let Some(statements) = prepared.postgres_readable_statements(path, profile)? else {
                continue;
            };
            let catalogs = evaluation.lookup(path, statements);
            let lookup = |line, column| catalogs.at(line, column);
            let rel = relative_slash_path(root, path);
            if let Some(profile) = profile.filter(|_| facts.wants_sql_verdicts()) {
                let embedded = prepared.embedded_sql(path, profile)?;
                record(
                    crate::postgres::SqlPolicyVerdictContext {
                        facts,
                        embedded,
                        statements,
                    },
                    &rel,
                    profile,
                    &lookup,
                    opts.policy.has_trigger_columns(),
                    opts.advise_unanalyzable && !opts.delegate_sql_gaps,
                );
            }
            let source =
                no_mistakes_rule_kernel::source_access::read_language_source(sources, path);
            let advise = |v| facts.record_sql_advisory(v);
            let uncertainty = positional_uncertainty(opts, &advise);
            let anchors = match &uncertainty {
                positional::PositionalUncertainty::Advise(_, _) => profile
                    .and_then(|profile| prepared.embedded_sql(path, profile).ok())
                    .map(|embedded| positional::call_anchors(embedded, statements.len()))
                    .unwrap_or_default(),
                positional::PositionalUncertainty::Report
                | positional::PositionalUncertainty::Ignore => Vec::new(),
            };
            extend_writes(
                &rel,
                statements,
                &mut |stmt, site, src, finding| dedup.push(&mut findings, stmt, site, src, finding),
                &lookup,
                &positional::WriteScan {
                    source: source.as_deref(),
                    anchors: &anchors,
                    uncertainty: &uncertainty,
                },
            );
            if let Some(embedded) = profile
                .filter(|_| opts.fail_unanalyzable && !opts.delegate_sql_gaps)
                .and_then(|profile| prepared.embedded_sql(path, profile).ok())
            {
                extend_unanalyzable(
                    &mut |index, finding| {
                        findings.push(crate::query_gap::unread(facts, embedded, index, finding));
                    },
                    &rel,
                    embedded,
                    statements,
                    &lookup,
                );
                for statement in statements {
                    let reported = statement
                        .variant_locations
                        .as_ref()
                        .and_then(|loc| embedded.calls.get(loc.call_index))
                        .is_some_and(|call| call.is_unanalyzable());
                    if reported {
                        continue;
                    }
                    for (site, line, may_write) in statement.unknown_explain_sites() {
                        if may_write && catalogs.has_tracked_columns(line, 0) {
                            let f = no_mistakes_postgres_rules::no_generated_column_writes::unanalyzable_explain_finding(&rel, line);
                            dedup.push(&mut findings, statement, site, source.as_deref(), f);
                        }
                    }
                }
            }
        }
    }
    findings.sort();
    Ok(findings)
}

fn record<'a>(
    context: SqlPolicyVerdictContext<'_>,
    file: &str,
    profile: &EmbeddedSqlOptions,
    lookup: &dyn Fn(usize, usize) -> &'a Catalogs,
    include_trigger: bool,
    advisory: bool,
) {
    let mut checks = vec!["generated-write".to_string()];
    if include_trigger {
        checks.push("trigger-maintained-write".to_string());
    }
    record_sql_policy_verdicts(
        context,
        super::RULE_ID,
        file,
        profile,
        &checks,
        advisory,
        |check, _, statement| judge(check, statement, lookup),
    );
}

fn positional_uncertainty<'a>(
    opts: &'a CompiledOptions,
    facts: &'a dyn Fn(no_mistakes_postgres_engine::SqlObligationVerdict),
) -> positional::PositionalUncertainty<'a> {
    if opts.fail_unanalyzable {
        positional::PositionalUncertainty::Report
    } else if opts.advise_unanalyzable {
        positional::PositionalUncertainty::Advise(facts, &opts.embedded)
    } else {
        positional::PositionalUncertainty::Ignore
    }
}
