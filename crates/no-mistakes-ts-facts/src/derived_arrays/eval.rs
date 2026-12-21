use super::derive_call::derived_call;
use super::template::{eval_template, StrPart};
use super::{Ctx, Val};
use crate::syntax_helpers::{cooked_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    BinaryExpression, BinaryOperator, Expression, LogicalExpression, LogicalOperator,
    ObjectExpression, ObjectPropertyKind, StaticMemberExpression, UnaryOperator,
};
use std::rc::Rc;

/// The elements a nested callback closes over, innermost last. A value copied
/// out of one may share an object or array with a root const array.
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

fn share(env: &Env<'_, '_>, value: &Val) {
    if matches!(value, Val::Obj(_) | Val::Arr(_)) {
        env.ctx.shared.set(true);
    }
}

type Eval = Result<Val, String>;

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
        Expression::TemplateLiteral(t) => eval_template(t, env),
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
            let value = place(expr, env)?;
            share(env, &value);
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
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
            Ok(Val::Bool(!boolean(&u.argument, env)?))
        }
        Expression::LogicalExpression(l) => logical(l, env),
        Expression::BinaryExpression(b) => comparison(b, env),
        Expression::CallExpression(call) if derived_call(call) => {
            super::derive_call::derive(call, env.ctx, Some(env)).map(Val::Arr)
        }
        Expression::CallExpression(_) | Expression::NewExpression(_) => {
            Err("it calls a function".into())
        }
        _ => Err("it uses syntax that is not a closed value".into()),
    }
}

fn boolean(expr: &Expression<'_>, env: &Env<'_, '_>) -> Result<bool, String> {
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
            if let Some(text) = env.ctx.const_strings.and_then(|map| map.get(name)) {
                return Ok(Val::Str(text.clone()));
            }
            if env.ctx.import_names.is_some_and(|set| set.contains(name)) {
                return Ok(Val::DeferredStr(vec![StrPart::Import(name.to_owned())]));
            }
            Err(format!("it reads `{name}`, which is not its element"))
        }
        Expression::StaticMemberExpression(member) => field(member, env),
        _ => eval(expr, env),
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

fn object_value(object: &ObjectExpression<'_>, env: &Env<'_, '_>) -> Eval {
    let mut fields = Vec::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(p) = property else {
            return Err("it spreads an object".into());
        };
        let key = cooked_property_key_name(&p.key).ok_or("it has a computed key")?;
        if p.key.is_computed() || key == "__proto__" {
            return Err("it has a computed or special key".into());
        }
        // A later duplicate key replaces the earlier value, as in JavaScript.
        let value = match eval(&p.value, env) {
            Ok(value) => value,
            Err(reason) if reason == super::derive_call::EXHAUSTED => return Err(reason),
            Err(reason) => {
                env.ctx.had_opaque.set(true);
                Val::Opaque(reason)
            }
        };
        fields.retain(|(existing, _)| existing != key.as_ref());
        fields.push((key.to_string(), value));
    }
    Ok(Val::Obj(fields))
}

fn logical(l: &LogicalExpression<'_>, env: &Env<'_, '_>) -> Eval {
    // JavaScript reads the right side only when the left does not decide the
    // result, so a guard such as `c.kind === 'x' && c.live` never reads `live`
    // for a row of another kind.
    let decides = match l.operator {
        LogicalOperator::And => false,
        LogicalOperator::Or => true,
        _ => return Err("it uses `??`".into()),
    };
    if boolean(&l.left, env)? == decides {
        return Ok(Val::Bool(decides));
    }
    Ok(Val::Bool(boolean(&l.right, env)?))
}

fn comparison(b: &BinaryExpression<'_>, env: &Env<'_, '_>) -> Eval {
    if !matches!(
        b.operator,
        BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
    ) {
        return Err("it uses an operator other than === or !==".into());
    }
    let same = match (eval(&b.left, env)?, eval(&b.right, env)?) {
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Num(x), Val::Num(y)) => x == y,
        _ => return Err("a comparison is not between closed values".into()),
    };
    Ok(Val::Bool(
        same == (b.operator == BinaryOperator::StrictEquality),
    ))
}
