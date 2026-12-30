//! One member of an object, `stores.user`, or of an object that a key picks,
//! `stores[kind].load`.
use super::super::super::config::{exempt, sink};
use super::import::import_value;
use super::judge::{judge_value, Origin};
use super::{foreign, named, passed, read, Choices, TableScope};
use no_mistakes_core::codebase::dependencies::extract::ValueExpression;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MemberMode {
    /// `stores[kind].load(id)`: an unreadable store stays quiet.
    PickedObject,
    /// `{ user: repo.load }`: an unreadable receiver cannot be trusted.
    TableValue,
}

pub(super) fn judge_member(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    table: &ValueExpression,
    key: &str,
    mode: MemberMode,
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
    if passed::record(scope, origin, &own, mode, out) {
        return;
    }
    if let ValueExpression::Either(left, right) = table {
        judge_member(scope, origin, left, key, mode, out);
        judge_member(scope, origin, right, key, mode, out);
        return;
    }
    let mut judge_one = |object_origin: Origin<'_>, object: &ValueExpression, out: &mut Choices| {
        judge_member(scope, object_origin, object, key, mode, out);
    };
    if visit_each(scope, origin, table, mode, out, &mut judge_one) {
        return;
    }
    match read::members(scope, origin, table) {
        Some(members) => {
            for member in members
                .into_iter()
                .filter(|member| member.key == key || member.key == read::ANY_KEY)
            {
                judge_value(
                    scope,
                    member.origin,
                    &member.value,
                    MemberMode::TableValue,
                    out,
                );
            }
        }
        None if mode == MemberMode::TableValue => {
            out.unread |= !foreign::judge_foreign(scope, origin, table, out);
        }
        None => {}
    }
}

/// Walk key-picked or nested objects without letting one unreadable entry hide another.
fn visit_each<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    table: &ValueExpression,
    mode: MemberMode,
    out: &mut Choices,
    visit: &mut dyn FnMut(Origin<'a>, &ValueExpression, &mut Choices),
) -> bool {
    let (base, picked) = match table {
        ValueExpression::OpaqueMember(base) => (base, None),
        ValueExpression::Member(base, name) => {
            if import_value(scope, origin, base).is_some_and(|module| module.export.is_none()) {
                return false;
            }
            (base, Some(name.as_str()))
        }
        _ => return false,
    };
    let mut step = |o: Origin<'a>, obj: &ValueExpression, out: &mut Choices| match read::members(
        scope, o, obj,
    ) {
        Some(members) => {
            for member in members.into_iter().filter(|member| {
                picked.is_none_or(|key| member.key == key || member.key == read::ANY_KEY)
            }) {
                visit(member.origin, &member.value, out);
            }
        }
        None if mode == MemberMode::TableValue => {
            out.unread |= !foreign::judge_foreign(scope, o, obj, out);
        }
        None => {}
    };
    if visit_each(scope, origin, base, mode, out, &mut step) {
        return true;
    }
    let Some(members) = read::members(scope, origin, base) else {
        return false;
    };
    for member in members
        .into_iter()
        .filter(|member| picked.is_none_or(|key| member.key == key || member.key == read::ANY_KEY))
    {
        visit(member.origin, &member.value, out);
    }
    true
}
