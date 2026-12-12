use super::super::model::ClosureGuard;
use super::{ArgExpr, CallableKey, PoolId, SummaryIndex};
use rustc_hash::FxHashSet;

impl SummaryIndex<'_> {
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
        let (outside, _) = self.summarize_sites(key, other, &mut FxHashSet::default());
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
