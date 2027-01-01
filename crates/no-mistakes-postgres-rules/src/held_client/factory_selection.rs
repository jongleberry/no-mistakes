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
        let (Some((outer_file, outer)), Some(owner)) = (caller, site.caller_id) else {
            return Self::explicit(pools.held_pool(file, site.caller_id, arg));
        };
        let ExprResolution::Param(mut index) = pools.resolve_expr(file, Some(owner), arg) else {
            return Self::explicit(pools.held_pool(file, Some(owner), arg));
        };
        let defaults = &pools.project.file(file).parameter_defaults;
        loop {
            if outer.spread_at.is_some_and(|spread| spread <= index) {
                return Self::Unknown;
            }
            if let Some(value) = outer.arguments.get(index) {
                if !matches!(value, ArgExpr::Undefined) {
                    return Self::explicit(pools.held_pool(outer_file, outer.caller_id, value));
                }
            }
            let Some(default) = defaults.get(&(owner, index)) else {
                return Self::Default;
            };
            if matches!(default, ArgExpr::Undefined) {
                return Self::Default;
            }
            // A default can read an earlier parameter. Its identity comes from
            // the caller, even when the helper declares it as a typed Pool.
            match pools.resolve_expr(file, Some(owner), default) {
                ExprResolution::Param(earlier) if earlier < index => index = earlier,
                ExprResolution::Pool(pool) => return Self::Explicit(pool),
                _ => return Self::Unknown,
            }
        }
    }
}
