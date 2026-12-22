use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
mod rust_gap;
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
    for path in files.iter().filter(|path| {
        crate::codebase::dependencies::extract::is_indexable(path)
            || crate::codebase::postgres::prepared::rust_sql::supports(path, &opts.embedded)
    }) {
        let rel = relative_slash_path(root, path);
        if crate::codebase::postgres::prepared::rust_sql::supports(path, &opts.embedded)
            && rust_gap::handle(facts, sources, path, opts, &rel, &mut findings)
        {
            continue;
        }
        let file = prepared
            .embedded_sql(path, &opts.embedded)
            .with_context(|| {
                format!(
                    "{RULE_ID} failed to collect embedded SQL facts from prepared analysis for {}",
                    path.display()
                )
            })?;
        let (source, waivers) = match crate::codebase::rules::postgres_lock_ordering::ordering_input(
            root,
            sources,
            prepared,
            file,
            RULE_ID,
            &opts.safe_directive,
        ) {
            Ok(input) => input,
            Err(gap) => {
                findings.push(*gap);
                continue;
            }
        };
        let statements = prepared.postgres_statements(path, Some(&opts.embedded))?;
        if facts.wants_sql_verdicts() {
            verdicts::record(&rel, &waivers, file, opts, catalog, Some(statements), facts);
        }
        findings.extend(versions::findings_for_file(
            (&rel, &source, &waivers),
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
