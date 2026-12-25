//! Mappers that the holding function runs itself, such as `Promise.all(ids.map(load))`.
//!
//! The calls inside a mapper belong to the mapper, so the holder's own call list does not
//! show them. The helper summary already knows how far a mapper runs; this module asks it
//! for each mapper the holder starts.

use super::holds::{active_client_names, active_holds, HeldCallback, ResolvedCheckout};
use super::local_sites::{callback_runs, guard_suppresses, CallbackRun};
use super::local_sites_guards::Effect;
use super::model::{ArgExpr, CallSite, FileId, PoolId};
use super::pool_use::Reach;
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;
use super::{TARGET_EXTERNAL_CALL, TARGET_HELD_POOL_QUERY};
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use rustc_hash::{FxHashMap, FxHashSet};

const MSG_MAPPER_POOL: &str = "This callback queries or connects on the held pool while a client from that pool is checked out. Use the checked-out client in the callback, or run it after the client is released.";
const MSG_MAPPER_EXTERNAL: &str = "This callback performs an external call while a pooled client is checked out. Move the external call outside the transaction or release the client first.";

/// The function that `ids.map(f)` or `Array.from(ids, f)` runs for each item.
pub(super) fn mapper_callback(site: &CallSite) -> Option<&ArgExpr> {
    let ArgExpr::Member(receiver, method) = &site.callee_expr else {
        return None;
    };
    match (receiver.as_ref(), method.as_str()) {
        (_, "map") => site.arguments.first(),
        (ArgExpr::Local { scope: 0, name }, "from") if name == "Array" => site.arguments.get(1),
        _ => None,
    }
}

pub(super) struct Holder<'a> {
    pub(super) file: FileId,
    pub(super) callbacks: &'a FxHashMap<u32, HeldCallback>,
    pub(super) checkouts: &'a [ResolvedCheckout],
}

impl Holder<'_> {
    /// The findings for the mappers `site` runs. `joined` says that the holder waits for `site`.
    /// `reported` holds the mapper calls already reported, because `Promise.all([a].map(f))`
    /// and its inner `[a].map(f)` both run `f`.
    pub(super) fn mapper_hits(
        &self,
        pools: &PoolResolver<'_>,
        summaries: &mut SummaryIndex<'_>,
        (site, joined): (&CallSite, bool),
        reported: &mut FxHashSet<(u32, &'static str)>,
        usage: Option<&AllowUsage>,
    ) -> Vec<(&'static str, &'static str)> {
        let in_callback = site
            .caller_id
            .is_some_and(|id| self.callbacks.contains_key(&id));
        let waited = site.awaited || (in_callback && site.callback_join);
        let mut hits = Vec::new();
        for run in callback_runs(pools, self.file, site, waited) {
            for (target, body) in self.run_hits(pools, summaries, (site, joined), run, usage) {
                let new = run
                    .mapper
                    .is_some_and(|mapper| reported.insert((mapper.end, target)));
                // Two mappers of one chain are one finding at `site`.
                if new && !hits.contains(&(target, body)) {
                    hits.push((target, body));
                }
            }
        }
        hits
    }

    fn run_hits(
        &self,
        pools: &PoolResolver<'_>,
        summaries: &mut SummaryIndex<'_>,
        (site, joined): (&CallSite, bool),
        run: CallbackRun<'_>,
        usage: Option<&AllowUsage>,
    ) -> Vec<(&'static str, &'static str)> {
        let in_callback = site
            .caller_id
            .is_some_and(|id| self.callbacks.contains_key(&id));
        let Some(mapper) = run.mapper else {
            return Vec::new();
        };
        // A mapper started before the checkout queued its queries ahead of it.
        let (started_held, started_pools) = active_holds(mapper, self.callbacks, self.checkouts);
        if !started_held {
            return Vec::new();
        }
        let effects = summaries.callback_summary(run);
        let file = pools.project.file(self.file);
        let mut guarded = |effect, pool: Option<PoolId>| {
            run.target.file == self.file
                && !in_callback
                && guard_suppresses(
                    file,
                    site,
                    run.target,
                    &active_client_names(site, self.checkouts, pool),
                    self.checkouts,
                    summaries,
                    effect,
                )
        };
        let mut hits = Vec::new();
        let reach = Reach::callback(self.file, run.target, site, run.mapper);
        let (_, held_pools) = active_holds(site, self.callbacks, self.checkouts);
        if held_pools.iter().any(|&pool| {
            started_pools.contains(&pool)
                && effects
                    .queries(pools, reach, pool)
                    .any(|queried| !guarded(Effect::Pool(queried), Some(pool)))
        }) {
            hits.push((TARGET_HELD_POOL_QUERY, MSG_MAPPER_POOL));
        }
        if joined {
            if effects.has_external_call && !guarded(Effect::External, None) {
                hits.push((TARGET_EXTERNAL_CALL, MSG_MAPPER_EXTERNAL));
            } else if let Some(usage) = usage {
                for index in effects.allowed_external_calls {
                    if !guarded(Effect::AllowedExternal(index), None) {
                        usage.mark(index);
                    }
                }
            }
        }
        hits
    }
}
