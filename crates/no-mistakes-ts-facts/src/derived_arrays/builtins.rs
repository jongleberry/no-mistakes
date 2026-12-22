//! Closed built-in operations for derived const arrays: `Object.keys(constObj)`,
//! `[...].join(sep)`, and JS primitive truthiness for `.filter(...)`.
use super::eval::{eval, Env};
use super::{Ctx, Val};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

const MAX_JOIN_BYTES: usize = 4096;

/// `Object.keys(constObj)` when `Object` is not shadowed and `constObj` is a
/// closed module-level const object.
pub(super) fn object_keys(
    call: &CallExpression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Option<Result<Vec<Val>, String>> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let Expression::Identifier(obj) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    if obj.name != "Object" || member.property.name != "keys" || member.optional || call.optional {
        return None;
    }
    if ctx.object_shadowed
        || parent.is_some_and(|env| env.elems.iter().any(|(bound, _)| bound == "Object"))
    {
        return Some(Err("Object is shadowed".into()));
    }
    let [arg] = call.arguments.as_slice() else {
        return Some(Err("Object.keys needs exactly one argument".into()));
    };
    let Some(Expression::Identifier(target)) = arg.as_expression().map(unwrap_ts_wrappers) else {
        return Some(Err(
            "Object.keys argument is not a closed const object".into()
        ));
    };
    let name = target.name.as_str();
    if parent.is_some_and(|env| env.elems.iter().any(|(bound, _)| bound == name))
        || ctx.is_shadowed(name)
    {
        return Some(Err(format!("{name} is not a closed const object")));
    }
    ctx.reads
        .borrow_mut()
        .entry(target.span.start)
        .or_insert_with(|| name.to_string());
    let Some(Val::Obj(fields)) = ctx.const_objects.and_then(|map| map.get(name)) else {
        return Some(Err(format!("{name} is not a closed const object")));
    };
    Some(Ok(fields
        .iter()
        .map(|(key, _)| Val::Str(key.clone()))
        .collect()))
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
