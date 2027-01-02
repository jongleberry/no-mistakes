//! Only the declaration that supplied a lock may lend it a reason. Keep the
//! initializer range so neighbouring exports never share a line-based waiver.
use super::comment::ReasonStatus;
use super::comments_index::{CommentIndex, LockSites};
use no_mistakes_postgres_engine::fx::FxHashMap;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_rule_kernel::source_access::{reread_source, RuleSources};
use std::ops::Range;
use std::path::{Path, PathBuf};

type FragmentReason = (Range<usize>, ReasonStatus);

#[derive(Default)]
pub struct FragmentReasons(FxHashMap<PathBuf, Vec<FragmentReason>>);

impl FragmentReasons {
    pub fn record(
        &mut self,
        path: &Path,
        sources: &dyn RuleSources,
        syntax: &LockReasonSyntax,
        spans: &[(u32, u32)],
        marker: &str,
    ) {
        if spans.is_empty() || syntax.fragment_exports.is_empty() {
            return;
        }
        let Some(source) = reread_source(sources, path) else {
            return;
        };
        let index =
            CommentIndex::for_ts(&source, syntax, spans, &LockSites::default()).with_marker(marker);
        let reasons: Vec<_> = syntax
            .fragment_exports
            .iter()
            .filter_map(|&(start, end)| {
                let status = index.status_at(start);
                (status != ReasonStatus::Absent).then_some((start as usize..end as usize, status))
            })
            .collect();
        if !reasons.is_empty() {
            self.0.insert(path.to_owned(), reasons);
        }
    }

    pub(super) fn at(&self, path: &Path, offset: usize) -> ReasonStatus {
        self.0
            .get(path)
            .and_then(|entries| entries.iter().find(|(range, _)| range.contains(&offset)))
            .map_or(ReasonStatus::Absent, |(_, status)| *status)
    }
}
