use super::{allowed_keys, layer, Layer, Object};
use anyhow::{bail, ensure, Context, Result};
use oxc_ast::ast::{Expression, ObjectPropertyKind, Statement};
use serde_json::Value;
use std::path::Path;

pub(super) fn parse(path: &Path, source: &str) -> Result<Vec<Layer>> {
    no_mistakes_core::ast::with_program(path, source, |program, _| {
        let [Statement::ExportDefaultDeclaration(export)] = program.body.as_slice() else {
            bail!("expected one literal default export");
        };
        ensure!(
            program.directives.is_empty(),
            "unsupported config directives"
        );
        let Some(Expression::ArrayExpression(array)) = export.declaration.as_expression() else {
            bail!("expected a literal config array");
        };
        array
            .elements
            .iter()
            .map(|element| {
                let expression = element.as_expression().context("expected config object")?;
                let Value::Object(value) = literal(expression, 0)? else {
                    bail!("expected config object");
                };
                allowed_keys(&value, &["name", "files", "rules", "languageOptions"])?;
                if let Some(language) = value.get("languageOptions") {
                    allowed_keys(
                        language.as_object().context("expected language options")?,
                        &["globals"],
                    )?;
                }
                layer(&value, true)
            })
            .collect()
    })?
}

fn literal(expression: &Expression<'_>, depth: usize) -> Result<Value> {
    ensure!(depth < 32, "config literals nested too deeply");
    Ok(match expression {
        Expression::StringLiteral(value) => Value::String(
            value
                .value
                .as_str()
                .context("unsupported surrogate in config string")?
                .to_owned(),
        ),
        Expression::NumericLiteral(value) => Value::Number(
            serde_json::Number::from_f64(value.value).context("invalid numeric literal")?,
        ),
        Expression::BooleanLiteral(value) => Value::Bool(value.value),
        Expression::NullLiteral(_) => Value::Null,
        Expression::ArrayExpression(value) => Value::Array(
            value
                .elements
                .iter()
                .map(|entry| {
                    literal(
                        entry.as_expression().context("unsupported array element")?,
                        depth + 1,
                    )
                })
                .collect::<Result<_>>()?,
        ),
        Expression::ObjectExpression(value) => {
            let mut object = Object::new();
            for prop in &value.properties {
                let prop = match prop {
                    ObjectPropertyKind::ObjectProperty(prop) => prop,
                    ObjectPropertyKind::SpreadProperty(_) => bail!("unsupported object spread"),
                    ObjectPropertyKind::MethodProperty(_) => bail!("unsupported object property"),
                };
                ensure!(
                    !prop.key.is_computed() && !prop.shorthand,
                    "unsupported object property"
                );
                let key = prop
                    .key
                    .static_name()
                    .and_then(|name| name.into_cow_str())
                    .context("expected UTF-8 literal key")?
                    .into_owned();
                ensure!(
                    key != "__proto__"
                        && object
                            .insert(key, literal(&prop.value, depth + 1)?)
                            .is_none(),
                    "ambiguous object key"
                );
            }
            Value::Object(object)
        }
        _ => bail!("unsupported dynamic lint configuration"),
    })
}
