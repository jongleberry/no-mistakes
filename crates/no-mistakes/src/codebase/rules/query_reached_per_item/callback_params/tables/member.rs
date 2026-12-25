//! One member of an object, `stores.user`, or of an object that a key picks,
//! `stores[kind].load`.
use super::super::super::config::{exempt, sink};
use super::judge::{judge_value, Origin};
use super::{named, passed, read, Choices, TableScope};
use crate::codebase::dependencies::extract::ValueExpression;

pub(super) fn judge_member(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    table: &ValueExpression,
    key: &str,
    out: &mut Choices,
) {
    if exempt(scope.effect, key) {
        return;
    }
    if sink(scope.effect, key).is_some() {
        out.sink.get_or_insert_with(|| key.to_string());
        return;
    }
    if named::judge_import_member(scope, origin, table, key, out) {
        return;
    }
    let own = ValueExpression::Member(table.clone().into(), key.to_string());
    if passed::record(scope, origin, &own, out) {
        return;
    }
    // Each object is judged alone, so one that cannot be read hides no other.
    let (objects, picked) = match table {
        ValueExpression::OpaqueMember(objects) => (objects, None),
        ValueExpression::Member(objects, name) => (objects, Some(name)),
        ValueExpression::Either(left, right) => {
            judge_member(scope, origin, left, key, out);
            judge_member(scope, origin, right, key, out);
            return;
        }
        _ => {
            // An object that cannot be read is quiet here, as `object.key(id)` is.
            for member in named_members(scope, origin, table, Some(key)) {
                judge_value(scope, member.origin, &member.value, out);
            }
            return;
        }
    };
    for object in named_members(scope, origin, objects, picked.map(String::as_str)) {
        judge_member(scope, object.origin, &object.value, key, out);
    }
}

/// The members that `key` can name, or all of them without a key.
fn named_members<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    table: &ValueExpression,
    key: Option<&str>,
) -> impl Iterator<Item = read::Member<'a>> {
    let key = key.map(str::to_string);
    read::members(scope, origin, table)
        .into_iter()
        .flatten()
        .filter(move |member| {
            key.as_deref()
                .is_none_or(|key| member.key == key || member.key == read::ANY_KEY)
        })
}
