use super::super::model::ClosureGuard;
use super::{ArgExpr, CallableKey, CallableSummary, PoolId, SummaryIndex};
use rustc_hash::FxHashSet;

impl SummaryIndex<'_> {
    pub(in super::super) fn before_release(
        &mut self,
        key: CallableKey,
        guard: &ClosureGuard,
    ) -> CallableSummary {
        let sites: Vec<_> = self
            .calls_by_callable
            .get(&key)
            .into_iter()
            .flatten()
            .filter(|site| !guard.after_release.contains(&site.offset))
            .copied()
            .collect();
        self.summarize_sites(
            key,
            sites,
            true,
            guard.immediate_call,
            &mut FxHashSet::default(),
        )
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
        let (outside, _) = self.summarize_sites(key, other, true, None, &mut FxHashSet::default());
        let inside = self.before_release(
            CallableKey {
                file: key.file,
                callable_id: guard.owner,
            },
            guard,
        );
        match pool {
            Some(id) => !outside.queried_pools.contains(&id) && !inside.queried_pools.contains(&id),
            None => !outside.has_external_call && !inside.has_external_call,
        }
    }
}

// Race and any may settle without waiting for the mapped promise. Both
// the combinator and its underlying mapper appear as independent call sites.
impl<'a> SummaryIndex<'a> {
    pub(super) fn partial_joins(
        &self,
        key: CallableKey,
        sites: &[&'a super::CallSite],
    ) -> FxHashSet<u32> {
        let mut offsets = FxHashSet::default();
        for site in sites {
            let ArgExpr::Member(receiver, method) = &site.callee_expr else {
                continue;
            };
            if !site.awaited || !matches!(method.as_str(), "race" | "any") {
                continue;
            }
            let resolve =
                |arg: &'a ArgExpr| super::super::local_sites::argument(self.pools, key.file, arg);
            if matches!(resolve(receiver), ArgExpr::Local { scope: 0, name } if name == "Promise") {
                if let Some(ArgExpr::Call(offset)) = site.arguments.first().map(resolve) {
                    offsets.extend([site.offset, *offset]);
                }
            }
        }
        offsets
    }
}
