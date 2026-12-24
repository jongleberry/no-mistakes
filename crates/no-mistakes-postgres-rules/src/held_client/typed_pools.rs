//! Parameters whose declared type is a pool, such as `db: Pool`.
//!
//! `resolve_expr` keeps returning `Param` for them, because helper summaries follow the
//! argument that a caller passes. The held side asks `held_pool` which pool is held or
//! queried here, and falls back to the parameter's own identity.

use super::holds::{HeldCallback, ResolvedCheckout};
use super::model::{
    ArgExpr, CallSite, FileId, ImportBinding, ImportKind, PoolId, ProjectProjection, TypedParameter,
};
use super::options::CompiledOptions;
use super::pool_ctor::resolves_to_pool_ctor;
use super::pools::{ExprResolution, PoolResolver};
use rustc_hash::{FxHashMap, FxHashSet};

/// Typed pool parameters by declaring scope and name. `None` has no identity left.
pub(super) type TypedPools<'a> = FxHashMap<(FileId, usize, &'a str), Option<PoolId>>;

pub(super) fn build<'a>(
    project: &'a ProjectProjection,
    options: &CompiledOptions,
) -> TypedPools<'a> {
    let mut typed = TypedPools::default();
    // One walk through the re-exports for each name that a target is asked for.
    let mut known = FxHashMap::default();
    for (idx, file) in project.files.iter().enumerate() {
        let file_id = FileId(idx as u32);
        for (ordinal, param) in file.typed_parameters.iter().enumerate() {
            let Some((import, path)) = type_export(project, file_id, &param.type_name) else {
                continue;
            };
            let key = (import.target_file, import.specifier.as_str(), path);
            let pooled = *known
                .entry(key)
                .or_insert_with_key(|(target, specifier, path)| {
                    resolves_to_pool_ctor(project, options, file_id, specifier, path, *target)
                });
            if pooled {
                // Counted down from the end of the offset space, so that a parameter
                // never shares a key with a `new Pool` at a real offset.
                let pool = PoolId {
                    file: file_id,
                    construct_offset: u32::MAX - ordinal as u32,
                };
                let TypedParameter { scope, name, .. } = param;
                typed.insert(
                    (file_id, *scope, name.as_str()),
                    (!param.reassigned).then_some(pool),
                );
            }
        }
    }
    typed
}

/// Whether `Pool`, or `pg.Pool`, names the pool class of a pool module.
pub(super) fn names_pool(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    type_name: &str,
) -> bool {
    type_export(project, file_id, type_name).is_some_and(|(import, path)| {
        resolves_to_pool_ctor(
            project,
            options,
            file_id,
            &import.specifier,
            &path,
            import.target_file,
        )
    })
}

/// The import behind a type name, with the export path that `new Pool()` or
/// `new pg.Pool()` would have.
fn type_export<'a>(
    project: &'a ProjectProjection,
    file_id: FileId,
    type_name: &str,
) -> Option<(&'a ImportBinding, String)> {
    let (root, member) = type_name
        .split_once('.')
        .map_or((type_name, None), |(root, member)| (root, Some(member)));
    let file = project.file(file_id);
    let import = file
        .imports
        .get(root)
        .or_else(|| file.type_imports.get(root))?;
    let path = match (import.kind, member) {
        (ImportKind::Namespace, Some(member)) => member.to_owned(),
        (ImportKind::Namespace, None) => return None,
        (_, Some(member)) => format!("{}.{member}", import.imported),
        (_, None) => import.imported.clone(),
    };
    Some((import, path))
}

impl PoolResolver<'_> {
    /// The pool that is held or queried through `expr`.
    pub(super) fn held_pool(
        &self,
        file_id: FileId,
        caller_id: Option<u32>,
        expr: &ArgExpr,
    ) -> Option<PoolId> {
        match self.resolve_expr(file_id, caller_id, expr) {
            ExprResolution::Pool(pool_id) => Some(pool_id),
            ExprResolution::Param(_) | ExprResolution::Other => {
                self.typed_pool(file_id, expr).flatten()
            }
        }
    }

    /// The pools a hold on `expr` covers, or `None` when `expr` is not known to be a pool.
    /// A typed pool that lost its identity holds no pool in particular.
    pub(super) fn held_pools(
        &self,
        file_id: FileId,
        caller_id: Option<u32>,
        expr: &ArgExpr,
    ) -> Option<Vec<PoolId>> {
        match self.held_pool(file_id, caller_id, expr) {
            Some(pool_id) => Some(vec![pool_id]),
            None => self.typed_pool(file_id, expr).map(|_| Vec::new()),
        }
    }

    fn is_typed_pool(&self, pool: PoolId) -> bool {
        self.typed.values().any(|typed| *typed == Some(pool))
    }

    /// Whether `site` is held through typed parameters and nothing else.
    pub(super) fn only_typed_hold(
        &self,
        site: &CallSite,
        held: &[PoolId],
        callbacks: &FxHashMap<u32, HeldCallback>,
        checkouts: &[ResolvedCheckout],
    ) -> bool {
        if !held.is_empty() {
            return held.iter().all(|&pool| self.is_typed_pool(pool));
        }
        // A checkout of no pool in particular is a typed parameter that was assigned
        // again. A factory or a callback hold may be empty for other reasons.
        !site.caller_id.is_some_and(|id| callbacks.contains_key(&id))
            && checkouts
                .iter()
                .filter(|c| c.owner == site.caller_id)
                .filter(|c| (c.hold_start..c.hold_end).contains(&site.offset))
                .all(|c| !c.is_factory && c.pools.is_empty())
    }

    /// The typed parameter behind `expr`, through immutable aliases.
    fn typed_pool<'e>(&'e self, file_id: FileId, mut expr: &'e ArgExpr) -> Option<Option<PoolId>> {
        let mut visited = FxHashSet::default();
        while let ArgExpr::Local { scope, name } = expr {
            let key = (file_id, *scope, name.as_str());
            if let Some(&pool) = self.typed.get(&key) {
                return Some(pool);
            }
            if !visited.insert((*scope, name.as_str())) {
                break;
            }
            expr = self.aliases.get(&key)?;
        }
        None
    }
}
