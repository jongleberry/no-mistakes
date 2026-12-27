//! Closed built-in operations for derived const arrays: `Object.keys(o)`,
//! `Object.values(o)`, `[...].join(sep)`, and JS primitive truthiness for `.filter(...)`.
use super::eval::{eval, object_value, Env};
use super::{child_env, Ctx, Val};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

const MAX_JOIN_BYTES: usize = 4096;

/// `Object.keys(o)` or `Object.values(o)` when `Object` is not shadowed and `o`
/// is an object literal or a closed module-level const object.
pub(super) fn object_list(
    call: &CallExpression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Option<Result<Vec<Val>, String>> {
    let (method, argument) = object_read(call)?;
    if ctx.object_shadowed
        || parent.is_some_and(|env| env.elems.iter().any(|(bound, _)| bound == "Object"))
    {
        return Some(Err("Object is shadowed".into()));
    }
    let Some(argument) = argument else {
        return Some(Err(format!("Object.{method} needs exactly one argument")));
    };
    Some(object_fields(method, argument, ctx, parent).and_then(|fields| list(method, fields)))
}

/// The method and the only argument of an `Object.keys` or `Object.values` call.
pub fn object_read<'e, 'a>(
    call: &'e CallExpression<'a>,
) -> Option<(&'static str, Option<&'e Expression<'a>>)> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let method = match member.property.name.as_str() {
        "keys" => "keys",
        "values" => "values",
        _ => return None,
    };
    let global = matches!(unwrap_ts_wrappers(&member.object),
        Expression::Identifier(object) if object.name == "Object");
    if !global || member.optional || call.optional {
        return None;
    }
    let argument = match call.arguments.as_slice() {
        [argument] => argument.as_expression().map(unwrap_ts_wrappers),
        _ => None,
    };
    Some((method, argument))
}

fn object_fields(
    method: &str,
    argument: &Expression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Result<Vec<(String, Val)>, String> {
    let target = match argument {
        Expression::ObjectExpression(object) => {
            let env = child_env(parent, Vec::new(), ctx);
            return match object_value(object, &env)? {
                Val::Obj(fields) => Ok(fields),
                _ => Err("it is not an object".into()),
            };
        }
        Expression::Identifier(target) => target,
        _ => {
            return Err(format!(
                "Object.{method} argument is not a closed const object"
            ))
        }
    };
    let name = target.name.as_str();
    let open = || format!("{name} is not a closed const object");
    if let Some((_, value)) =
        parent.and_then(|env| env.elems.iter().rev().find(|(bound, _)| bound == name))
    {
        return match value {
            Val::Obj(fields) => Ok(fields.clone()),
            _ => Err(open()),
        };
    }
    if ctx.is_shadowed(name) {
        return Err(open());
    }
    ctx.reads
        .borrow_mut()
        .entry(target.span.start)
        .or_insert_with(|| name.to_string());
    match ctx.const_objects.and_then(|map| map.get(name)) {
        Some(Val::Obj(fields)) => Ok(fields.clone()),
        _ => Err(open()),
    }
}

/// JavaScript lists integer keys first, in numeric order, then the other keys
/// in the order they were written. A value that is not a string could be an
/// object the caller changes through the list, so only strings are listed.
fn list(method: &str, mut fields: Vec<(String, Val)>) -> Result<Vec<Val>, String> {
    fields.sort_by_key(|(key, _)| array_index(key).map_or((true, 0), |index| (false, index)));
    fields
        .into_iter()
        .map(|(key, value)| match (method, value) {
            ("keys", _) => Ok(Val::Str(key)),
            (_, Val::Str(text)) => Ok(Val::Str(text)),
            _ => Err(format!("the value of {key} is not a closed string")),
        })
        .collect()
}

fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
}

/// `[a, b].join(sep)` over a closed array of strings and a closed string separator.
pub(super) fn array_join(
    call: &CallExpression<'_>,
    env: &Env<'_, '_>,
) -> Option<Result<Val, String>> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || call.optional || member.property.name != "join" {
        return None;
    }
    let [arg] = call.arguments.as_slice() else {
        return Some(Err("join needs exactly one separator".into()));
    };
    let Some(sep_expr) = arg.as_expression() else {
        return Some(Err("join separator cannot be a spread".into()));
    };
    let sep = match eval(sep_expr, env) {
        Ok(Val::Str(sep)) => sep,
        Ok(_) => return Some(Err("join separator is not a closed string".into())),
        Err(why) => return Some(Err(why)),
    };
    let items = match eval(&member.object, env) {
        Ok(Val::Arr(items)) => items,
        Ok(_) => return Some(Err("join receiver is not a closed array".into())),
        Err(why) => return Some(Err(why)),
    };
    let mut parts = Vec::with_capacity(items.len());
    for item in &items {
        match item {
            Val::Str(text) => parts.push(text.as_str()),
            _ => return Some(Err("join element is not a closed string".into())),
        }
    }
    let joined = parts.join(&sep);
    if joined.len() > MAX_JOIN_BYTES {
        return Some(Err(format!(
            "it builds a string longer than {MAX_JOIN_BYTES} bytes"
        )));
    }
    Some(Ok(Val::Str(joined)))
}

/// JavaScript truthiness for closed booleans and strings in `.filter(...)`.
/// Deferred or opaque values abstain because their runtime truthiness is unknown.
pub(super) fn filter_truthy(value: &Val) -> Option<bool> {
    match value {
        Val::Bool(b) => Some(*b),
        Val::Str(s) => Some(!s.is_empty()),
        _ => None,
    }
}
