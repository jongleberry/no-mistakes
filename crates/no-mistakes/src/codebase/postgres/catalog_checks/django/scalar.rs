use super::ast::kw;
use anyhow::{bail, Result};
use ruff_python_ast::{Expr, ExprCall, Number};

fn integer(c: &ExprCall, key: &str) -> Result<String> {
    if let Some(Expr::NumberLiteral(n)) = kw(c, key) {
        if let Number::Int(value) = &n.value {
            return Ok(value.to_string());
        }
    }
    bail!("missing or computed {key}")
}

pub(super) fn scalar_type(kind: &str, c: &ruff_python_ast::ExprCall) -> Result<String> {
    Ok(match kind {
        "BigAutoField" | "BigIntegerField" | "PositiveBigIntegerField" => "bigint".into(),
        "AutoField" | "IntegerField" | "PositiveIntegerField" => "integer".into(),
        "SmallAutoField" | "SmallIntegerField" | "PositiveSmallIntegerField" => "smallint".into(),
        "UUIDField" => "uuid".into(),
        "BooleanField" | "NullBooleanField" => "boolean".into(),
        "DateTimeField" => "timestamp with time zone".into(),
        "DateField" => "date".into(),
        "TextField" => "text".into(),
        "JSONField" => "jsonb".into(),
        "FloatField" => "double precision".into(),
        "TimeField" => "time".into(),
        "BinaryField" => "bytea".into(),
        "DurationField" => "interval".into(),
        "IPAddressField" | "GenericIPAddressField" => "inet".into(),
        "DecimalField" => format!(
            "numeric({}, {})",
            integer(c, "max_digits")?,
            integer(c, "decimal_places")?
        ),
        _ => {
            let default = match kind {
                "CharField" => None,
                "SlugField" => Some(50),
                "URLField" => Some(200),
                "EmailField" => Some(254),
                "FileField" | "FilePathField" | "ImageField" => Some(100),
                _ => bail!("custom or unsupported field {kind}"),
            };
            match kw(c, "max_length") {
                None => default.map_or_else(|| "varchar".into(), |n| format!("varchar({n})")),
                Some(Expr::NoneLiteral(_)) => "varchar".into(),
                Some(_) => format!("varchar({})", integer(c, "max_length")?),
            }
        }
    })
}
