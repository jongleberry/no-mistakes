use sqlparser::ast::{ArrayElemTypeDef, DataType, ExactNumberInfo, Ident, TimezoneInfo};

pub(super) fn canonical_type(data_type: &DataType) -> String {
    use DataType::*;
    match data_type {
        Int(_) | Int4(_) | Integer(_) => "INTEGER",
        Int2(_) | SmallInt(_) => "SMALLINT",
        Int8(_) | BigInt(_) => "BIGINT",
        Bool | Boolean => "BOOLEAN",
        Float4 | Real | Float(ExactNumberInfo::Precision(1..=24)) => "REAL",
        Float8
        | DoublePrecision
        | Float(ExactNumberInfo::None | ExactNumberInfo::Precision(25..=53)) => "DOUBLE PRECISION",
        Dec(_) | Decimal(_) | Numeric(_) => "NUMERIC",
        CharVarying(_) | CharacterVarying(_) | Varchar(_) => "VARCHAR",
        Char(_) | Character(_) => "BPCHAR",
        Timestamp(_, TimezoneInfo::WithTimeZone | TimezoneInfo::Tz) => "TIMESTAMPTZ",
        Timestamp(_, _) => "TIMESTAMP",
        Time(_, TimezoneInfo::WithTimeZone | TimezoneInfo::Tz) => "TIMETZ",
        Time(_, _) => "TIME",
        Array(
            ArrayElemTypeDef::SquareBracket(inner, _) | ArrayElemTypeDef::Qualified(inner, _),
        ) => {
            let element = canonical_type(inner);
            return if element.ends_with("[]") {
                element
            } else {
                format!("{element}[]")
            };
        }
        Custom(name, _) => {
            return super::parts(name)
                .map(|parts| catalog_alias(&parts).unwrap_or_else(|| custom_name(parts)))
                .unwrap_or_else(|| data_type.to_string());
        }
        _ => return data_type.to_string(),
    }
    .into()
}

fn catalog_alias(names: &[String]) -> Option<String> {
    let (name, qualified) = match names {
        [name] => (name.as_str(), false),
        [schema, name] if schema == "pg_catalog" => (name.as_str(), true),
        _ => return None,
    };
    let (scalar, array) = name
        .strip_prefix('_')
        .map_or((name, false), |name| (name, true));
    if !qualified && !array && scalar != "bpchar" {
        return None;
    }
    let canonical = match scalar {
        "int2" => "SMALLINT",
        "int4" => "INTEGER",
        "int8" => "BIGINT",
        "bool" => "BOOLEAN",
        "float4" => "REAL",
        "float8" => "DOUBLE PRECISION",
        "numeric" => "NUMERIC",
        "varchar" => "VARCHAR",
        "bpchar" => "BPCHAR",
        "text" => "TEXT",
        "timestamp" => "TIMESTAMP",
        "timestamptz" => "TIMESTAMPTZ",
        "time" => "TIME",
        "timetz" => "TIMETZ",
        _ => return None,
    };
    Some(if array {
        format!("{canonical}[]")
    } else {
        canonical.into()
    })
}

fn custom_name(mut parts: Vec<String>) -> String {
    if parts.len() == 1 {
        parts.insert(0, "public".into());
    }
    parts
        .into_iter()
        .map(|part| Ident::with_quote('"', part).to_string())
        .collect::<Vec<_>>()
        .join(".")
}
