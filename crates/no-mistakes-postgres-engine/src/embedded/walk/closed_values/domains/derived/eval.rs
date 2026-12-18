use super::super::{static_property_key_name, unwrap_ts_wrappers};
use super::Val;
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use oxc_ast::ast::{
    BinaryExpression, BinaryOperator, Expression, LogicalExpression, LogicalOperator,
    ObjectExpression, ObjectPropertyKind, StaticMemberExpression, TemplateLiteral, UnaryOperator,
};

pub(super) type Scope<'s> = Option<(&'s str, &'s Val)>;
type Eval = Result<Val, String>;

pub(super) fn eval(expr: &Expression<'_>, scope: Scope<'_>) -> Eval {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(s) => Ok(Val::Str(js_literal(s).into_owned())),
        Expression::BooleanLiteral(b) => Ok(Val::Bool(b.value)),
        Expression::TemplateLiteral(t) => template(t, scope),
        Expression::Identifier(id) => match scope {
            Some((name, value)) if name == id.name.as_str() => Ok(value.clone()),
            _ => Err(format!("it reads `{}`, which is not its element", id.name)),
        },
        Expression::StaticMemberExpression(member) => field(member, scope),
        Expression::ObjectExpression(object) => object_value(object, scope),
        Expression::ArrayExpression(array) => {
            let mut values = Vec::new();
            for element in &array.elements {
                let expression = element.as_expression().ok_or("it spreads or has a hole")?;
                values.push(eval(expression, scope)?);
            }
            Ok(Val::Arr(values))
        }
        Expression::ConditionalExpression(c) => {
            let branch = if boolean(&c.test, scope)? {
                &c.consequent
            } else {
                &c.alternate
            };
            eval(branch, scope)
        }
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
            Ok(Val::Bool(!boolean(&u.argument, scope)?))
        }
        Expression::LogicalExpression(l) => logical(l, scope),
        Expression::BinaryExpression(b) => comparison(b, scope),
        Expression::CallExpression(_) | Expression::NewExpression(_) => {
            Err("it calls a function".into())
        }
        _ => Err("it uses syntax that is not a closed value".into()),
    }
}

fn boolean(expr: &Expression<'_>, scope: Scope<'_>) -> Result<bool, String> {
    match eval(expr, scope)? {
        Val::Bool(b) => Ok(b),
        _ => Err("a condition or operand is not a closed boolean".into()),
    }
}

fn template(t: &TemplateLiteral<'_>, scope: Scope<'_>) -> Eval {
    let mut text = String::new();
    for (index, quasi) in t.quasis.iter().enumerate() {
        if quasi.value.cooked.is_none() {
            return Err("it has an invalid escape".into());
        }
        text.push_str(&template_quasi_text(quasi));
        if let Some(inner) = t.expressions.get(index) {
            match eval(inner, scope)? {
                Val::Str(part) => text.push_str(&part),
                _ => return Err("a template part is not a closed string".into()),
            }
        }
    }
    Ok(Val::Str(text))
}

fn field(member: &StaticMemberExpression<'_>, scope: Scope<'_>) -> Eval {
    if member.optional {
        return Err("it uses optional chaining".into());
    }
    let Val::Obj(fields) = eval(&member.object, scope)? else {
        return Err("it reads a field of a non-object".into());
    };
    fields
        .into_iter()
        .find(|(key, _)| key == member.property.name.as_str())
        .map(|(_, value)| value)
        .ok_or_else(|| format!("it reads missing field {}", member.property.name))
}

fn object_value(object: &ObjectExpression<'_>, scope: Scope<'_>) -> Eval {
    let mut fields = Vec::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(p) = property else {
            return Err("it spreads an object".into());
        };
        let key = static_property_key_name(&p.key).ok_or("it has a computed key")?;
        if p.key.is_computed() || key == "__proto__" {
            return Err("it has a computed or special key".into());
        }
        fields.push((key.to_string(), eval(&p.value, scope)?));
    }
    Ok(Val::Obj(fields))
}

fn logical(l: &LogicalExpression<'_>, scope: Scope<'_>) -> Eval {
    let (left, right) = (boolean(&l.left, scope)?, boolean(&l.right, scope)?);
    match l.operator {
        LogicalOperator::And => Ok(Val::Bool(left && right)),
        LogicalOperator::Or => Ok(Val::Bool(left || right)),
        _ => Err("it uses `??`".into()),
    }
}

fn comparison(b: &BinaryExpression<'_>, scope: Scope<'_>) -> Eval {
    if !matches!(
        b.operator,
        BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
    ) {
        return Err("it uses an operator other than === or !==".into());
    }
    let same = match (eval(&b.left, scope)?, eval(&b.right, scope)?) {
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        _ => return Err("a comparison is not between closed values".into()),
    };
    Ok(Val::Bool(
        same == (b.operator == BinaryOperator::StrictEquality),
    ))
}
