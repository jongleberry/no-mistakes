use super::{array_element, is_serial_type};
use crate::idents::ident_key;
use crate::schema_state::SqlQualifiedName;
use sqlparser::ast::{DataType, TimezoneInfo};

pub(in crate::schema_state) fn lookup_name(mut data_type: &DataType) -> Option<SqlQualifiedName> {
    while let Some(element) = array_element(data_type) {
        data_type = element;
    }
    let name = match data_type {
        DataType::Custom(name, _) if !is_serial_type(data_type) => {
            let mut parts = name.0.iter().rev();
            return Some(SqlQualifiedName {
                name: ident_key(parts.next()?.as_ident()?),
                schema: parts.next().and_then(|part| part.as_ident()).map(ident_key),
            });
        }
        DataType::Bool => "bool",
        DataType::Int2(_) => "int2",
        DataType::Int4(_) => "int4",
        DataType::Int8(_) => "int8",
        DataType::Float4 => "float4",
        DataType::Float8 => "float8",
        DataType::Text => "text",
        DataType::Bytea => "bytea",
        DataType::Uuid => "uuid",
        DataType::Date => "date",
        DataType::JSON => "json",
        DataType::JSONB => "jsonb",
        DataType::Regclass => "regclass",
        DataType::Timestamp(_, TimezoneInfo::Tz) => "timestamptz",
        DataType::Time(_, TimezoneInfo::Tz) => "timetz",
        DataType::VarBit(_) => "varbit",
        _ => return None,
    };
    Some(SqlQualifiedName {
        schema: None,
        name: name.into(),
    })
}
