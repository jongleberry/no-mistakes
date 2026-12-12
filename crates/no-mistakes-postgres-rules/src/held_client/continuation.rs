use super::super::model::ClosureGuard;
use super::{ArgExpr, CallableKey, CallableSummary, PoolId, SummaryIndex};
use rustc_hash::FxHashSet;

impl SummaryIndex<'_> {
    pub(in super::super) fn before_release(
        &mut self,
        key: CallableKey,
        offsets: &[u32],
    ) -> CallableSummary {
        let sites: Vec<_> = self
            .calls_by_callable
            .get(&key)
            .into_iter()
            .flatten()
            .filter(|site| !offsets.contains(&site.offset))
            .copied()
            .collect();
        self.summarize_sites(key, sites, true, &mut FxHashSet::default())
            .0
    }

    /// A captured release inside a continuation only protects that continuation.
    /// Check the promise receiver and every other helper call independently.
    pub(in super::super) fn continuation_releases(
        &mut self,
        key: CallableKey,
        guard: &ClosureGuard,
        pool: Option<PoolId>,
    ) -> bool {
        let Some(sites) = self.calls_by_callable.get(&key) else {
            return false;
        };
        let mut matched = false;
        let other = sites.iter().copied().filter(|site| {
            let continuation = site.awaited
                && matches!(&site.callee_expr, ArgExpr::Member(_, method) if matches!(method.as_str(), "then" | "catch" | "finally"))
                && matches!(site.arguments.first(), Some(ArgExpr::Callable(id)) if *id == guard.owner);
            matched |= continuation;
            !continuation
        }).collect();
        if !matched {
            return false;
        }
        let (outside, _) = self.summarize_sites(key, other, true, &mut FxHashSet::default());
        let inside = self.before_release(
            CallableKey {
                file: key.file,
                callable_id: guard.owner,
            },
            &guard.after_release,
        );
        match pool {
            Some(id) => !outside.queried_pools.contains(&id) && !inside.queried_pools.contains(&id),
            None => !outside.has_external_call && !inside.has_external_call,
        }
    }
}
