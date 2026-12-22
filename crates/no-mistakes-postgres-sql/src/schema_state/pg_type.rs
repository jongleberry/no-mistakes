//! Normalize sqlparser `DataType` AST nodes to PostgreSQL `format_type` spellings.
use crate::idents::{ident_key, pg_quote_ident};
use sqlparser::ast::{ArrayElemTypeDef, CharacterLength, DataType, ExactNumberInfo, TimezoneInfo};

mod array_names;
pub(super) use array_names::catalog_array_display;
pub use array_names::{catalog_column_display, may_name_generated_array};
mod builtin_format;
mod function;
mod parse;
pub use builtin_format::is_builtin_format_type;
pub use function::format_function_type;
pub(crate) use function::format_type_reference;
pub use parse::canonical_pg_type_name;

#[doc(hidden)]
pub fn is_catalog_builtin_type_name(name: &str) -> bool {
    crate::migration::pg_catalog_type_alias(name).is_some()
}

#[doc(hidden)]
pub fn catalog_name_for_display_type(display: &str) -> &str {
    const NAMES: &[(&str, &str)] = &[
        ("smallint", "int2"),
        ("integer", "int4"),
        ("bigint", "int8"),
        ("real", "float4"),
        ("double precision", "float8"),
        ("boolean", "bool"),
        ("character", "bpchar"),
        ("character varying", "varchar"),
        ("bit varying", "varbit"),
        ("timestamp with time zone", "timestamptz"),
        ("timestamp without time zone", "timestamp"),
        ("time with time zone", "timetz"),
        ("time without time zone", "time"),
    ];
    NAMES
        .iter()
        .find_map(|(sql, catalog)| (*sql == display).then_some(*catalog))
        .unwrap_or(display)
}
mod lookup;
pub(super) use lookup::lookup_name;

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
    if let Some(mut inner) = array_element(data_type) {
        while let Some(nested) = array_element(inner) {
            inner = nested;
        }
        return format!("{}[]", format_pg_type(inner));
    }
    match data_type {
        DataType::SmallInt(_) | DataType::Int2(_) => "smallint".to_string(),
        DataType::Int(_) | DataType::Integer(_) | DataType::Int4(_) => "integer".to_string(),
        DataType::BigInt(_) | DataType::Int8(_) => "bigint".to_string(),
        DataType::Float(ExactNumberInfo::Precision(1..=24)) | DataType::Real | DataType::Float4 => {
            "real".to_string()
        }
        DataType::Float(_) | DataType::Double(_) | DataType::DoublePrecision | DataType::Float8 => {
            "double precision".to_string()
        }
        DataType::Boolean | DataType::Bool => "boolean".to_string(),
        DataType::Text => "text".to_string(),
        DataType::Bytea => "bytea".to_string(),
        DataType::Uuid => "uuid".to_string(),
        DataType::JSON => "json".to_string(),
        DataType::JSONB => "jsonb".to_string(),
        DataType::Date => "date".to_string(),
        DataType::Varchar(len) | DataType::CharacterVarying(len) | DataType::CharVarying(len) => {
            format_char("character varying", *len)
        }
        DataType::Char(None) | DataType::Character(None) => "character(1)".to_string(),
        DataType::Char(len) | DataType::Character(len) => format_char("character", *len),
        DataType::Bit(None) => "bit(1)".to_string(),
        DataType::VarBit(Some(len)) => format!("bit varying({len})"),
        DataType::VarBit(None) => "bit varying".to_string(),
        DataType::Numeric(info) | DataType::Decimal(info) | DataType::Dec(info) => {
            format_numeric(info)
        }
        DataType::Timestamp(precision, tz) => format_temporal("timestamp", *precision, tz),
        DataType::Time(precision, tz) => format_temporal("time", *precision, tz),
        DataType::Custom(name, modifiers) => format_custom(name, modifiers),
        other => other.to_string().to_ascii_lowercase(),
    }
}

pub(super) fn array_element(data_type: &DataType) -> Option<&DataType> {
    match data_type {
        DataType::Array(ArrayElemTypeDef::SquareBracket(inner, _))
        | DataType::Array(ArrayElemTypeDef::AngleBracket(inner))
        | DataType::Array(ArrayElemTypeDef::Parenthesis(inner))
        | DataType::Array(ArrayElemTypeDef::ParenthesisNotNull(inner))
        | DataType::Array(ArrayElemTypeDef::Qualified(inner, _)) => Some(inner),
        _ => None,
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
        ExactNumberInfo::Precision(p) => format!("numeric({p},0)"),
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
    let parts: Vec<_> = name.0.iter().filter_map(|part| part.as_ident()).collect();
    let mods = modifiers
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let base = match parts.as_slice() {
        [ident] => format_type_alias(ident, !mods.is_empty()),
        _ => parts
            .iter()
            .map(|ident| pg_quote_ident(&ident_key(ident)))
            .collect::<Vec<_>>()
            .join("."),
    };
    if mods.is_empty() {
        base
    } else {
        format!("{base}({mods})")
    }
}

const TYPE_ALIASES: &[(&str, &str)] = &[
    ("int4", "integer"),
    ("int8", "bigint"),
    ("int2", "smallint"),
    ("timestamptz", "timestamp with time zone"),
    ("timetz", "time with time zone"),
    ("bool", "boolean"),
    ("float4", "real"),
    ("float8", "double precision"),
    ("varchar", "character varying"),
];

fn format_type_alias(ident: &sqlparser::ast::Ident, has_modifiers: bool) -> String {
    const SERIAL_ALIASES: &[(&str, &str)] = &[
        ("serial", "integer"),
        ("serial4", "integer"),
        ("bigserial", "bigint"),
        ("serial8", "bigint"),
        ("smallserial", "smallint"),
        ("serial2", "smallint"),
    ];
    let name = ident_key(ident);
    if let Some((_, alias)) = SERIAL_ALIASES.iter().find(|(key, _)| *key == name) {
        return (*alias).to_string();
    }
    if ident.quote_style.is_none() {
        if name == "bpchar" && has_modifiers {
            return "character".to_string();
        }
        if let Some((_, alias)) = TYPE_ALIASES.iter().find(|(key, _)| *key == name) {
            return (*alias).to_string();
        }
    }
    pg_quote_ident(&name)
}

#[cfg(test)]
mod tests;
