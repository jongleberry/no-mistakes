use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::statements::SqlStarProjectionFact;
use crate::codebase::postgres::SchemaCatalog;
use crate::codebase::rules::PostgresFindings;
use crate::codebase::ts_source::SourceStore;
use std::path::{Path, PathBuf};
mod fragments;
mod source;
mod standalone;
mod statements;
mod verdicts;
pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    prepared: Option<&dyn SqlFactContext>,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    // Every entrypoint prepares request-owned SQL facts before reaching this scan.
    let prepared =
        prepared.ok_or_else(|| anyhow::anyhow!("prepared PostgreSQL facts are required"))?;
    let inputs = crate::codebase::rules::collect_prepared_sql_inputs(
        root,
        files,
        &opts.schema,
        &opts.schema_catalog_path,
        &opts.policy.embedded,
        Some(prepared),
    )?;
    let catalog = inputs.catalog;
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    if prepared.wants_sql_verdicts() {
        verdicts::record(root, opts, &inputs.embedded, catalog, prepared)?;
    }
    standalone::scan_calls(root, opts, &inputs.embedded, prepared, &mut findings);
    statements::scan(root, opts, sources, prepared, &inputs, &mut findings);
    fragments::scan(
        root,
        opts,
        &inputs.embedded,
        catalog,
        sources,
        prepared,
        &mut findings,
    );
    findings.sort();
    Ok(findings)
}
