use super::{CompiledOptions, RULE_ID};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::generated_column_predicates::Evaluation;
use std::path::{Path, PathBuf};
mod verdicts;
pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    query_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    context: &dyn SqlFactContext,
    anchor: &ConfigAnchor,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let prepared = context.prepared();
    let sql_paths = crate::postgres::postgres_sql_paths(root, files, &opts.schema)?;
    let schema = sql_paths
        .iter()
        .map(|path| prepared.postgres_schema_file(path))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mut statements = Vec::new();
    let mut embedded = Vec::new();
    for path in &sql_paths {
        statements.extend(prepared.postgres_statements(path, None)?.iter());
    }
    for path in files
        .iter()
        .filter(|path| no_mistakes_core::codebase::dependencies::extract::is_indexable(path))
    {
        embedded.push(prepared.embedded_sql(path, &opts.embedded)?);
        statements.extend(
            prepared
                .postgres_statements(path, Some(&opts.embedded))?
                .iter(),
        );
    }
    let queries = no_mistakes_core::codebase::check_facts::PathMembership::new(query_files);

    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let snapshots = opts
        .schema_catalog_paths
        .iter()
        .map(|path| prepared.postgres_ordering_catalog(path))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let (evaluation, stale) = Evaluation::prepare(
        &schema,
        opts,
        &snapshots,
        |index, message, import, target| {
            anchor.emit(
                RULE_ID,
                anchor.option_item_line("extraGeneratedColumns", index),
                message,
                Some(import),
                Some(target),
            )
        },
    );
    findings.extend(stale);
    let Some(evaluation) = evaluation else {
        return Ok(findings);
    };
    if evaluation.has_permanent_columns() && context.wants_sql_verdicts() {
        verdicts::record(root, opts, &embedded, &queries, &evaluation, context)?;
    }
    for file in embedded.iter().filter(|file| queries.contains(&file.path)) {
        let rel = relative_slash_path(root, &file.path);
        evaluation.check_calls(&rel, file, |index, finding| {
            findings.push(crate::query_gap::unread(context, file, index, finding));
        });
    }
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    for file in statements
        .iter()
        .filter(|file| queries.contains(&file.path))
    {
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        evaluation.evaluate(
            &rel,
            file,
            source.as_deref().unwrap_or(""),
            |site, finding| {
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
                    crate::query_gap::invalid_since(context, file, &rel, &mut findings, before);
                }
            },
            |advisory| context.record_sql_advisory(advisory),
        );
    }
    findings.sort();
    Ok(findings)
}
