//! Objects that no code of this repository wrote. Their members are functions of
//! the platform or of a package, so they cannot be a configured sink.
use super::bound::{call_at, declared_value};
use super::changed::is_extended;
use super::import::{import_of, required, Import};
use super::judge::{judge_value, Origin};
use super::member::MemberMode;
use super::module::exported_binding;
use super::{passed_inline, read, Choices, TableScope};
use no_mistakes_core::codebase::dependencies::extract::{ValueCall, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::ImportTarget;

/// True when `table` is such an object. `out` then holds the functions of this
/// repository that a package received to build it.
pub(super) fn judge_foreign(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    table: &ValueExpression,
    out: &mut Choices,
) -> bool {
    is_global(origin, table) || judge_package(scope, origin, table, &mut Vec::new(), out)
}

/// What cannot be a configured sink: an import from a package that no effect
/// names, what a call or `new` of it returns, a platform constructor such as
/// `new Date()`, plain data, and the items of a list of these.
fn judge_package(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    value: &ValueExpression,
    rev_path: &mut Vec<Option<String>>,
    out: &mut Choices,
) -> bool {
    match value {
        ValueExpression::Named {
            name,
            scope: binding,
            ..
        } => judge_named(scope, origin, name, *binding, rev_path, out),
        ValueExpression::Member(base, key) => {
            judge_member(scope, origin, base, Some(key), rev_path, out)
        }
        ValueExpression::OpaqueMember(base) => {
            judge_member(scope, origin, base, None, rev_path, out)
        }
        ValueExpression::Awaited(inner) => judge_package(scope, origin, inner, rev_path, out),
        ValueExpression::Scalar(_) => rev_path.is_empty(),
        ValueExpression::Call(start, end) => {
            if let Some(module) = required(origin, *start, *end) {
                return judge_import(scope, origin, &module, rev_path, out);
            }
            let Some(call) = call_at(scope, origin, *start, *end) else {
                return false;
            };
            if is_platform_constructor(origin, &call.callee) {
                return true;
            }
            let foreign = judge_package(scope, origin, &call.callee, &mut Vec::new(), out);
            if foreign {
                judge_arguments(scope, origin, call, out);
            }
            foreign
        }
        _ => false,
    }
}

fn judge_named(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: Option<usize>,
    rev_path: &mut Vec<Option<String>>,
    out: &mut Choices,
) -> bool {
    // Only a followed name can lead back to itself, so only names count as a step.
    let Some(origin) = origin.deeper() else {
        return false;
    };
    let path: Vec<_> = rev_path.iter().rev().map(Option::as_deref).collect();
    if is_extended(scope, origin, name, binding.unwrap_or(0), &path) {
        return false;
    }
    match (import_of(origin, name, binding), binding) {
        (Some(import), _) => judge_import(scope, origin, &import, rev_path, out),
        (None, Some(binding)) => match declared_value(scope, origin, name, binding) {
            Some(value) => judge_package(scope, origin, value, rev_path, out),
            None => judge_iterated_foreign(scope, origin, name, binding, rev_path, out),
        },
        (None, None) => false,
    }
}

fn judge_import(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    import: &Import<'_>,
    rev_path: &mut Vec<Option<String>>,
    out: &mut Choices,
) -> bool {
    match import.target(scope, origin.file) {
        Some(ImportTarget::External) => !names_module(scope, import.specifier),
        Some(ImportTarget::File(file)) => import
            .export
            .as_deref()
            .and_then(|export| exported_binding(scope, origin, file, export))
            .is_some_and(|(origin, name)| {
                judge_named(scope, origin, &name, Some(0), rev_path, out)
            }),
        // A module of this repository that cannot be read.
        _ => false,
    }
}

/// `services.log` where the repository wrote `services`, or a package did.
fn judge_member(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    base: &ValueExpression,
    key: Option<&String>,
    rev_path: &mut Vec<Option<String>>,
    out: &mut Choices,
) -> bool {
    let Some(members) = read::members(scope, origin, base) else {
        rev_path.push(key.cloned());
        let ok = judge_package(scope, origin, base, rev_path, out);
        rev_path.pop();
        return ok;
    };
    let mut picked = members
        .iter()
        .filter(|member| key.is_none_or(|key| member.key == *key || member.key == read::ANY_KEY))
        .peekable();
    picked.peek().is_some()
        && picked.all(|member| judge_package(scope, member.origin, &member.value, rev_path, out))
}

/// `wrap({ item: read })` returns an object that can run `read`.
fn judge_arguments(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    call: &ValueCall,
    out: &mut Choices,
) {
    let callbacks = &origin.ts.value_flow.callbacks.arguments;
    for (index, argument) in call.arguments.iter().enumerate() {
        let argument = callbacks
            .get(&(call.offset, call.end, index))
            .unwrap_or(argument);
        judge_received(scope, origin, argument, out);
    }
}

/// The functions of a table that a package receives. Most other arguments are
/// options, and a function alone is a callback, as in `app.get(path, run)`:
/// false for those.
fn judge_received(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    value: &ValueExpression,
    out: &mut Choices,
) -> bool {
    if let ValueExpression::Call(start, end) = value {
        if let Some(call) = call_at(scope, origin, *start, *end) {
            judge_arguments(scope, origin, call, out);
        }
        return true;
    }
    let Some(members) = read::members(scope, origin, value) else {
        return false;
    };
    for member in members {
        if !judge_received(scope, member.origin, &member.value, out) {
            let unread = out.unread;
            judge_value(
                scope,
                member.origin,
                &member.value,
                MemberMode::TableValue,
                out,
            );
            out.unread = unread;
        }
    }
    true
}

include!("foreign_values.rs");
