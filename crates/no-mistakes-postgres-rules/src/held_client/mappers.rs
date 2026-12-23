//! Mappers that the holding function runs itself, such as `Promise.all(ids.map(load))`.
//!
//! The calls inside a mapper belong to the mapper, so the holder's own call list does not
//! show them. The helper summary already knows how far a mapper runs; this module asks it
//! for each mapper the holder starts.

use super::holds::{active_client_names, active_holds, HeldCallback, ResolvedCheckout};
use super::local_sites::{callback_run, guard_suppresses};
use super::local_sites_guards::Effect;
use super::model::{CallSite, FileId, PoolId};
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;
use super::{TARGET_EXTERNAL_CALL, TARGET_HELD_POOL_QUERY};
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use rustc_hash::{FxHashMap, FxHashSet};

const MSG_MAPPER_POOL: &str = "This callback queries or connects on the held pool while a client from that pool is checked out. Use the checked-out client in the callback, or run it after the client is released.";
const MSG_MAPPER_EXTERNAL: &str = "This callback performs an external call while a pooled client is checked out. Move the external call outside the transaction or release the client first.";

pub(super) struct Holder<'a> {
    pub(super) file: FileId,
    pub(super) callbacks: &'a FxHashMap<u32, HeldCallback>,
    pub(super) checkouts: &'a [ResolvedCheckout],
}

impl Holder<'_> {
    /// The findings for the mapper `site` runs. `joined` says that the holder waits for `site`.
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
        let Some(run) = callback_run(pools, self.file, site, waited) else {
            return Vec::new();
        };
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
        let (_, held_pools) = active_holds(site, self.callbacks, self.checkouts);
        if held_pools.iter().any(|&pool| {
            started_pools.contains(&pool)
                && effects.queried_pools.contains(&pool)
                && !guarded(Effect::Pool(pool), Some(pool))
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
        hits.retain(|(target, _)| reported.insert((mapper.end, target)));
        hits
    }
}
