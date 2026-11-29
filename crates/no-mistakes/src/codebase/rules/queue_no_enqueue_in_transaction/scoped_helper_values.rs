use super::{reexports, CallableId, FileEnv, FxHashSet, ResolvedApi, ValueExpression};

pub(super) fn callback_publishes<'a>(
    env: &FileEnv<'a>,
    argument: &'a ValueExpression,
    pending: &mut Vec<CallableId>,
) -> bool {
    let mut visited = FxHashSet::default();
    let mut arguments = vec![argument];
    while let Some(argument) = arguments.pop() {
        if !visited.insert(std::ptr::from_ref(argument)) {
            continue;
        }
        match reexports::resolve_imported_expr(env, argument) {
            Some(ResolvedApi::Target(..)) => return true,
            Some(ResolvedApi::Unanalyzable) => {
                if unresolved_import_reaches_publisher(env, argument) {
                    return true;
                }
                continue;
            }
            Some(ResolvedApi::Other) => continue,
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
                if env.invalidated_locals.contains(&key) {
                    continue;
                }
                if let Some(callback) = env.local_callable(*scope, name) {
                    pending.push(callback);
                } else if let Some(bound) = env
                    .file_facts
                    .value_flow
                    .callback_bindings
                    .get(scope)
                    .and_then(|bindings| bindings.get(name))
                    .or_else(|| env.local_bindings.get(&key).copied())
                {
                    arguments.push(bound);
                }
            }
            ValueExpression::Member(receiver, member) => {
                if let Some(value) = immutable_member(env, receiver, member) {
                    arguments.push(value);
                }
            }
            ValueExpression::Either(left, right)
            | ValueExpression::Nullish(left, right)
            | ValueExpression::Default(left, right) => {
                arguments.extend([right.as_ref(), left.as_ref()]);
            }
            _ => {}
        }
    }
    false
}

fn immutable_member<'a>(
    env: &FileEnv<'a>,
    receiver: &'a ValueExpression,
    member: &str,
) -> Option<&'a ValueExpression> {
    let mut receiver = receiver;
    let mut seen = FxHashSet::default();
    loop {
        let ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } = receiver
        else {
            return None;
        };
        let key = (*scope, name.as_str());
        if !seen.insert(key)
            || env.invalidated_locals.contains(&key)
            || env.has_member_write(*scope, name, member)
        {
            return None;
        }
        match env.local_bindings.get(&key).copied()? {
            ValueExpression::Object(fields, _) => return fields.get(member),
            bound => receiver = bound,
        }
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
