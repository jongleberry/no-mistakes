use super::{reexports, CallableId, FileEnv, FxHashSet, ResolvedApi, ValueExpression};

pub(super) fn callback_publishes<'a>(
    env: &FileEnv<'a>,
    mut argument: &'a ValueExpression,
    pending: &mut Vec<CallableId>,
) -> bool {
    let mut aliases = FxHashSet::default();
    loop {
        match reexports::resolve_imported_expr(env, argument) {
            Some(ResolvedApi::Target(..)) => return true,
            Some(ResolvedApi::Unanalyzable) => {
                return unresolved_import_reaches_publisher(env, argument);
            }
            Some(ResolvedApi::Other) => return false,
            None => {}
        }
        match argument {
            ValueExpression::Callable(callback) => pending.push(*callback),
            ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            } => {
                let key = (*scope, name.as_str());
                if !aliases.insert(key) || env.invalidated_locals.contains(&key) {
                    return false;
                }
                if let Some(callback) = env.local_callable(*scope, name) {
                    pending.push(callback);
                } else if let Some(bound) = env.local_bindings.get(&key) {
                    argument = bound;
                    continue;
                }
            }
            _ => {}
        }
        return false;
    }
}

pub(super) fn unresolved_import_reaches_publisher(
    env: &FileEnv<'_>,
    expr: &ValueExpression,
) -> bool {
    let mut receiver = expr;
    while let ValueExpression::Member(inner, _) = receiver {
        receiver = inner;
    }
    let ValueExpression::Named {
        name,
        scope: None | Some(0),
        ..
    } = receiver
    else {
        return false;
    };
    env.imports.get(name.as_str()).is_some_and(|binding| {
        reexports::binding_reaches_module(
            env.ctx,
            env.file,
            binding,
            &env.ctx.targets.publisher_modules,
        )
    })
}
