use super::holds::Alias;
use super::model::{ArgExpr, CallSite, CallableKey, FileProjection, PoolId};
use super::summaries::CallableSummary;

#[derive(Clone, Copy)]
pub(super) enum Effect {
    Pool(PoolId),
    External,
    AllowedExternal(usize),
}

impl Effect {
    pub(super) fn present(self, summary: &CallableSummary) -> bool {
        match self {
            Self::Pool(pool) => summary.queried_pools.iter().any(|used| used.pool == pool),
            Self::External => summary.has_external_call,
            Self::AllowedExternal(index) => summary.allowed_external_calls.contains(&index),
        }
    }
}

pub(super) fn guard_suppresses(
    file: &FileProjection,
    site: &CallSite,
    callee: CallableKey,
    names: &[Vec<Alias>],
    checkouts: &[super::holds::ResolvedCheckout],
    summaries: &mut super::summaries::SummaryIndex<'_>,
    effect: Effect,
) -> bool {
    !names.is_empty()
        && names.iter().all(|aliases| {
            file.closure_guards.iter().any(|guard| {
                if let Some((call, connect)) = guard.requires_checkout {
                    if call != site.offset
                        || guard.owner != callee.callable_id
                        || !checkouts.iter().any(|held| {
                            held.owner == site.caller_id
                                && held.connect_offset == connect
                                && (held.hold_start..held.hold_end).contains(&call)
                        })
                    {
                        return false;
                    }
                }
                if guard.owner != callee.callable_id {
                    return guard.parameter.is_none()
                        && releases_closed_over(aliases, &guard.name, guard.name_scope)
                        && summaries.continuation_releases(callee, guard, effect);
                }
                let released = match guard.parameter {
                    Some(index) => {
                        if index < site.bound_count
                            || site.spread_at.is_some_and(|spread| spread <= index)
                        {
                            return false;
                        }
                        let arg =
                            guard
                                .properties
                                .iter()
                                .fold(site.arguments.get(index), |arg, key| match arg {
                                    Some(ArgExpr::Object(fields)) => fields.get(key),
                                    _ => None,
                                });
                        let Some(ArgExpr::Local { name, .. }) = arg else {
                            return false;
                        };
                        name
                    }
                    None => &guard.name,
                };
                if guard.parameter.is_some() {
                    if !aliases
                        .iter()
                        .any(|(name, _, hidden)| !hidden && name == released)
                    {
                        return false;
                    }
                } else if !releases_closed_over(aliases, released, guard.name_scope) {
                    return false;
                }
                !effect.present(&summaries.before_release(callee, guard))
            })
        })
}

// A closed-over release credits a checkout only when the released name resolves
// to the same lexical binding as the checkout alias. Scope ids are per file and
// both sides come from the same file's extraction. When either side is
// unresolved (a switch-case checkout, an import or a global) the guard cannot
// tie the release to the checkout, so it credits nothing and the finding stays.
fn releases_closed_over(aliases: &[Alias], released: &str, released_scope: Option<usize>) -> bool {
    aliases.iter().any(|(name, scope, _)| {
        name == released
            && matches!((scope, released_scope), (Some(alias), Some(guard)) if *alias == guard)
    })
}
