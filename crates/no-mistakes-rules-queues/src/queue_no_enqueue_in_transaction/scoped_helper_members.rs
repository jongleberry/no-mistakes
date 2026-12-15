use super::super::super::scoped_escapes::{push_written_member_values, WriteCutoff};
use super::super::builtins;
use super::{reexports, FileEnv, FxHashSet, ValueExpression};
use crate::queue_no_enqueue_in_transaction::host::TransactionRuleHost;

pub(super) enum MemberOutcome<'a> {
    Resolved(Vec<&'a ValueExpression>),
    Unproven(Vec<&'a ValueExpression>),
}

struct MemberSearch<'a> {
    path: Vec<&'a str>,
    active: FxHashSet<(usize, &'a str)>,
    visited: FxHashSet<(*const ValueExpression, Vec<&'a str>)>,
    out: Vec<&'a ValueExpression>,
    proven: bool,
    cutoff: WriteCutoff,
}

pub(super) fn project_member<'a, H: TransactionRuleHost>(
    env: &FileEnv<'a, H>,
    receiver: &'a ValueExpression,
    member: &'a str,
    cutoff: WriteCutoff,
) -> MemberOutcome<'a> {
    let mut search = MemberSearch {
        path: vec![member],
        active: FxHashSet::default(),
        visited: FxHashSet::default(),
        out: Vec::new(),
        proven: true,
        cutoff,
    };
    resolve_member_path(env, receiver, &mut search);
    if search.proven {
        MemberOutcome::Resolved(search.out)
    } else {
        MemberOutcome::Unproven(search.out)
    }
}

fn resolve_member_path<'a, H: TransactionRuleHost>(
    env: &FileEnv<'a, H>,
    mut receiver: &'a ValueExpression,
    search: &mut MemberSearch<'a>,
) {
    let saved_len = search.path.len();
    while let ValueExpression::Member(parent, name) = receiver {
        search.path.push(name);
        receiver = parent;
    }
    if !search
        .visited
        .insert((std::ptr::from_ref(receiver), search.path.clone()))
    {
        search.path.truncate(saved_len);
        return;
    }
    let Some(&member) = search.path.last() else {
        search.out.push(receiver);
        search.path.truncate(saved_len);
        return;
    };
    match receiver {
        ValueExpression::Named {
            scope: Some(scope),
            name,
            ..
        } => {
            let key = (*scope, name.as_str());
            let invalidated = env.invalidated_locals.contains(&key) || !search.active.insert(key);
            if invalidated
                || env.has_member_write(*scope, name, member)
                || env
                    .nested_member_writes
                    .contains(&(*scope, name, Some(member)))
                || env.nested_member_writes.contains(&(*scope, name, None))
            {
                search.proven = false;
                push_written_member_values(
                    env,
                    *scope,
                    name,
                    Some(member),
                    search.cutoff,
                    &mut search.out,
                );
            }
            if invalidated {
                search
                    .out
                    .extend(super::callback_binding(env, *scope, name));
            } else {
                if let Some(bound) = super::callback_binding(env, *scope, name) {
                    resolve_member_path(env, bound, search);
                } else {
                    search.proven = false;
                    search.out.push(receiver);
                }
                search.active.remove(&key);
            }
        }
        ValueExpression::Object(fields, _) => {
            if let Some(field) = fields.get(member) {
                step_member(env, field, member, search);
            }
        }
        ValueExpression::OpenObject(fields, spreads, dynamic) => {
            if let Some(field) = fields.get(member) {
                step_member(env, field, member, search);
            } else {
                let branch_len = search.path.len();
                for spread in spreads.iter() {
                    search.path.truncate(branch_len);
                    resolve_member_path(env, spread, search);
                }
                if !dynamic.is_empty() {
                    search.proven = false;
                    search.out.extend(dynamic.iter());
                }
            }
        }
        ValueExpression::Array(fields) if is_array_index(member) => {
            if let Some(spread) = fields.get("*") {
                search.proven = false;
                step_member(env, spread, member, search);
            } else if let Some(elem) = fields.get(member) {
                step_member(env, elem, member, search);
            }
        }
        ValueExpression::Array(_) | ValueExpression::Null | ValueExpression::Undefined => {}
        ValueExpression::Either(left, right)
        | ValueExpression::ShortCircuit(_, left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right) => {
            let branch_len = search.path.len();
            resolve_member_path(env, left, search);
            search.path.truncate(branch_len);
            resolve_member_path(env, right, search);
        }
        ValueExpression::Awaited(inner) => resolve_member_path(env, inner, search),
        _ => {
            search.proven = false;
            search.out.push(receiver);
        }
    }
    search.path.truncate(saved_len);
}

fn step_member<'a, H: TransactionRuleHost>(
    env: &FileEnv<'a, H>,
    target: &'a ValueExpression,
    member: &'a str,
    search: &mut MemberSearch<'a>,
) {
    search.path.pop();
    resolve_member_path(env, target, search);
    search.path.push(member);
}

pub(super) fn unproven_member_callback<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    argument: &ValueExpression,
    cutoff: WriteCutoff,
    seen: &mut FxHashSet<*const ValueExpression>,
) -> bool {
    if !seen.insert(std::ptr::from_ref(argument)) {
        return false;
    }
    match argument {
        ValueExpression::Member(receiver, member) => {
            reexports::resolve_imported_expr(env, argument).is_none()
                && matches!(
                    project_member(env, receiver, member, cutoff),
                    MemberOutcome::Unproven(_)
                )
        }
        ValueExpression::Either(left, right)
        | ValueExpression::ShortCircuit(_, left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right) => {
            unproven_member_callback(env, left, cutoff, seen)
                || unproven_member_callback(env, right, cutoff, seen)
        }
        ValueExpression::Awaited(inner) => unproven_member_callback(env, inner, cutoff, seen),
        ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } if !env.invalidated_locals.contains(&(*scope, name.as_str()))
            && !builtins::is_builtin_global_fn(argument, &env.imports) =>
        {
            super::callback_binding(env, *scope, name)
                .is_some_and(|bound| unproven_member_callback(env, bound, cutoff, seen))
        }
        _ => false,
    }
}

fn is_array_index(member: &str) -> bool {
    member
        .parse::<u32>()
        .is_ok_and(|i| i != u32::MAX && i.to_string() == member)
}
