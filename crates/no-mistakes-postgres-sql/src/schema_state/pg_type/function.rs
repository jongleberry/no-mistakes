use super::{array_element, format_custom, format_pg_type, format_temporal, TYPE_ALIASES};
use crate::idents::ident_key;
use sqlparser::ast::DataType;

pub fn format_function_type(data_type: &DataType) -> String {
    if let Some(mut inner) = array_element(data_type) {
        while let Some(nested) = array_element(inner) {
            inner = nested;
        }
        let inner = format_function_type(inner);
        return if inner.ends_with("[]") {
            inner
        } else {
            format!("{inner}[]")
        };
    }
    match data_type {
        DataType::Char(_) | DataType::Character(_) => "character".into(),
        DataType::Varchar(_) | DataType::CharVarying(_) | DataType::CharacterVarying(_) => {
            "character varying".into()
        }
        DataType::Bit(_) => "bit".into(),
        DataType::VarBit(_) | DataType::BitVarying(_) => "bit varying".into(),
        DataType::Numeric(_) | DataType::Decimal(_) | DataType::Dec(_) => "numeric".into(),
        DataType::Timestamp(_, tz) => format_temporal("timestamp", None, tz),
        DataType::Time(_, tz) => format_temporal("time", None, tz),
        DataType::Interval { .. } => "interval".into(),
        DataType::Custom(name, _) => {
            qualified_builtin_signature(name).unwrap_or_else(|| format_custom(name, &[]))
        }
        other => format_pg_type(other),
    }
}

pub(crate) fn format_type_reference(data_type: &DataType) -> String {
    let display = format_function_type(data_type);
    if super::lookup_name(data_type).is_some_and(|name| {
        name.schema.as_deref() == Some("pg_catalog")
            && super::is_catalog_builtin_type_name(&name.name)
    }) {
        format!("pg_catalog.{display}")
    } else {
        display
    }
}

fn qualified_builtin_signature(name: &sqlparser::ast::ObjectName) -> Option<String> {
    let [schema, name] = name.0.as_slice() else {
        return None;
    };
    if ident_key(schema.as_ident()?) != "pg_catalog" {
        return None;
    }
    let physical = crate::migration::pg_catalog_type_alias(&ident_key(name.as_ident()?))?;
    let base = physical.strip_prefix("pg_catalog.")?;
    let (base, suffix) = base
        .strip_suffix("[]")
        .map_or((base, ""), |scalar| (scalar, "[]"));
    let display = builtin_display_name(base);
    Some(format!("{display}{suffix}"))
}

pub(super) fn builtin_display_name(base: &str) -> &str {
    match base {
        "bpchar" => "character",
        "char" => r#""char""#,
        "varbit" => "bit varying",
        "timestamp" => "timestamp without time zone",
        "time" => "time without time zone",
        scalar => TYPE_ALIASES
            .iter()
            .find_map(|(name, alias)| (*name == scalar).then_some(*alias))
            .unwrap_or(scalar),
    }
}
