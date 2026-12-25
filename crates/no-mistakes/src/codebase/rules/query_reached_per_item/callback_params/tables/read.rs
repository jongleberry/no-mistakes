//! The members of a table, or `None` when some of them cannot be listed.
use super::super::resolve_member::has_receiver_mutation;
use super::bound::{bound_value, grown_by, mapped, same_members};
use super::changed::{has_member_mutation, is_changed};
use super::import::{import_of, import_value, required};
use super::judge::Origin;
use super::module::imported;
use super::TableScope;
use crate::codebase::dependencies::extract::ValueExpression;

/// The key of a member whose own key is computed.
pub(super) const ANY_KEY: &str = "*";

pub(super) struct Member<'a> {
    pub origin: Origin<'a>,
    pub key: String,
    pub value: ValueExpression,
}

pub(super) fn members<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    table: &ValueExpression,
) -> Option<Vec<Member<'a>>> {
    let origin = origin.deeper()?;
    match table {
        ValueExpression::Object(fields, _) => {
            // An inherited member is not listed.
            (!fields.contains_key("__proto__")).then(|| listed(origin, fields.iter()))
        }
        ValueExpression::Array(fields) => Some(listed(origin, fields.iter())),
        ValueExpression::OpenObject(fields, spreads, computed) => {
            if fields.contains_key("__proto__") {
                return None;
            }
            let mut found = listed(origin, fields.iter());
            found.extend(spread(scope, origin, spreads)?);
            found.extend(computed.iter().map(|value| Member {
                origin,
                key: ANY_KEY.to_string(),
                value: value.clone(),
            }));
            Some(found)
        }
        ValueExpression::Member(base, key) => nested(scope, origin, base, Some(key)),
        ValueExpression::OpaqueMember(base) => nested(scope, origin, base, None),
        ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            let mut found = members(scope, origin, left)?;
            found.extend(members(scope, origin, right)?);
            Some(found)
        }
        ValueExpression::Null | ValueExpression::Undefined => Some(Vec::new()),
        ValueExpression::Call(start, end) => match required(origin, *start, *end) {
            Some(module) => imported(scope, origin, &module),
            None => match mapped(scope, origin, *start, *end) {
                Some(elements) => Some(unnamed(origin, elements)),
                None => members(scope, origin, same_members(origin, *start, *end)?),
            },
        },
        ValueExpression::Named {
            name,
            scope: binding,
            ..
        } => match import_of(origin, name, *binding) {
            Some(_) if has_receiver_mutation(origin.ts, name, Some(0)) => None,
            Some(import) => imported(scope, origin, &import),
            None => local(scope, origin, name, (*binding)?),
        },
        _ => None,
    }
}

/// The members of `base.key`, or of every member of `base` without a key.
fn nested<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    base: &ValueExpression,
    key: Option<&String>,
) -> Option<Vec<Member<'a>>> {
    let module = key.and_then(|key| {
        let module = import_value(origin, base).filter(|module| module.export.is_none())?;
        Some((key, module.member(key)))
    });
    if let Some((key, import)) = module {
        if let ValueExpression::Named {
            name,
            scope: binding,
            ..
        } = base
        {
            if has_member_mutation(origin.ts, name, binding.unwrap_or(0), key) {
                return None;
            }
        }
        return imported(scope, origin, &import);
    }
    let mut found = Vec::new();
    let mut known = key.is_none();
    for member in members(scope, origin, base)? {
        if key.is_none_or(|key| member.key == *key || member.key == ANY_KEY) {
            known = true;
            found.extend(members(scope, member.origin, &member.value)?);
        }
    }
    known.then_some(found)
}

/// `{ ...first, ...second }`
fn spread<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    spreads: &[ValueExpression],
) -> Option<Vec<Member<'a>>> {
    let mut found = Vec::new();
    for table in spreads {
        found.extend(members(scope, origin, table)?);
    }
    Some(found)
}

pub(super) fn listed<'a, 'v>(
    origin: Origin<'a>,
    fields: impl Iterator<Item = (&'v String, &'v ValueExpression)>,
) -> Vec<Member<'a>> {
    fields
        .map(|(key, value)| Member {
            origin,
            key: key.clone(),
            value: value.clone(),
        })
        .collect()
}

pub(super) fn local<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<Vec<Member<'a>>> {
    if is_changed(scope, origin, name, binding) {
        return None;
    }
    let added = grown_by(origin, name, binding)?;
    let mut found = members(scope, origin, bound_value(origin, name, binding)?)?;
    found.extend(unnamed(origin, added));
    Some(found)
}

fn unnamed<'a>(origin: Origin<'a>, values: Vec<&ValueExpression>) -> Vec<Member<'a>> {
    let any = |value: &ValueExpression| Member {
        origin,
        key: ANY_KEY.to_string(),
        value: value.clone(),
    };
    values.into_iter().map(any).collect()
}
