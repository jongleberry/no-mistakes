use super::RuleFinding;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
pub(crate) use no_mistakes_postgres_rules::no_duplicate_keyed_lookups::compile_selection as compile_options;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod scan;

use no_mistakes_postgres_rules::no_duplicate_keyed_lookups as evaluator;
pub(crate) use no_mistakes_postgres_rules::no_duplicate_keyed_lookups::Options;
pub use no_mistakes_postgres_rules::no_duplicate_keyed_lookups::RULE_ID;
super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let observer = no_mistakes_core::diagnostics::current();
    let all: Result<Vec<super::PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| {
            no_mistakes_core::diagnostics::with_observer(observer.clone(), || {
                let opts: Options = rule.try_rule_options()?;
                let compiled = compile_options(&opts)?;
                let allow_rust = config.effective_rule_analysis(rule)?.effort
                    != no_mistakes_core::config::v2::Effort::Low;
                let files = super::selected_rule_files(root, config, rule, all_files)?;
                let sql_paths =
                    crate::postgres::postgres_sql_paths(root, &files, &compiled.schema)?;
                let sql = no_mistakes_core::codebase::check_facts::PathMembership::new(&sql_paths);
                let files: Vec<PathBuf> = files
                    .into_iter()
                    .filter(|path| {
                        compiled.includes(
                            &relative_slash_path(root, path),
                            sql.contains(path),
                            no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                                || (allow_rust
                                    && crate::postgres::prepared::rust_sql::supports(
                                        path,
                                        &compiled.policy.embedded,
                                    )),
                        )
                    })
                    .collect();
                let view = facts.for_sql_application_with_advice(index, rule.name.as_deref());
                let mut findings = scan::scan(
                    root,
                    &compiled.policy,
                    &files,
                    &view as &dyn SqlFactContext,
                    sources,
                )?;
                if let Some(message) = &rule.message {
                    for located in &mut findings.0 {
                        located.finding.message = with_message(
                            Some(message),
                            std::mem::take(&mut located.finding.message),
                        );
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

#[cfg(test)]
mod tests;
