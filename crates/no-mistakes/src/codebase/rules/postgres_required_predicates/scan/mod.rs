use crate::codebase::check_facts::SqlFactContext;
use no_mistakes_postgres_rules::required_predicates as evaluator;
mod verdicts;

use super::{CompiledOptions, RULE_ID};
use crate::codebase::ts_source::relative_slash_path;
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    prepared: Option<&dyn SqlFactContext>,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    if opts.policy.is_empty() {
        return Ok(crate::codebase::rules::PostgresFindings::default());
    }
    let schema = &opts.schema;
    let opts = &opts.policy;
    let context =
        prepared.ok_or_else(|| anyhow::anyhow!("prepared PostgreSQL facts are required"))?;
    let prepared = context.prepared();
    let catalog = opts
        .schema_catalog_path
        .as_deref()
        .map(|path| prepared.postgres_schema_catalog(path))
        .transpose()?;
    let sql_paths = crate::codebase::postgres::postgres_sql_paths(root, files, schema)?;
    let mut statements = Vec::new();
    let mut embedded = Vec::new();
    for path in &sql_paths {
        statements.extend(context.postgres_statements(path, None)?.iter());
    }
    let native_statement_count = statements.len();
    for path in files.iter().filter(|path| {
        crate::codebase::dependencies::extract::is_indexable(path)
            || (!context.is_low_sql()
                && crate::codebase::postgres::prepared::rust_sql::supports(path, &opts.embedded))
    }) {
        embedded.push(context.embedded_sql(path, &opts.embedded)?);
        statements.extend(
            context
                .postgres_statements(path, Some(&opts.embedded))?
                .iter(),
        );
    }
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources)
        .with_baseline_owners(prepared.baseline_sql_gaps.is_some());
    if context.wants_sql_verdicts() {
        verdicts::record(root, opts, &embedded, catalog, context)?;
    }
    if let Some(catalog) = &catalog {
        if opts.partition_keys {
            if let Some(path) = &opts.schema_catalog_path {
                findings.extend(evaluator::catalog_findings(
                    prepared.catalog_report_path(path),
                    catalog,
                    opts,
                ));
            }
        }
    }
    if opts.fail_unanalyzable {
        append_unrecoverable_embedded(root, &embedded, context, &mut findings);
    }
    for (file_index, file) in statements.into_iter().enumerate() {
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        let native_advice = (opts.advise_unanalyzable && file_index < native_statement_count)
            .then(std::cell::OnceCell::new);
        if native_advice.is_some() {
            crate::codebase::rules::native_sql_advice::record_parse_failures(
                context,
                RULE_ID,
                &opts.embedded,
                &rel,
                source.as_deref().unwrap_or_default(),
                file,
            );
        }
        if opts.fail_unanalyzable && file.parse_failed {
            for (site, line) in file.parse_failure_sites() {
                dedup.push(
                    &mut findings,
                    file,
                    site,
                    source.as_deref(),
                    evaluator::sql_finding(
                        &rel,
                        line,
                        "SQL could not be analyzed for required predicates",
                        Some("unanalyzable"),
                        None,
                    ),
                );
            }
        }
        for (
            site,
            evaluator::Finding {
                mut finding,
                uncertain_subcheck,
            },
        ) in evaluator::statement_findings(&rel, file, opts, catalog)
        {
            if uncertain_subcheck.as_deref().is_some_and(|subcheck| {
                !apply_uncertainty(
                    context,
                    opts,
                    &rel,
                    source.as_deref().unwrap_or_default(),
                    native_advice.as_ref(),
                    subcheck,
                    &mut finding,
                )
            }) {
                continue;
            }
            dedup.push_merged(&mut findings, file, site, source.as_deref(), finding);
        }
    }
    dedup.record_baseline_owners(&findings, prepared);
    findings.sort();
    Ok(findings)
}

fn append_unrecoverable_embedded(
    root: &Path,
    embedded: &[&crate::codebase::postgres::EmbeddedSqlFileFacts],
    context: &dyn SqlFactContext,
    findings: &mut crate::codebase::rules::PostgresFindings,
) {
    for file in embedded {
        let rel = relative_slash_path(root, &file.path);
        for call in file.calls.iter().filter(|call| call.is_unanalyzable()) {
            findings.push(evaluator::sql_finding(
                &rel,
                call.line.max(1) as usize,
                &context.unrecoverable_sql_message(
                    "executed SQL is not statically recoverable for required predicates",
                ),
                Some("unanalyzable"),
                None,
            ));
        }
    }
}

fn apply_uncertainty(
    context: &dyn SqlFactContext,
    opts: &super::Policy,
    file: &str,
    source: &str,
    advice: Option<
        &std::cell::OnceCell<crate::codebase::rules::native_sql_advice::NativeSqlAdvice>,
    >,
    subcheck: &str,
    finding: &mut no_mistakes_rule_kernel::finding::RuleFinding,
) -> bool {
    if let Some(advice) = advice {
        advice
            .get_or_init(|| crate::codebase::rules::native_sql_advice::NativeSqlAdvice::new(source))
            .record_subcheck(
                context,
                RULE_ID,
                &opts.embedded,
                file,
                finding.line,
                (subcheck, "unknown-relation-owner"),
            );
    }
    if !opts.fail_unanalyzable {
        return false;
    }
    finding.message = format!(
        "{file}:{}: could not prove which relation the predicate constrains for {subcheck} (unknown-relation-owner)",
        finding.line,
    );
    finding.target = Some("unanalyzable".into());
    true
}
