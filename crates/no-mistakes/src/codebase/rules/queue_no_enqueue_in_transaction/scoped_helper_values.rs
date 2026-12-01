use super::{reexports, CallableId, FileEnv, FxHashSet, ResolvedApi, ValueCall, ValueExpression};

pub(in super::super::super) fn callback_publishes<'a>(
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
                if let Some(callback) = env
                    .local_callable(*scope, name)
                    .filter(|_| !env.invalidated_locals.contains(&key))
                {
                    pending.push(callback);
                } else if let Some(bound) = callback_binding(env, *scope, name) {
                    arguments.push(bound);
                }
            }
            ValueExpression::Member(receiver, member) => {
                arguments.push(immutable_member(env, receiver, member).unwrap_or(receiver));
            }
            ValueExpression::Object(fields, _) | ValueExpression::Array(fields) => {
                arguments.extend(fields.values());
            }
            ValueExpression::Call(start, end) => {
                if let Some(call) = env
                    .calls_by_span
                    .get(&(*start, *end))
                    .filter(|call| call.bound)
                {
                    arguments.push(&call.callee);
                    arguments.extend(
                        (0..call.arguments.len()).filter_map(|index| {
                            super::builtins::callback_argument(env, call, index)
                        }),
                    );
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

pub(super) fn unproven_member_callback(env: &FileEnv<'_>, argument: &ValueExpression) -> bool {
    let ValueExpression::Member(receiver, member) = argument else {
        return false;
    };
    reexports::resolve_imported_expr(env, argument).is_none()
        && immutable_member(env, receiver, member).is_none()
}

fn callback_binding<'a>(
    env: &FileEnv<'a>,
    scope: usize,
    name: &'a str,
) -> Option<&'a ValueExpression> {
    env.file_facts
        .value_flow
        .callbacks
        .bindings
        .get(&scope)
        .and_then(|bindings| bindings.get(name))
        .or_else(|| env.local_bindings.get(&(scope, name)).copied())
}

fn immutable_member<'a>(
    env: &FileEnv<'a>,
    receiver: &'a ValueExpression,
    member: &'a str,
) -> Option<&'a ValueExpression> {
    let mut receiver = receiver;
    let mut path = vec![member];
    let mut seen = FxHashSet::default();
    loop {
        let Some(&member) = path.last() else {
            return Some(receiver);
        };
        match receiver {
            ValueExpression::Member(parent, name) => {
                path.push(name);
                receiver = parent;
            }
            ValueExpression::Named {
                scope: Some(scope),
                name,
                ..
            } => {
                let key = (*scope, name.as_str());
                if !seen.insert(key)
                    || env.invalidated_locals.contains(&key)
                    || env.has_member_write(*scope, name, member)
                    || (path.len() > 1
                        && (env
                            .nested_member_writes
                            .contains(&(*scope, name, Some(member)))
                            || env.nested_member_writes.contains(&(*scope, name, None))))
                {
                    return None;
                }
                receiver = callback_binding(env, *scope, name)?;
            }
            ValueExpression::Object(fields, _) | ValueExpression::Array(fields) => {
                receiver = fields.get(member)?;
                path.pop();
            }
            _ => return None,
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

pub(super) fn discarded_generator(
    env: &FileEnv<'_>,
    call: Option<&ValueCall>,
    target: CallableId,
) -> bool {
    let callbacks = &env.file_facts.value_flow.callbacks;
    callbacks
        .generators_with_simple_parameters
        .contains(&target)
        && call.is_some_and(|call| callbacks.discarded_calls.contains(&(call.offset, call.end)))
}

pub(in super::super::super) fn argument_escapes(
    env: &FileEnv<'_>,
    call: &ValueCall,
    followed: &[usize],
    pending: &mut Vec<CallableId>,
) -> bool {
    (0..call
        .arguments
        .len()
        .max(usize::from(call.spread_at == Some(0))))
        .filter(|index| !followed.contains(index))
        .any(|index| {
            super::builtins::callback_argument(env, call, index)
                .is_some_and(|argument| callback_publishes(env, argument, pending))
        })
}
