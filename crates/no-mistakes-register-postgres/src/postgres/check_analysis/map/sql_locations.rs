use crate::postgres::SqlObligationVerdict;
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use std::path::{Path, PathBuf};

pub(crate) fn resolve_verdict_path(
    facts: &CheckFactMap,
    root: &Path,
    verdict: &SqlObligationVerdict,
) -> PathBuf {
    let has_file = |path: &Path| {
        facts.ts.contains_key(path)
            || (crate::postgres::supports_non_ts_sql(path, &verdict.profile)
                && facts
                    .postgres()
                    .non_ts_embedded
                    .contains_key(&(path.to_path_buf(), verdict.profile.clone())))
    };
    no_mistakes_postgres_engine::check_analysis::resolve_verdict_path(root, &verdict.file, has_file)
}

/// Internal display projection for an exactly selected low SQL application.
/// The verdict's original identity and public serialized span stay unchanged.
pub(in super::super) fn prepared_low_sql_display_line(
    facts: &CheckFactMap,
    root: &Path,
    verdict: &SqlObligationVerdict,
) -> Option<usize> {
    let application = verdict.application.as_ref()?;
    let path = resolve_verdict_path(facts, root, verdict);
    let syntax = &facts.ts.get(&path)?.postgres().sql_identifier_syntax;
    if !syntax
        .low_applications
        .iter()
        .any(|(profile, rule, index)| {
            profile == &verdict.profile && rule == &verdict.rule && *index == application.index
        })
    {
        return None;
    }
    let calls = &syntax
        .profiles
        .iter()
        .find(|(profile, _)| profile == &verdict.profile)?
        .1;
    let index = calls
        .binary_search_by_key(&verdict.span, |call| call.span)
        .ok()?;
    Some(calls[index].line as usize)
}

#[cfg(test)]
#[path = "sql_locations_tests.rs"]
mod tests;
