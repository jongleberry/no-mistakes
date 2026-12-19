use super::{normalize_ident, normalize_object_name, FunctionDefinition};
use no_mistakes_postgres_sql::{idents::ident_key, schema_state::object_type_identity_parts};
use sqlparser::ast::{
    ArgMode, ArrayElemTypeDef, DataType, FunctionReturnType, Ident, ObjectName, ObjectNamePart,
};
use std::fmt::Write as _;

pub(super) fn normalize_signature_types(
    function: &mut sqlparser::ast::CreateFunction,
    input: &FunctionDefinition,
) {
    let observed_path;
    let search_path = if input.observed {
        observed_path = vec!["pg_catalog".to_string(), input.schema.to_string()];
        observed_path.as_slice()
    } else {
        &[]
    };
    let mut position = 0;
    if let Some(args) = function.args.as_mut() {
        for arg in args {
            if arg.mode == Some(ArgMode::In) {
                arg.mode = None;
            }
            if let Some(name) = arg.name.as_mut() {
                normalize_ident(name);
            }
            normalize_type(&mut arg.data_type, input, search_path, &mut position);
        }
    }
    match function.return_type.as_mut() {
        Some(FunctionReturnType::DataType(data_type))
        | Some(FunctionReturnType::SetOf(data_type)) => {
            normalize_type(data_type, input, search_path, &mut position);
        }
        _ => {}
    }
}

fn normalize_type(
    data_type: &mut DataType,
    input: &FunctionDefinition,
    search_path: &[String],
    position: &mut usize,
) {
    match data_type {
        DataType::Int2(length) => *data_type = DataType::SmallInt(*length),
        DataType::Int(length) | DataType::Int4(length) => *data_type = DataType::Integer(*length),
        DataType::Int8(length) => *data_type = DataType::BigInt(*length),
        DataType::Bool => *data_type = DataType::Boolean,
        _ => {}
    }
    match data_type {
        DataType::Custom(name, _) => {
            let current = take_position(position);
            normalize_object_name(name);
            let identity = if input.observed {
                let parts = name
                    .0
                    .iter()
                    .filter_map(|part| part.as_ident().map(ident_key))
                    .collect::<Vec<_>>();
                object_type_identity_parts(&parts, input.state, search_path)
            } else {
                input
                    .signature_type_identities
                    .and_then(|identities| identities.get(current))
                    .cloned()
                    .flatten()
            };
            if let Some((owner, type_name)) = identity {
                *name = ObjectName(vec![
                    ObjectNamePart::Identifier(encoded_ident(&owner)),
                    ObjectNamePart::Identifier(encoded_ident(&type_name)),
                ]);
            } else {
                strip_schema(name, input.schema);
            }
        }
        DataType::Array(ArrayElemTypeDef::AngleBracket(inner))
        | DataType::Array(ArrayElemTypeDef::SquareBracket(inner, _))
        | DataType::Array(ArrayElemTypeDef::Parenthesis(inner))
        | DataType::Array(ArrayElemTypeDef::ParenthesisNotNull(inner))
        | DataType::Array(ArrayElemTypeDef::Qualified(inner, _)) => {
            normalize_type(inner, input, search_path, position);
        }
        DataType::Table(Some(columns)) => {
            for column in columns {
                normalize_type(&mut column.data_type, input, search_path, position);
            }
        }
        _ => {
            take_position(position);
        }
    }
}

fn take_position(position: &mut usize) -> usize {
    let current = *position;
    *position += 1;
    current
}

fn encoded_ident(value: &str) -> Ident {
    let mut encoded = String::from("type_");
    for byte in value.bytes() {
        write!(encoded, "{byte:02x}").expect("writing to a string cannot fail");
    }
    Ident::new(encoded)
}

fn strip_schema(name: &mut ObjectName, schema: &str) {
    if name.0.len() > 1
        && name
            .0
            .first()
            .and_then(|part| part.as_ident())
            .is_some_and(|part| ident_key(part) == schema)
    {
        name.0.remove(0);
    }
}
