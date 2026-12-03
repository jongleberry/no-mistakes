//! Normalize sqlparser `DataType` AST nodes to PostgreSQL `format_type` spellings.
use crate::idents::ident_key;
use sqlparser::ast::{ArrayElemTypeDef, CharacterLength, DataType, ExactNumberInfo, TimezoneInfo};

pub(super) fn is_serial_type(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Custom(name, _) if name.0.len() == 1 && name.0[0].as_ident().is_some_and(|ident| {
            let lower = ident_key(ident);
            matches!(lower.as_str(), "serial" | "serial4" | "bigserial" | "serial8" | "smallserial" | "serial2")
        })
    )
}

pub(super) fn format_pg_type(data_type: &DataType) -> String {
    match data_type {
        DataType::Array(ArrayElemTypeDef::SquareBracket(inner, _))
        | DataType::Array(ArrayElemTypeDef::AngleBracket(inner))
        | DataType::Array(ArrayElemTypeDef::Parenthesis(inner))
        | DataType::Array(ArrayElemTypeDef::ParenthesisNotNull(inner))
        | DataType::Array(ArrayElemTypeDef::Qualified(inner, _)) => {
            format!("{}[]", format_pg_type(inner))
        }
        DataType::SmallInt(_) | DataType::Int2(_) => "smallint".to_string(),
        DataType::Int(_) | DataType::Integer(_) | DataType::Int4(_) => "integer".to_string(),
        DataType::BigInt(_) | DataType::Int8(_) => "bigint".to_string(),
        DataType::Real | DataType::Float4 => "real".to_string(),
        DataType::Double(_) | DataType::DoublePrecision | DataType::Float8 => {
            "double precision".to_string()
        }
        DataType::Boolean | DataType::Bool => "boolean".to_string(),
        DataType::Text => "text".to_string(),
        DataType::Bytea => "bytea".to_string(),
        DataType::Uuid => "uuid".to_string(),
        DataType::JSON => "json".to_string(),
        DataType::JSONB => "jsonb".to_string(),
        DataType::Date => "date".to_string(),
        DataType::Interval { .. } => "interval".to_string(),
        DataType::Varchar(len) | DataType::CharacterVarying(len) => {
            format_char("character varying", *len)
        }
        DataType::Char(len) | DataType::Character(len) => format_char("character", *len),
        DataType::Numeric(info) | DataType::Decimal(info) | DataType::Dec(info) => {
            format_numeric(info)
        }
        DataType::Timestamp(precision, tz) => format_temporal("timestamp", *precision, tz),
        DataType::Time(precision, tz) => format_temporal("time", *precision, tz),
        DataType::Custom(name, modifiers) => format_custom(name, modifiers),
        other => other.to_string().to_ascii_lowercase(),
    }
}

fn format_char(base: &str, length: Option<CharacterLength>) -> String {
    match length {
        Some(CharacterLength::IntegerLength { length, .. }) => format!("{base}({length})"),
        _ => base.to_string(),
    }
}

fn format_numeric(info: &ExactNumberInfo) -> String {
    match info {
        ExactNumberInfo::None => "numeric".to_string(),
        ExactNumberInfo::Precision(p) => format!("numeric({p})"),
        ExactNumberInfo::PrecisionAndScale(p, s) => format!("numeric({p},{s})"),
    }
}

fn format_temporal(base: &str, precision: Option<u64>, tz: &TimezoneInfo) -> String {
    let suffix = match tz {
        TimezoneInfo::WithTimeZone | TimezoneInfo::Tz => "with time zone",
        TimezoneInfo::WithoutTimeZone | TimezoneInfo::None => "without time zone",
    };
    match precision {
        Some(p) => format!("{base}({p}) {suffix}"),
        None => format!("{base} {suffix}"),
    }
}

fn format_custom(
    name: &sqlparser::ast::ObjectName,
    modifiers: &[sqlparser::ast::TypeModifier],
) -> String {
    let parts: Vec<_> = name
        .0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect();
    let mods = modifiers
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    if parts.len() == 1 {
        let base = match parts[0].as_str() {
            "serial" | "serial4" | "int4" => "integer",
            "bigserial" | "serial8" | "int8" => "bigint",
            "smallserial" | "serial2" | "int2" => "smallint",
            "timestamptz" => "timestamp with time zone",
            "timetz" => "time with time zone",
            "bool" => "boolean",
            "float4" => "real",
            "float8" => "double precision",
            "bpchar" => "character",
            "varchar" => "character varying",
            other => other,
        };
        if mods.is_empty() {
            base.to_string()
        } else {
            format!("{base}({mods})")
        }
    } else {
        let joined = parts.join(".");
        if mods.is_empty() {
            joined
        } else {
            format!("{joined}({mods})")
        }
    }
}
