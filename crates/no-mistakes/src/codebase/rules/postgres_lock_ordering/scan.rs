use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
mod verdicts;
mod versions;
pub(super) fn scan_with_sources(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<crate::codebase::rules::PostgresFindings> {
    let opts = &opts.policy;
    let prepared = facts.prepared();
    let catalog = opts
        .schema_catalog_path
        .as_deref()
        .map(|path| prepared.postgres_ordering_catalog(path))
        .transpose()?;
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    for path in files
        .iter()
        .filter(|path| {
            crate::codebase::dependencies::extract::is_indexable(path)
                || crate::codebase::postgres::prepared::rust_sql::supports(path, &opts.embedded)
        })
    {
        let rel = relative_slash_path(root, path);
        if crate::codebase::postgres::prepared::rust_sql::supports(path, &opts.embedded) {
            if let Some(finding) = rust_gap(prepared, path, &opts.embedded, &rel) {
                findings.push(finding);
                continue;
            }
        }
        let file = prepared
            .embedded_sql(path, &opts.embedded)
            .with_context(|| {
                format!(
                    "{RULE_ID} failed to collect embedded SQL facts from prepared analysis for {}",
                    path.display()
                )
            })?;
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path)
                .unwrap_or_default();
        let statements = prepared.postgres_statements(path, Some(&opts.embedded))?;
        if facts.wants_sql_verdicts() {
            verdicts::record(&rel, &source, file, opts, catalog, Some(statements), facts);
        }
        findings.extend(versions::findings_for_file(
            (&rel, &source),
            file,
            opts,
            catalog,
            statements,
            &mut dedup,
            prepared,
        )?);
    }
    findings.sort();
    Ok(findings)
}

/// A selected Rust file whose SQL facts are missing or failed to parse is reported.
fn rust_gap(
    prepared: &crate::codebase::check_facts::CheckFactMap,
    path: &Path,
    embedded: &crate::codebase::postgres::EmbeddedSqlOptions,
    rel: &str,
) -> Option<no_mistakes_rule_kernel::finding::RuleFinding> {
    let missing = prepared.embedded_sql(path, embedded).is_err();
    let failed = prepared
        .postgres()
        .embedded_parse_failures
        .iter()
        .any(|failure| failure.path == path);
    (missing || failed).then(|| no_mistakes_rule_kernel::finding::RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line: 1,
        message: format!(
            "{rel} is a selected Rust SQLx file and could not be analyzed for lock ordering: its SQL facts were not prepared or its source did not parse."
        ),
        import: None,
        target: Some("unanalyzable".to_string()),
    })
}
