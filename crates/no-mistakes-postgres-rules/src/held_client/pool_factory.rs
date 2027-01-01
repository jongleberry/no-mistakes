use super::model::{ArgExpr, CallTarget, CallableKey, FileId, PoolId, ReturnExpr};
use super::pool_ctor::resolves_to_pool_ctor;
use super::pools::{ExportResolution, ExprResolution, PoolResolver};
use rustc_hash::FxHashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FactoryReturn {
    FreshPool,
    ExistingPool(PoolId),
}

pub(super) fn resolve_factory_call(
    resolver: &PoolResolver<'_>,
    file_id: FileId,
    call_offset: u32,
) -> Option<PoolId> {
    let site = resolver.calls_by_offset.get(&(file_id, call_offset))?;
    let CallTarget::RepoCallable { callee, .. } = &site.target else {
        return None;
    };
    match resolver.resolve_factory_return(*callee)? {
        FactoryReturn::FreshPool => Some(PoolId {
            file: file_id,
            construct_offset: call_offset,
        }),
        FactoryReturn::ExistingPool(pool_id) => Some(pool_id),
    }
}

impl PoolResolver<'_> {
    fn resolve_factory_return(&self, callee: CallableKey) -> Option<FactoryReturn> {
        if !self.active_factories.borrow_mut().insert(callee) {
            return None;
        }
        let result = self.resolve_factory_return_inner(callee);
        self.active_factories.borrow_mut().remove(&callee);
        result
    }

    fn resolve_factory_return_inner(&self, callee: CallableKey) -> Option<FactoryReturn> {
        let file = self.project.file(callee.file);
        if file.generator_callables.contains(&callee.callable_id) {
            return None;
        }
        let returns = file.callable_returns.get(&callee.callable_id)?;
        let mut unified: Option<FactoryReturn> = None;
        for ret in returns {
            let resolved = match ret {
                ReturnExpr::Construct(construct) => resolves_to_pool_ctor(
                    self.project,
                    self.options,
                    callee.file,
                    &construct.specifier,
                    &construct.export_path,
                    construct.target_file,
                )
                .then_some(FactoryReturn::FreshPool),
                ReturnExpr::Expr(expr) => {
                    self.resolve_return_expr(callee.file, expr, &mut FxHashSet::default())
                }
            }?;
            if unified.is_some_and(|prev| prev != resolved) {
                return None;
            }
            unified = Some(resolved);
        }
        unified
    }

    fn resolve_return_expr(
        &self,
        file_id: FileId,
        expr: &ArgExpr,
        visited_locals: &mut FxHashSet<(usize, String)>,
    ) -> Option<FactoryReturn> {
        match expr {
            ArgExpr::Local { scope, name } => {
                if *scope != 0
                    && self
                        .direct_pools
                        .contains_key(&(file_id, *scope, name.as_str()))
                {
                    return Some(FactoryReturn::FreshPool);
                }
                if *scope == 0 {
                    return match self
                        .resolve_module_binding(file_id, name, &mut FxHashSet::default())
                        .0
                    {
                        ExportResolution::Found(pool_id) => {
                            Some(FactoryReturn::ExistingPool(pool_id))
                        }
                        ExportResolution::Ambiguous | ExportResolution::Missing => None,
                    };
                }
                if visited_locals.insert((*scope, name.clone())) {
                    if let Some(target) = self.aliases.get(&(file_id, *scope, name.as_str())) {
                        return self.resolve_return_expr(file_id, target, visited_locals);
                    }
                }
                None
            }
            ArgExpr::Call(inner_offset) => {
                let site = self.calls_by_offset.get(&(file_id, *inner_offset))?;
                let CallTarget::RepoCallable { callee, .. } = &site.target else {
                    return None;
                };
                self.resolve_factory_return(*callee)
            }
            ArgExpr::Member(_, _) | ArgExpr::Field { .. } => {
                match self.resolve_expr(file_id, None, expr) {
                    ExprResolution::Pool(pool_id) => Some(FactoryReturn::ExistingPool(pool_id)),
                    _ => None,
                }
            }
            ArgExpr::Array
            | ArgExpr::Object(_)
            | ArgExpr::Callable(_)
            | ArgExpr::Undefined
            | ArgExpr::Unknown => None,
        }
    }
}
