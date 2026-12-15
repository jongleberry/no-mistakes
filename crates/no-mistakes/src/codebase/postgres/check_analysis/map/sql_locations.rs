use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::SqlObligationVerdict;
use std::path::{Path, PathBuf};

pub(crate) fn resolve_verdict_path(
    facts: &CheckFactMap,
    root: &Path,
    verdict: &SqlObligationVerdict,
) -> PathBuf {
    let has_file = |path: &Path| {
        facts.ts.contains_key(path)
            || (crate::codebase::postgres::supports_non_ts_sql(path, &verdict.profile)
                && facts
                    .postgres()
                    .non_ts_embedded
                    .contains_key(&(path.to_path_buf(), verdict.profile.clone())))
    };
    no_mistakes_postgres_engine::check_analysis::resolve_verdict_path(root, &verdict.file, has_file)
}

impl CheckFactMap {
    pub(crate) fn resolve_verdict_path(
        &self,
        root: &Path,
        verdict: &SqlObligationVerdict,
    ) -> PathBuf {
        resolve_verdict_path(self, root, verdict)
    }

    /// Internal display projection for an exactly selected low SQL application.
    /// The verdict's original identity and public serialized span stay unchanged.
    #[doc(hidden)]
    pub fn prepared_low_sql_display_line(
        &self,
        root: &Path,
        verdict: &SqlObligationVerdict,
    ) -> Option<usize> {
        let application = verdict.application.as_ref()?;
        let path = resolve_verdict_path(self, root, verdict);
        let syntax = &self.ts.get(&path)?.postgres().sql_identifier_syntax;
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
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "sql_locations_tests.rs"]
mod tests;
