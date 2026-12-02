use super::super::builtins;
use super::{reexports, FileEnv, FxHashSet, ValueExpression};

pub(super) enum MemberOutcome<'a> {
    Resolved(Vec<&'a ValueExpression>),
    Unproven(Vec<&'a ValueExpression>),
}

pub(super) fn project_member<'a>(
    env: &FileEnv<'a>,
    receiver: &'a ValueExpression,
    member: &'a str,
) -> MemberOutcome<'a> {
    let mut path = vec![member];
    let mut seen = FxHashSet::default();
    let mut out = Vec::new();
    let mut proven = true;
    resolve_member_path(env, receiver, &mut path, &mut seen, &mut out, &mut proven);
    if proven {
        MemberOutcome::Resolved(out)
    } else {
        MemberOutcome::Unproven(out)
    }
}

fn resolve_member_path<'a>(
    env: &FileEnv<'a>,
    mut receiver: &'a ValueExpression,
    path: &mut Vec<&'a str>,
    seen: &mut FxHashSet<(usize, &'a str)>,
    out: &mut Vec<&'a ValueExpression>,
    proven: &mut bool,
) {
    let saved_len = path.len();
    while let ValueExpression::Member(parent, name) = receiver {
        path.push(name);
        receiver = parent;
    }
    let Some(&member) = path.last() else {
        out.push(receiver);
        path.truncate(saved_len);
        return;
    };
    match receiver {
        ValueExpression::Named {
            scope: Some(scope),
            name,
            ..
        } => {
            let key = (*scope, name.as_str());
            if !seen.insert(key)
                || env.invalidated_locals.contains(&key)
                || env.has_member_write(*scope, name, member)
                || env
                    .nested_member_writes
                    .contains(&(*scope, name, Some(member)))
                || env.nested_member_writes.contains(&(*scope, name, None))
            {
                *proven = false;
                if let Some(bound) = super::callback_binding(env, *scope, name) {
                    out.push(bound);
                }
                push_written_member_values(env, *scope, name, Some(member), out);
            } else if let Some(bound) = super::callback_binding(env, *scope, name) {
                resolve_member_path(env, bound, path, seen, out, proven);
                seen.remove(&key);
            } else {
                *proven = false;
                out.push(receiver);
                seen.remove(&key);
            }
        }
        ValueExpression::Object(fields, _) => {
            if let Some(field) = fields.get(member) {
                path.pop();
                resolve_member_path(env, field, path, seen, out, proven);
                path.push(member);
            }
        }
        ValueExpression::OpenObject(fields, spreads) => {
            if let Some(field) = fields.get(member) {
                path.pop();
                resolve_member_path(env, field, path, seen, out, proven);
                path.push(member);
            } else {
                *proven = false;
                out.extend(spreads.iter());
            }
        }
        ValueExpression::Array(fields) => {
            if is_array_index(member) {
                if let Some(elem) = fields.get(member) {
                    path.pop();
                    resolve_member_path(env, elem, path, seen, out, proven);
                    path.push(member);
                }
            }
        }
        ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right) => {
            let branch_len = path.len();
            resolve_member_path(env, left, path, seen, out, proven);
            path.truncate(branch_len);
            resolve_member_path(env, right, path, seen, out, proven);
        }
        ValueExpression::Awaited(inner) => {
            resolve_member_path(env, inner, path, seen, out, proven);
        }
        ValueExpression::Null | ValueExpression::Undefined => {}
        _ => {
            *proven = false;
            out.push(receiver);
        }
    }
    path.truncate(saved_len);
}

pub(super) fn push_written_member_values<'a>(
    env: &FileEnv<'a>,
    scope: usize,
    name: &str,
    member: Option<&str>,
    out: &mut Vec<&'a ValueExpression>,
) {
    let Some(writes) = env
        .file_facts
        .value_flow
        .callbacks
        .written_member_values
        .get(&(scope, name.to_string()))
    else {
        return;
    };
    for (written_member, value) in writes {
        if member.is_none()
            || written_member.is_none()
            || written_member.as_deref() == member
        {
            out.push(value);
        }
    }
}

pub(super) fn unproven_member_callback(
    env: &FileEnv<'_>,
    argument: &ValueExpression,
    seen: &mut FxHashSet<*const ValueExpression>,
) -> bool {
    if !seen.insert(std::ptr::from_ref(argument)) {
        return false;
    }
    match argument {
        ValueExpression::Member(receiver, member) => {
            reexports::resolve_imported_expr(env, argument).is_none()
                && matches!(
                    project_member(env, receiver, member),
                    MemberOutcome::Unproven(_)
                )
        }
        ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right) => {
            unproven_member_callback(env, left, seen)
                || unproven_member_callback(env, right, seen)
        }
        ValueExpression::Awaited(inner) => unproven_member_callback(env, inner, seen),
        ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } if !env.invalidated_locals.contains(&(*scope, name.as_str()))
            && !builtins::is_builtin_global_fn(argument, &env.imports) =>
        {
            super::callback_binding(env, *scope, name)
                .is_some_and(|bound| unproven_member_callback(env, bound, seen))
        }
        _ => false,
    }
}

fn is_array_index(member: &str) -> bool {
    member
        .parse::<u32>()
        .is_ok_and(|index| index != u32::MAX && index.to_string() == member)
}
