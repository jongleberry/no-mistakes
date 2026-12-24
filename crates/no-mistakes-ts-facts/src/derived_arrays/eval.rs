use super::derive_call::derived_call;
use super::ops::{comparison, logical, unary};
use super::template::{eval_template, StrPart};
use super::{Ctx, Val};
use crate::syntax_helpers::{cooked_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ComputedMemberExpression, Expression, ObjectExpression, ObjectPropertyKind,
    StaticMemberExpression,
};
use std::rc::Rc;

/// The elements a nested callback closes over, innermost last.
pub(super) struct Env<'ctx, 'vals> {
    pub elems: Rc<Vec<(String, Val)>>,
    pub ctx: &'ctx Ctx<'vals>,
}

pub(super) fn root_env<'ctx, 'vals>(ctx: &'ctx Ctx<'vals>) -> Env<'ctx, 'vals> {
    Env {
        elems: Rc::new(Vec::new()),
        ctx,
    }
}

pub(super) fn child_env<'ctx, 'vals>(
    parent: Option<&Env<'_, '_>>,
    mut bindings: Vec<(String, Val)>,
    ctx: &'ctx Ctx<'vals>,
) -> Env<'ctx, 'vals> {
    let mut elems = parent.map_or_else(Vec::new, |env| env.elems.as_ref().clone());
    elems.append(&mut bindings);
    Env {
        elems: Rc::new(elems),
        ctx,
    }
}

pub(super) type Eval = Result<Val, String>;

pub(super) fn eval(expr: &Expression<'_>, env: &Env<'_, '_>) -> Eval {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(s) => Ok(Val::Str(
            s.value
                .as_str()
                .ok_or("it contains an unpaired surrogate")?
                .to_owned(),
        )),
        Expression::BooleanLiteral(b) => Ok(Val::Bool(b.value)),
        Expression::NumericLiteral(n) => Ok(Val::Num(n.value)),
        Expression::NullLiteral(_) => Ok(Val::Null),
        Expression::TemplateLiteral(t) => eval_template(t, env),
        Expression::Identifier(_)
        | Expression::StaticMemberExpression(_)
        | Expression::ComputedMemberExpression(_) => {
            let value = place(expr, env)?;
            env.ctx.mark_shared(&value);
            Ok(value)
        }
        Expression::ObjectExpression(object) => object_value(object, env),
        Expression::ArrayExpression(array) => {
            let mut values = Vec::new();
            for element in &array.elements {
                let expression = element.as_expression().ok_or("it spreads or has a hole")?;
                values.push(eval(expression, env)?);
            }
            Ok(Val::Arr(values))
        }
        Expression::ConditionalExpression(c) => {
            let branch = if boolean(&c.test, env)? {
                &c.consequent
            } else {
                &c.alternate
            };
            eval(branch, env)
        }
        Expression::UnaryExpression(u) => unary(u, env),
        Expression::LogicalExpression(l) => logical(l, env),
        Expression::BinaryExpression(b) => comparison(b, env),
        Expression::CallExpression(call) if derived_call(call) => {
            super::derive_call::derive(call, env.ctx, Some(env)).map(Val::Arr)
        }
        Expression::CallExpression(call) => super::builtins::array_join(call, env)
            .or_else(|| super::functions::call(call, env))
            .unwrap_or_else(|| Err("it calls a function".into())),
        Expression::NewExpression(_) => Err("it calls a function".into()),
        _ => Err("it uses syntax that is not a closed value".into()),
    }
}

pub(super) fn boolean(expr: &Expression<'_>, env: &Env<'_, '_>) -> Result<bool, String> {
    match eval(expr, env)? {
        Val::Bool(b) => Ok(b),
        _ => Err("a condition or operand is not a closed boolean".into()),
    }
}

/// Reads an element or one of its fields without marking it shared: only the
/// value a callback finally produces can alias its root, not a path through it.
pub(super) fn place(expr: &Expression<'_>, env: &Env<'_, '_>) -> Eval {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if let Some((_, value)) = env.elems.iter().rev().find(|(bound, _)| bound == name) {
                return match value {
                    Val::Opaque(reason) => Err(reason.clone()),
                    other => Ok(other.clone()),
                };
            }
            if !env.ctx.is_shadowed(name) {
                if let Some(text) = env.ctx.const_strings.and_then(|map| map.get(name)) {
                    return Ok(Val::Str(text.clone()));
                }
                if let Some(value) = env.ctx.const_objects.and_then(|map| map.get(name)) {
                    env.ctx
                        .reads
                        .borrow_mut()
                        .entry(id.span.start)
                        .or_insert_with(|| name.to_string());
                    return Ok(value.clone());
                }
                if env.ctx.import_names.is_some_and(|set| set.contains(name)) {
                    return Ok(Val::DeferredStr(vec![StrPart::Import(name.to_owned())]));
                }
            }
            Err(format!("it reads `{name}`, which is not its element"))
        }
        Expression::StaticMemberExpression(member) => field(member, env),
        Expression::ComputedMemberExpression(member) => computed_field(member, env),
        _ => eval(expr, env),
    }
}

fn computed_field(member: &ComputedMemberExpression<'_>, env: &Env<'_, '_>) -> Eval {
    if member.optional {
        return Err("it uses optional chaining".into());
    }
    let Val::Obj(fields) = place(&member.object, env)? else {
        return Err("it indexes a non-object".into());
    };
    let Val::Str(key) = eval(&member.expression, env)? else {
        return Err("it indexes with a non-string key".into());
    };
    let value = fields
        .into_iter()
        .find(|(k, _)| k == &key)
        .map(|(_, value)| value)
        .ok_or_else(|| format!("it reads missing field {key}"))?;
    match value {
        Val::Opaque(reason) => Err(reason),
        other => Ok(other),
    }
}

fn field(member: &StaticMemberExpression<'_>, env: &Env<'_, '_>) -> Eval {
    if member.optional {
        return Err("it uses optional chaining".into());
    }
    let Val::Obj(fields) = place(&member.object, env)? else {
        return Err("it reads a field of a non-object".into());
    };
    let value = fields
        .into_iter()
        .find(|(key, _)| key == member.property.name.as_str())
        .map(|(_, value)| value)
        .ok_or_else(|| format!("it reads missing field {}", member.property.name))?;
    match value {
        Val::Opaque(reason) => Err(reason),
        other => Ok(other),
    }
}

pub(super) fn object_value(object: &ObjectExpression<'_>, env: &Env<'_, '_>) -> Eval {
    let mut fields = Vec::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(p) = property else {
            return Err("it spreads an object".into());
        };
        let key = cooked_property_key_name(&p.key).ok_or("it has a computed key")?;
        if p.key.is_computed() || key == "__proto__" {
            return Err("it has a computed or special key".into());
        }
        // A later duplicate key replaces the earlier value and keeps the first
        // position, as in JavaScript.
        let value = match eval(&p.value, env) {
            Ok(value) => value,
            Err(reason) if reason == super::derive_call::EXHAUSTED => return Err(reason),
            Err(reason) => {
                env.ctx.had_opaque.set(true);
                env.ctx.shared.set(true);
                Val::Opaque(reason)
            }
        };
        match fields.iter_mut().find(|(known, _)| *known == key.as_ref()) {
            Some((_, slot)) => *slot = value,
            None => fields.push((key.to_string(), value)),
        }
    }
    Ok(Val::Obj(fields))
}
