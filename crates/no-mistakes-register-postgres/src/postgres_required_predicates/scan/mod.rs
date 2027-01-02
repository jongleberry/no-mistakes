use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_postgres_rules::required_predicates as evaluator;
mod verdicts;

use super::{CompiledOptions, RULE_ID};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, written_disable_directive};
use no_mistakes_postgres_engine::SqlResidualReason;
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    prepared: Option<&dyn SqlFactContext>,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    if opts.policy.is_empty() {
        return Ok(no_mistakes_core::codebase::rules::PostgresFindings::default());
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
    let sql_paths = crate::postgres::postgres_sql_paths(root, files, schema)?;
    let mut statements = Vec::new();
    let mut embedded = Vec::new();
    for path in &sql_paths {
        statements.extend(context.postgres_statements(path, None)?.iter());
    }
    let native_statement_count = statements.len();
    for path in &no_mistakes_core::codebase::rules::ts_and_rust_sql_files(
        files.to_vec(),
        &opts.embedded,
        context,
    ) {
        embedded.push(context.embedded_sql(path, &opts.embedded)?);
        statements.extend(
            context
                .postgres_statements(path, Some(&opts.embedded))?
                .iter(),
        );
    }
    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources)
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
            crate::native_sql_advice::record_parse_failures(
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
        let disabled = |site, line| {
            let owner = dedup.attributed_advice_source(file, site, RULE_ID);
            let (source, line) = owner
                .as_ref()
                .map_or((source.as_deref(), line), |(_, line, text)| {
                    (Some(text.as_ref()), *line)
                });
            source.is_some_and(|source| {
                source.contains("no-mistakes-disable")
                    && written_disable_directive(source, u32::try_from(line).ok(), RULE_ID)
                        .is_some()
            })
        };
        for (site, result) in evaluator::statement_findings(&rel, file, opts, catalog, disabled) {
            let mut finding = result.finding;
            if result.uncertain_subcheck.as_ref().is_some_and(|subcheck| {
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
    embedded: &[&crate::postgres::EmbeddedSqlFileFacts],
    context: &dyn SqlFactContext,
    findings: &mut no_mistakes_core::codebase::rules::PostgresFindings,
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
    advice: Option<&std::cell::OnceCell<crate::native_sql_advice::NativeSqlAdvice>>,
    (subcheck, reason): &(String, SqlResidualReason),
    finding: &mut no_mistakes_rule_kernel::finding::RuleFinding,
) -> bool {
    if let Some(advice) = advice {
        advice
            .get_or_init(|| crate::native_sql_advice::NativeSqlAdvice::new(source))
            .record_subcheck(
                &crate::native_sql_advice::CoreAdvisorySink(context),
                RULE_ID,
                &opts.embedded,
                file,
                finding.line,
                (subcheck, reason.code()),
            );
    }
    if !opts.fail_unanalyzable {
        return false;
    }
    let line = finding.line;
    finding.message = if *reason == SqlResidualReason::MissingRelationCatalog {
        format!(
            "{file}:{line}: cannot verify the joined row for {subcheck} ({}): {}",
            reason.code(),
            reason.explanation()
        )
    } else {
        format!("{file}:{line}: could not prove which relation the predicate constrains for {subcheck} (unknown-relation-owner)")
    };
    finding.target = Some("unanalyzable".into());
    true
}
