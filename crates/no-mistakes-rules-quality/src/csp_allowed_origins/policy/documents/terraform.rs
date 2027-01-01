use super::template::UNKNOWN;
use hcl::expr::{Expression, FuncCall, ObjectKey};
use hcl::structure::{Body, Structure};
use hcl::template::{Directive, Element, Template};
use serde_yaml::{Mapping, Value};

pub(super) fn parse(text: &str) -> Option<Value> {
    Some(body(&hcl::parse(text).ok()?))
}

/// The attributes of a block are one object, because `header` and `value` are
/// two of them. A nested block is an object of its own, also when the same
/// block is there twice.
fn body(body: &Body) -> Value {
    let mut entries = Mapping::new();
    for (index, structure) in body.iter().enumerate() {
        let (key, value) = match structure {
            Structure::Attribute(attribute) => {
                let key = Value::from(attribute.key.as_str());
                (key, expression(&attribute.expr))
            }
            Structure::Block(block) => (Value::from(index), self::body(&block.body)),
        };
        entries.insert(key, value);
    }
    Value::Mapping(entries)
}

/// The strings that `expr` can be. A reference such as `var.policy` holds none.
fn expression(expr: &Expression) -> Value {
    if let Some(text) = string(expr) {
        return Value::from(text);
    }
    match expr {
        Expression::Array(items) => list(items),
        Expression::Object(object) => {
            let entries = object.iter().map(|(key, value)| {
                let key = match key {
                    ObjectKey::Identifier(name) => Value::from(name.as_str()),
                    ObjectKey::Expression(key) => expression(key),
                    _ => Value::Null,
                };
                (key, expression(value))
            });
            Value::Mapping(entries.collect())
        }
        Expression::Parenthesis(inner) => expression(inner),
        Expression::TemplateExpr(_) => alone(expr).map_or(Value::Null, |inner| expression(&inner)),
        // `jsonencode({...})` keeps the shape of what it takes.
        Expression::FuncCall(call) => list(&call.args),
        Expression::Conditional(cond) => list([&cond.true_expr, &cond.false_expr]),
        Expression::ForExpr(each) => list([&each.collection_expr, &each.value_expr]),
        Expression::Traversal(access) => expression(&access.expr),
        Expression::Variable(_) => Value::Tagged(Box::new(serde_yaml::value::TaggedValue {
            tag: serde_yaml::value::Tag::new("terraform-reference"),
            value: Value::Null,
        })),
        _ => Value::Null,
    }
}

fn list<'a>(items: impl IntoIterator<Item = &'a Expression>) -> Value {
    Value::Sequence(items.into_iter().map(expression).collect())
}

/// The text of an expression that is one string. A part that is only known when
/// Terraform runs is [`UNKNOWN`], whatever quotes it has inside.
fn string(expr: &Expression) -> Option<String> {
    match expr {
        Expression::String(text) => Some(text.clone()),
        Expression::Parenthesis(inner) => string(inner),
        Expression::TemplateExpr(text) => match alone(expr) {
            Some(inner) => string(&inner),
            None => Template::from_expr(text).ok().as_ref().map(render),
        },
        Expression::FuncCall(call) if is_call(call, &["join"]) => {
            let [separator, items @ ..] = call.args.as_slice() else {
                return None;
            };
            let parts: Option<Vec<_>> = items.iter().map(strings).collect();
            Some(parts?.concat().join(&string(separator)?))
        }
        _ => None,
    }
}

/// `expr` of a template that is only `"${expr}"`.
fn alone(template: &Expression) -> Option<Expression> {
    let Expression::TemplateExpr(text) = template else {
        return None;
    };
    match Template::from_expr(text).ok()?.elements() {
        [Element::Interpolation(only)] => Some(only.expr.clone()),
        _ => None,
    }
}

/// The items of a list of strings, or `None` for a list that is not written out.
fn strings(expr: &Expression) -> Option<Vec<String>> {
    const KEEPS_ITEMS: [&str; 7] = [
        "compact", "concat", "distinct", "flatten", "sort", "tolist", "toset",
    ];
    match expr {
        Expression::Array(items) => Some(items.iter().flat_map(item).collect()),
        Expression::Parenthesis(inner) => strings(inner),
        Expression::Conditional(cond) => {
            Some([strings(&cond.true_expr)?, strings(&cond.false_expr)?].concat())
        }
        Expression::FuncCall(call) if is_call(call, &KEEPS_ITEMS) => {
            Some(call.args.iter().flat_map(item).collect())
        }
        _ => None,
    }
}

fn item(expr: &Expression) -> Vec<String> {
    strings(expr).unwrap_or_else(|| vec![part(expr)])
}

fn is_call(call: &FuncCall, names: &[&str]) -> bool {
    call.name.namespace.is_empty() && names.contains(&call.name.name.as_str())
}

fn render(template: &Template) -> String {
    let elements = template.elements().iter().map(|element| match element {
        Element::Literal(text) => text.clone(),
        Element::Interpolation(value) => part(&value.expr),
        Element::Directive(directive) => match &**directive {
            Directive::If(choice) => {
                let other = choice.false_template.as_ref().map(render);
                render(&choice.true_template) + " " + &other.unwrap_or_default()
            }
            Directive::For(each) => render(&each.template),
        },
    });
    elements.collect()
}

/// A part of a longer string. Of a condition, both strings can be there.
fn part(expr: &Expression) -> String {
    match expr {
        Expression::Parenthesis(inner) => part(inner),
        Expression::Conditional(cond) => part(&cond.true_expr) + " " + &part(&cond.false_expr),
        _ => string(expr).unwrap_or_else(|| UNKNOWN.to_owned()),
    }
}
