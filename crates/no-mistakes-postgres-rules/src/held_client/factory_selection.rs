use super::model::{ArgExpr, CallSite, CallTarget, CallableKey, FileId, PoolId};
use super::pools::{ExprResolution, PoolResolver};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Selection {
    Default,
    Explicit(PoolId),
    Unknown,
}

#[derive(Clone, Copy)]
pub(super) struct FactoryCall {
    pub(super) declaration: CallableKey,
    pub(super) selection: Selection,
}

impl FactoryCall {
    pub(super) fn from_site(
        site: &CallSite,
        slot: Option<usize>,
        resolve: impl FnOnce(&ArgExpr) -> Selection,
    ) -> Option<Self> {
        let CallTarget::RepoCallable { callee, .. } = site.target else {
            return None;
        };
        let selection = if let Some(index) = slot {
            // An unknown prefix already has a diagnostic at the factory call.
            if site.spread_at.is_some_and(|spread| spread <= index) {
                return None;
            }
            match site.arguments.get(index) {
                None | Some(ArgExpr::Undefined) => Selection::Default,
                Some(arg) => resolve(arg),
            }
        } else if site.spread_at == Some(0) {
            return None;
        } else if site.arguments.is_empty() && site.spread_at.is_none() {
            Selection::Default
        } else {
            Selection::Unknown
        };
        Some(Self {
            declaration: callee,
            selection,
        })
    }
}

impl Selection {
    pub(super) fn explicit(pool: Option<PoolId>) -> Self {
        pool.map_or(Self::Unknown, Self::Explicit)
    }

    /// A helper can pass its own argument straight through to the factory.
    /// Resolve the caller's value in the caller's file, even for imported helpers.
    pub(super) fn argument(
        pools: &PoolResolver<'_>,
        file: FileId,
        site: &CallSite,
        arg: &ArgExpr,
        caller: Option<(FileId, &CallSite)>,
    ) -> Self {
        if let Some((outer_file, outer)) = caller {
            if let ExprResolution::Param(i) = pools.resolve_expr(file, site.caller_id, arg) {
                if outer.spread_at.is_some_and(|spread| spread <= i) {
                    return Self::Unknown;
                }
                return match outer.arguments.get(i) {
                    None | Some(ArgExpr::Undefined) => {
                        let default = site.caller_id.and_then(|owner| {
                            pools.project.file(file).parameter_defaults.get(&(owner, i))
                        });
                        match default {
                            None | Some(ArgExpr::Undefined) => Self::Default,
                            Some(value) => {
                                Self::explicit(pools.held_pool(file, site.caller_id, value))
                            }
                        }
                    }
                    Some(value) => {
                        Self::explicit(pools.held_pool(outer_file, outer.caller_id, value))
                    }
                };
            }
        }
        Self::explicit(pools.held_pool(file, site.caller_id, arg))
    }
}
