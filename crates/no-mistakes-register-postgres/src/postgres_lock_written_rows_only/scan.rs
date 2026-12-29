use super::{
    policy::{embedded_checks_enabled, relation_matches, Mode},
    CompiledOptions, RuleFinding, RULE_ID,
};
use no_mistakes_core::codebase::{
    check_facts::SqlFactContext,
    ts_source::{relative_slash_path, SourceStore},
};
use std::path::{Path, PathBuf};
mod file;
mod output;
mod triggers;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::lock_written_rows_only::scan::{Site, Triggers};
use output::Output;
use rayon::prelude::*;
pub(super) fn scan(
    root: &Path,
    options: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let embedded_enabled = embedded_checks_enabled(&options.checks);
    let catalog = options
        .schema_catalog_path
        .as_deref()
        .filter(|_| {
            embedded_enabled
                && files.iter().any(|path| {
                    no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                })
        })
        .map(|path| facts.prepared().postgres_ordering_catalog(path))
        .transpose()?;
    let triggers = Triggers::new(catalog)?;
    let all: anyhow::Result<Vec<_>> = files
        .par_iter()
        .filter_map(|path| {
            if no_mistakes_core::codebase::dependencies::extract::is_indexable(path) {
                if sources.skipped_source(path) {
                    options
                        .incomplete_files
                        .insert(relative_slash_path(root, path));
                    return None;
                }
                if embedded_enabled {
                    Some(file::scan_file(
                        root, options, path, sources, facts, &triggers, catalog,
                    ))
                } else {
                    options
                        .checked_files
                        .insert(relative_slash_path(root, path));
                    None
                }
            } else if embedded_enabled
                && no_mistakes_postgres_engine::prepared::rust_sql::supports(
                    path,
                    &options.embedded,
                )
            {
                Some(file::scan_file(
                    root, options, path, sources, facts, &triggers, catalog,
                ))
            } else if path.extension().is_some_and(|ext| ext == "sql")
                && options.mode(super::TRIGGER_LOCK) != Mode::Ignore
                && no_mistakes_core::codebase::postgres::matches_sql_include(
                    root,
                    path,
                    &options.trigger_sql,
                )
            {
                Some(triggers::trigger_file(root, options, path, sources, facts))
            } else {
                None
            }
        })
        .collect();
    let mut output = Output::new(options, facts);
    for findings in all? {
        output.extend(findings);
    }
    Ok(output.finish())
}
