#[path = "scoped_helper_members.rs"]
mod members;

use super::super::super::builtins_env;
use super::super::super::host::TransactionRuleHost;
use super::super::scoped_escapes::{
    is_global_object_method, push_written_member_values, WriteCutoff,
};
use super::{reexports, CallableId, FileEnv, FxHashSet, ResolvedApi, ValueCall, ValueExpression};
use members::{project_member, MemberOutcome};

pub(super) fn collect_promise_executors(
    argument: &ValueExpression,
    pending: &mut Vec<CallableId>,
) -> bool {
    match argument {
        ValueExpression::Callable(executor) => {
            pending.push(*executor);
            true
        }
        ValueExpression::Either(left, right)
        | ValueExpression::ShortCircuit(_, left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right) => {
            collect_promise_executors(left, pending) && collect_promise_executors(right, pending)
        }
        _ => false,
    }
}

pub(in super::super::super) fn callback_publishes<'a, H: TransactionRuleHost>(
    env: &FileEnv<'a, H>,
    argument: &'a ValueExpression,
    cutoff: WriteCutoff,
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
            None if unresolved_import_reaches_publisher(env, argument) => return true,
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
                push_written_member_values(env, *scope, name, None, cutoff, &mut arguments);
            }
            ValueExpression::Member(receiver, member) => {
                match project_member(env, receiver, member, cutoff) {
                    MemberOutcome::Resolved(values) | MemberOutcome::Unproven(values) => {
                        arguments.extend(values);
                    }
                }
            }
            ValueExpression::Object(fields, _) | ValueExpression::Array(fields) => {
                arguments.extend(fields.values());
            }
            ValueExpression::OpenObject(fields, spreads, dynamic) => {
                arguments.extend(fields.values().chain(spreads.iter()).chain(dynamic.iter()));
            }
            ValueExpression::Call(start, end) => {
                if let Some(call) = env
                    .calls_by_span
                    .get(&(*start, *end))
                    .filter(|call| call.bound)
                {
                    arguments.push(&call.callee);
                    arguments.extend(
                        (0..call.arguments.len())
                            .filter_map(|index| builtins_env::callback_argument(env, call, index)),
                    );
                }
            }
            ValueExpression::Either(left, right)
            | ValueExpression::ShortCircuit(_, left, right)
            | ValueExpression::Nullish(left, right)
            | ValueExpression::Default(left, right) => {
                arguments.extend([right.as_ref(), left.as_ref()]);
            }
            ValueExpression::Awaited(value) => arguments.push(value.as_ref()),
            _ => {}
        }
    }
    false
}

pub(super) fn unproven_member_callback<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    argument: &ValueExpression,
    cutoff: WriteCutoff,
) -> bool {
    members::unproven_member_callback(env, argument, cutoff, &mut FxHashSet::default())
}

pub(in super::super::super) fn callback_binding<'a, H: TransactionRuleHost>(
    env: &FileEnv<'a, H>,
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

pub(super) fn unresolved_import_reaches_publisher<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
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

pub(super) fn discarded_generator<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    call: Option<&ValueCall>,
    target: CallableId,
) -> bool {
    let callbacks = &env.file_facts.value_flow.callbacks;
    callbacks
        .generators_with_simple_parameters
        .contains(&target)
        && call.is_some_and(|call| callbacks.discarded_calls.contains(&(call.offset, call.end)))
}

pub(in super::super::super) fn argument_escapes<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    call: &ValueCall,
    followed: &[usize],
    cutoff: WriteCutoff,
    pending: &mut Vec<CallableId>,
) -> bool {
    if is_global_object_method(env, call, "is") {
        return false;
    }
    let skip_target = is_global_object_method(env, call, "assign") && call.spread_at != Some(0);
    (usize::from(skip_target)
        ..call
            .arguments
            .len()
            .max(usize::from(call.spread_at == Some(0))))
        .filter(|index| !followed.contains(index))
        .any(|index| {
            builtins_env::callback_argument(env, call, index)
                .is_some_and(|argument| callback_publishes(env, argument, cutoff, pending))
        })
}
