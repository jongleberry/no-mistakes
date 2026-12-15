use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod low;
mod scan;

pub use no_mistakes_postgres_rules::no_offset::RULE_ID;

use scan::scan;

pub(crate) use no_mistakes_postgres_rules::no_offset::{compile_options, CompiledOptions, Options};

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
            crate::diagnostics::with_observer(
                observer.clone(),
                || -> Result<super::PostgresFindings> {
                    let opts: Options = rule.try_rule_options()?;
                    let compiled = compile_options(&opts)?;
                    let files = super::selected_rule_files(root, config, rule, all_files)?;
                    let sql_paths = crate::codebase::postgres::postgres_sql_paths(
                        root,
                        &files,
                        &compiled.schema,
                    )?;
                    let sql = crate::codebase::check_facts::PathMembership::new(&sql_paths);
                    let files: Vec<PathBuf> = files
                        .into_iter()
                        .filter(|path| {
                            compiled.includes(
                                &relative_slash_path(root, path),
                                sql.contains(path),
                                crate::codebase::postgres::supports_non_ts_sql,
                            )
                        })
                        .collect();
                    let view = facts.for_sql_application(index, rule.name.as_deref());
                    if config.effective_rule_analysis(rule)?.effort
                        == crate::config::v2::Effort::Low
                    {
                        let files = files
                            .into_iter()
                            .filter(|path| {
                                !crate::codebase::postgres::supports_non_ts_sql(
                                    path,
                                    &compiled.embedded,
                                )
                            })
                            .collect::<Vec<_>>();
                        return low::scan(root, &compiled, &files, facts, index, rule, sources);
                    }
                    scan(
                        root,
                        &compiled,
                        &files,
                        view.as_ref()
                            .map_or(facts as &dyn SqlFactContext, |view| view),
                        sources,
                    )
                },
            )
        })
        .collect();
    let findings: super::PostgresFindings = all?.into_iter().flatten().collect();
    Ok(findings.finish())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod sql_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod followup_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod review_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod unanalyzable_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod verdict_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod effort_tests;
