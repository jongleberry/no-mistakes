use super::super::{self as rules, Result, RuleFinding};
use crate::codebase::{check_facts::CheckFactMap, ts_source::SourceStore};
use crate::config::v2::NoMistakesConfig;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
mod prepared_schema;
mod statement_policy;

pub(super) fn run(
    rule_id: &str,
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
    scope: statement_policy::Scope<'_>,
) -> Option<Result<Vec<RuleFinding>>> {
    if rule_id != rules::POSTGRES_SQL_STATEMENT_POLICY {
        return None;
    }
    let result = statement_policy::run(root, config, files, sources, facts, scope);
    Some(result.and_then(|mut findings| {
        if crate::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS.contains(&rule_id) {
            if let Some(facts) = facts {
                findings.extend(
                    crate::codebase::rules::postgres_undeclared_executors::check(
                        root, config, rule_id, files, facts,
                    )?,
                );
            }
            findings.extend(crate::codebase::rules::postgres_unmatched_executors::check(
                root, config, rule_id, files, sources, facts,
            )?);
            findings.sort();
        }
        Ok(findings)
    }))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
