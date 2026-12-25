//! The members of a table, or `None` when some of them cannot be listed.
use super::super::is_reassigned_local;
use super::super::resolve_member::has_receiver_mutation;
use super::bound::{bound_value, frozen_object, grows};
use super::judge::Origin;
use super::module::imported;
use super::named::import_of;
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
        ValueExpression::Member(base, key) => {
            let mut found = Vec::new();
            let mut known = false;
            for member in members(scope, origin, base)? {
                if member.key == *key || member.key == ANY_KEY {
                    known = true;
                    found.extend(members(scope, member.origin, &member.value)?);
                }
            }
            known.then_some(found)
        }
        ValueExpression::OpaqueMember(base) => {
            let mut found = Vec::new();
            for member in members(scope, origin, base)? {
                found.extend(members(scope, member.origin, &member.value)?);
            }
            Some(found)
        }
        ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            let mut found = members(scope, origin, left)?;
            found.extend(members(scope, origin, right)?);
            Some(found)
        }
        ValueExpression::Null | ValueExpression::Undefined => Some(Vec::new()),
        ValueExpression::Call(start, end) => {
            members(scope, origin, frozen_object(origin, *start, *end)?)
        }
        ValueExpression::Named {
            name,
            scope: binding,
            ..
        } => match import_of(origin, name, *binding) {
            Some(_) if has_receiver_mutation(origin.ts, name, Some(0)) => None,
            Some(import) => imported(scope, origin, import),
            None => local(scope, origin, name, (*binding)?),
        },
        _ => None,
    }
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

fn listed<'a, 'v>(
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
    if is_changed(scope, origin, name, binding) || grows(origin, name, binding) {
        return None;
    }
    members(scope, origin, bound_value(origin, name, binding)?)
}

/// Some code writes to the binding or to a member of its value.
pub(super) fn is_changed(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: usize,
) -> bool {
    let exported = &scope.index.mutated_exported_objects;
    (binding == 0 && exported.contains(&(origin.file.to_path_buf(), name.to_string())))
        || is_reassigned_local(origin.ts, name, binding)
        || has_receiver_mutation(origin.ts, name, Some(binding))
}
