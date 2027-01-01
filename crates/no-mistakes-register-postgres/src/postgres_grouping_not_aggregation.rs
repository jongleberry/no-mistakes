use crate::postgres::SchemaCatalog;
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::rules::{PostgresFindings, VariantFindingDedup};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_postgres_rules::grouping_not_aggregation::evaluate_statements;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_postgres_rules::grouping_not_aggregation::RuleOptions as Options;
pub use no_mistakes_postgres_rules::grouping_not_aggregation::RULE_ID;
pub(crate) use no_mistakes_postgres_rules::grouping_not_aggregation::{
    compile_options, CompiledOptions,
};

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let results: Result<Vec<PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            let opts = compile_options(&opts)?;
            if opts.schema_catalog_path.trim().is_empty() {
                return Ok(PostgresFindings::default());
            }
            let allow_rust = config.effective_rule_analysis(rule)?.effort
                != no_mistakes_core::config::v2::Effort::Low;
            let files = super::selected_rule_files(root, config, rule, all_files)?;
            let sql_paths = crate::postgres::postgres_sql_paths(root, &files, &opts.schema)?;
            let sql = no_mistakes_core::codebase::check_facts::PathMembership::new(&sql_paths);
            let files = files
                .into_iter()
                .filter(|path| {
                    let rel = relative_slash_path(root, path);
                    opts.includes(
                        &rel,
                        sql.contains(path),
                        no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                            || (allow_rust
                                && crate::postgres::prepared::rust_sql::supports(
                                    path,
                                    &opts.embedded,
                                )),
                    )
                })
                .collect::<Vec<_>>();
            scan(root, &opts, &files, sources, facts)
        })
        .collect();
    Ok(results?
        .into_iter()
        .flatten()
        .collect::<PostgresFindings>()
        .finish())
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<PostgresFindings> {
    let catalog = facts.postgres_schema_catalog(&opts.schema_catalog_path)?;
    let results: Vec<_> = files
        .par_iter()
        .map(|path| scan_file(root, opts, path, sources, facts, catalog))
        .collect();
    let findings: Result<Vec<_>> = results.into_iter().collect();
    Ok(findings?.into_iter().flatten().collect())
}

fn scan_file(
    root: &Path,
    opts: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    catalog: &SchemaCatalog,
) -> Result<PostgresFindings> {
    let mut findings = PostgresFindings::default();
    let mut dedup = VariantFindingDedup::for_root(root, sources);
    let file = relative_slash_path(root, path);
    let profile = (!file.ends_with(".sql")).then_some(&opts.embedded);
    let statements = match facts.postgres_statements(path, profile) {
        Ok(value) => value,
        Err(_) if profile.is_none() && facts.postgres().sql_source_not_found(path) => {
            return Ok(findings)
        }
        Err(error) => return Err(error),
    };
    let source = sources.read_source_path(path)?;
    for item in evaluate_statements(statements, path, &file, &source, sources, catalog)? {
        dedup.push_merged(
            &mut findings,
            &statements[item.statement_index],
            item.site,
            Some(&source),
            item.finding,
        );
    }
    Ok(findings)
}

#[cfg(test)]
mod tests;
