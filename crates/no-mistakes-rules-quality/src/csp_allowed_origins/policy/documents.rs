//! Parses the file formats that hold data, so a header name belongs to its
//! value however the file spreads the two over lines.
use hcl::expr::{Expression, ObjectKey};
use hcl::structure::{Body, Structure};
use no_mistakes_workflow_topology::structured_value::parse_structured_value;
use serde::Deserialize;
use serde_yaml::{Mapping, Value};
use std::path::Path;

/// `None` for other formats and for text that does not parse, such as a
/// template.
pub(super) fn parse(path: &Path, text: &str) -> Option<Vec<Value>> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let text = text.trim_start_matches('\u{feff}');
    match extension.as_str() {
        "json" | "jsonc" => Some(vec![parse_structured_value(path, text).ok()?]),
        "yml" | "yaml" => serde_yaml::Deserializer::from_str(text)
            .map(Value::deserialize)
            .collect::<Result<_, _>>()
            .ok(),
        "toml" => Some(vec![toml::from_str(text).ok()?]),
        "tf" | "tfvars" | "hcl" => Some(vec![body(&hcl::parse(text).ok()?)]),
        _ => None,
    }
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

/// The strings that `expr` holds. A reference such as `var.policy` holds none.
fn expression(expr: &Expression) -> Value {
    match expr {
        Expression::String(text) => Value::from(text.as_str()),
        Expression::TemplateExpr(template) => Value::from(template.to_string()),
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
        // `join("; ", [...])` and `jsonencode({...})` keep the shape of what
        // they take.
        Expression::FuncCall(call) => list(&call.args),
        Expression::Conditional(cond) => list([&cond.true_expr, &cond.false_expr]),
        Expression::ForExpr(each) => list([&each.collection_expr, &each.value_expr]),
        _ => Value::Null,
    }
}

fn list<'a>(items: impl IntoIterator<Item = &'a Expression>) -> Value {
    Value::Sequence(items.into_iter().map(expression).collect())
}
