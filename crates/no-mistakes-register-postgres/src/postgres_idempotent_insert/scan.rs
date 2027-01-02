use super::{CompiledOptions, RULE_ID};
use crate::postgres::{
    collect_postgres_facts, CatalogCoverage, EmbeddedSqlFileFacts, SchemaCatalog,
    SqlStatementFileFacts,
};
use anyhow::Context;
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::dependencies::extract::is_indexable as is_embedded_source;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::idempotent_insert::{combined_triggers, Evaluation};
use std::path::{Path, PathBuf};
mod prepared;
pub(super) use prepared::scan as prepared;

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let schema_catalog = match opts.schema_catalog_path.as_deref() {
        None => None,
        Some(path) if opts.schema_catalog_inherited => SchemaCatalog::load(root, path, sources)
            .ok()
            .filter(|catalog| catalog.coverage() == CatalogCoverage::Complete),
        Some(path) => {
            let catalog = SchemaCatalog::load(root, path, sources)?;
            if catalog.coverage() != CatalogCoverage::Complete {
                anyhow::bail!(
                    "schemaCatalogPath {path} has ordering-only coverage; this rule requires a complete schema catalog"
                );
            }
            Some(catalog)
        }
    };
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
    let triggers = combined_triggers(&opts.policy, schema_catalog.as_ref(), &facts.statements);
    let evaluation = Evaluation::with_schema_catalog(
        &opts.policy,
        &facts.schema,
        schema_catalog.as_ref(),
        &triggers,
        opts.fail_unanalyzable,
    )
    .with_declared_schema(opts.declared_schema.as_deref());
    Ok(collect_findings(
        root,
        opts,
        facts.embedded.iter(),
        facts.statements.iter(),
        sources,
        &evaluation,
        None,
    ))
}

fn collect_findings<'a>(
    root: &Path,
    opts: &CompiledOptions,
    embedded: impl IntoIterator<Item = &'a EmbeddedSqlFileFacts>,
    statements: impl IntoIterator<Item = &'a SqlStatementFileFacts>,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    evaluation: &Evaluation<'_>,
    facts: Option<&dyn no_mistakes_core::codebase::check_facts::SqlFactContext>,
) -> no_mistakes_core::codebase::rules::PostgresFindings {
    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    if opts.policy.scans_embedded() {
        for file in embedded {
            let rel = relative_slash_path(root, &file.path);
            evaluation.unrecoverable(&rel, file, |index, finding| {
                findings.push(match facts {
                    Some(facts) => crate::query_gap::unread(facts, file, index, finding),
                    None => finding,
                });
            });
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
            use crate::postgres::statements::SqlFactSite;
            let invalid = matches!(
                site,
                SqlFactSite::Origin
                    | SqlFactSite::ParseFailure(_)
                    | SqlFactSite::DynamicExecuteParseFailure(_)
            );
            let before = findings.len();
            dedup.push(&mut findings, file, site, source.as_deref(), finding);
            if invalid {
                if let Some(facts) = facts {
                    crate::query_gap::invalid_since(facts, file, &rel, &mut findings, before);
                }
            }
        });
    }
    findings.sort();
    findings
}
