use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod coverage_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod effort_tests;
use no_mistakes_postgres_rules::no_transformed_uuid_predicates as evaluate;
mod groups;
mod low;
mod replay;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod policy_tests;
mod scan;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

pub use evaluate::RULE_ID;
pub(crate) use replay::replay_probe;
pub(crate) use no_mistakes_postgres_rules::no_transformed_uuid_predicates::{
    compile_options, CompiledOptions, Options,
};

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let observer = crate::diagnostics::current();
    let all: Result<Vec<super::PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| {
            crate::diagnostics::with_observer(observer.clone(), || {
                let opts = compile_options(&rule.try_rule_options::<Options>()?)?;
                let low_effort =
                    config.effective_rule_analysis(rule)?.effort == crate::config::v2::Effort::Low;
                let files = super::selected_rule_files(root, config, rule, all_files)?;
                let sql_paths =
                    crate::codebase::postgres::postgres_sql_paths(root, &files, &opts.schema)?;
                let files = scoped_files(root, &opts, files, &sql_paths, low_effort);
                let mut findings = if low_effort {
                    low::scan(root, &opts, &files, sources, facts, index, rule)?
                } else {
                    let view = facts.for_sql_application_with_advice(index, rule.name.as_deref());
                    scan::scan(root, &opts, &files, sources, &view)?
                };
                if let Some(message) = &rule.message {
                    for located in &mut findings.0 {
                        located.finding.message = with_message(Some(message), std::mem::take(&mut located.finding.message));
                    }
                }
                Ok(findings)
            })
        })
        .collect();
    Ok(all?
        .into_iter()
        .flatten()
        .collect::<super::PostgresFindings>()
        .finish())
}
/// The SQL files and application files this application reads.
fn scoped_files(
    root: &Path,
    opts: &CompiledOptions,
    files: Vec<PathBuf>,
    sql_paths: &[PathBuf],
    low_effort: bool,
) -> Vec<PathBuf> {
    let sql_files = crate::codebase::check_facts::PathMembership::new(sql_paths);
    files
        .into_iter()
        .filter(|path| {
            let rel = crate::codebase::ts_source::relative_slash_path(root, path);
            (opts.exclude.is_empty() || !opts.exclude.is_match(&rel))
                && (sql_files.contains(path)
                    || ((crate::codebase::dependencies::extract::is_indexable(path)
                        || (!low_effort
                            && crate::codebase::postgres::supports_non_ts_sql(
                                path,
                                &opts.embedded,
                            )))
                        && (opts.include.is_empty() || opts.include.is_match(&rel))))
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod cache_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod low_contract_tests;
