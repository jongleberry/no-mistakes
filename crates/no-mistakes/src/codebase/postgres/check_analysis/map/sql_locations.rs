use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::SqlObligationVerdict;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

/// Resolve `verdict.file` against `root` by file identity: prefer the exact
/// host-native path when prepared facts exist for it (preserving literal `\`
/// characters in POSIX filenames), and fall back to portable `RepoPath`
/// normalization only when no prepared file exists at the native path.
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
    let native = crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_native_path(
        root,
        Path::new(&verdict.file),
    ));
    if has_file(&native) {
        return native;
    }
    let portable = crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        root,
        &verdict.file,
    ));
    if portable != native && has_file(&portable) {
        portable
    } else {
        native
    }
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
