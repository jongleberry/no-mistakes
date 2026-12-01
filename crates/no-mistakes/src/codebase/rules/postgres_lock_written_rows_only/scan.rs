use super::{
    policy::{relation_matches, Mode},
    CompiledOptions, RuleFinding, CHECKS, RULE_ID,
};
use crate::codebase::{
    check_facts::SqlFactContext,
    postgres::{EmbeddedSqlCall, SchemaCatalog},
    ts_source::{relative_slash_path, SourceStore},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
mod ddl;
mod file;
mod output;
mod rows;
mod sequences;
mod settings;
mod statement_checks;
mod statements;
mod triggers;
mod writes;
use output::{Output, Site};
use rayon::prelude::*;
pub(super) fn scan(
    root: &Path,
    options: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let embedded_enabled = CHECKS
        .iter()
        .any(|check| *check != super::TRIGGER_LOCK && options.mode(check) != Mode::Ignore);
    let catalog = options
        .schema_catalog_path
        .as_deref()
        .filter(|_| {
            embedded_enabled
                && files
                    .iter()
                    .any(|path| crate::codebase::dependencies::extract::is_indexable(path))
        })
        .map(|path| facts.prepared().postgres_ordering_catalog(path))
        .transpose()?;
    let triggers = triggers::Triggers::new(catalog)?;
    let all: anyhow::Result<Vec<_>> = files
        .par_iter()
        .filter_map(|path| {
            if crate::codebase::dependencies::extract::is_indexable(path) {
                if embedded_enabled {
                    Some(file::scan_file(
                        root, options, path, sources, facts, &triggers, catalog,
                    ))
                } else {
                    options.checked_files.insert(relative_slash_path(root, path));
                    None
                }
            } else if path.extension().is_some_and(|ext| ext == "sql")
                && options.mode(super::TRIGGER_LOCK) != Mode::Ignore
                && path
                    .strip_prefix(root)
                    .is_ok_and(|relative| options.trigger_sql.is_match(relative))
            {
                Some(triggers::trigger_file(
                    root, options, path, sources, facts,
                ))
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
