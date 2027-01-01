//! A picked member of a table, `table[key]`, and of the tables it is made of.
use super::bound::{declared_value, grown_by, same_members};
use super::changed::is_changed;
use super::judge::{judge_field, judge_value, Origin};
use super::member::MemberMode;
use super::read::{listed, members, ANY_KEY};
use super::{foreign, passed, Choices, TableScope};
use no_mistakes_core::codebase::dependencies::extract::ValueExpression;
use std::sync::Arc;

/// `picked` is the `OpaqueMember` of `table`.
pub(super) fn judge_picked(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    (picked, table): (&ValueExpression, &ValueExpression),
    out: &mut Choices,
) {
    if passed::record(scope, origin, picked, MemberMode::PickedObject, out) {
        return;
    }
    let Some(found) = members(scope, origin, table) else {
        if !foreign::judge_foreign(scope, origin, table, out)
            && !judge_parts(scope, origin, table, out)
        {
            out.unread = true;
        }
        return;
    };
    // A call through an empty table needs members from elsewhere.
    out.unread |= found.is_empty();
    for member in found {
        if member.key == ANY_KEY {
            judge_unnamed(scope, member.origin, &member.value, out);
        } else {
            judge_field(scope, member.origin, &member.key, &member.value, out);
        }
    }
}

/// An element without a known place. `[...tasks]` keeps `tasks` as one, so a
/// value that is a table stands for its members.
fn judge_unnamed(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    value: &ValueExpression,
    out: &mut Choices,
) {
    if let ValueExpression::Either(left, right) = value {
        judge_unnamed(scope, origin, left, out);
        judge_unnamed(scope, origin, right, out);
        return;
    }
    if members(scope, origin, value).is_some_and(|all| !all.is_empty()) {
        judge_value(scope, origin, &any_of(value), MemberMode::PickedObject, out);
        return;
    }
    judge_field(scope, origin, ANY_KEY, value, out);
    // What cannot be listed was just judged as a function.
    let unread = out.unread;
    judge_value(scope, origin, &any_of(value), MemberMode::PickedObject, out);
    out.unread = unread;
}

fn any_of(table: &ValueExpression) -> ValueExpression {
    ValueExpression::OpaqueMember(Arc::new(table.clone()))
}

/// Judge the parts of a table alone when one of them cannot be listed here, as
/// in `{ ...given, own }`. False when the table has no parts.
fn judge_parts(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    table: &ValueExpression,
    out: &mut Choices,
) -> bool {
    let Some(origin) = origin.deeper() else {
        return false;
    };
    let tables: Vec<&ValueExpression> = match table {
        ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => vec![left.as_ref(), right.as_ref()],
        ValueExpression::OpenObject(fields, spreads, computed) => {
            if fields.contains_key("__proto__") {
                return false;
            }
            for member in listed(origin, fields.iter()) {
                judge_field(scope, origin, &member.key, &member.value, out);
            }
            for value in computed.iter() {
                judge_unnamed(scope, origin, value, out);
            }
            spreads.iter().collect()
        }
        ValueExpression::Call(start, end) => match same_members(scope, origin, *start, *end) {
            Some(table) => vec![table],
            None => return false,
        },
        ValueExpression::Named {
            name,
            scope: Some(binding),
            ..
        } => {
            let Some(added) = grown_by(scope, origin, name, *binding)
                .filter(|_| !is_changed(scope, origin, name, *binding))
            else {
                return false;
            };
            let Some(value) = declared_value(scope, origin, name, *binding) else {
                return false;
            };
            for value in &added {
                judge_unnamed(scope, origin, value, out);
            }
            return judge_parts(scope, origin, value, out);
        }
        _ => return false,
    };
    for table in tables {
        // `given ?? {}` picks nothing from the empty side.
        if members(scope, origin, table).is_none_or(|all| !all.is_empty()) {
            judge_value(scope, origin, &any_of(table), MemberMode::PickedObject, out);
        }
    }
    true
}
