use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres::{
    collect_postgres_facts, EmbeddedSqlFileFacts, SqlStatementFileFacts,
};
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Context;
use no_mistakes_postgres_rules::idempotent_insert::Evaluation;
use std::path::{Path, PathBuf};
mod prepared;
pub(super) use prepared::scan as prepared;

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let facts = collect_postgres_facts(
        root,
        sources,
        files,
        &CheckFactPlan {
            postgres_dml: true,
            postgres_schema: true,
            embedded_sql: true,
            ..CheckFactPlan::default()
        },
        &opts.schema,
        &opts.embedded,
    )
    .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let triggers = opts.policy.triggers(&facts.statements);
    let evaluation = Evaluation::new(
        &opts.policy,
        &facts.schema,
        &triggers,
        opts.fail_unanalyzable,
    );
    Ok(collect_findings(
        root,
        opts,
        facts.embedded.iter(),
        facts.statements.iter(),
        sources,
        &evaluation,
    ))
}

fn collect_findings<'a>(
    root: &Path,
    opts: &CompiledOptions,
    embedded: impl IntoIterator<Item = &'a EmbeddedSqlFileFacts>,
    statements: impl IntoIterator<Item = &'a SqlStatementFileFacts>,
    sources: &crate::codebase::ts_source::SourceStore,
    evaluation: &Evaluation<'_>,
) -> crate::codebase::rules::PostgresFindings {
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    if opts.policy.scans_embedded() {
        for file in embedded {
            let rel = relative_slash_path(root, &file.path);
            evaluation.unrecoverable(&rel, file, |finding| findings.push(finding));
        }
    }
    for file in statements {
        if !opts.policy.scans_embedded() && is_embedded_source(&file.path) {
            continue;
        }
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        evaluation.evaluate(&rel, file, |site, finding| {
            dedup.push(&mut findings, file, site, source.as_deref(), finding);
        });
    }
    findings.sort();
    findings
}

fn is_embedded_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("js" | "ts" | "mjs" | "mts" | "cjs" | "cts" | "tsx" | "jsx")
    )
}
