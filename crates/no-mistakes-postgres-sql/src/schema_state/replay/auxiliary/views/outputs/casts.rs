use crate::output_label::type_label;
use crate::schema_state::{pg_type, SchemaState};
use sqlparser::ast::DataType;

pub(super) fn builtin_type(
    state: &SchemaState,
    data_type: &DataType,
    known_path: bool,
) -> Option<String> {
    proven(state, data_type, known_path).then(|| pg_type::format_pg_type(data_type))
}

fn proven(state: &SchemaState, data_type: &DataType, known_path: bool) -> bool {
    match data_type {
        DataType::SmallInt(_)
        | DataType::Int(_)
        | DataType::Integer(_)
        | DataType::BigInt(_)
        | DataType::Boolean
        | DataType::Real
        | DataType::DoublePrecision
        | DataType::Numeric(_)
        | DataType::Decimal(_)
        | DataType::Dec(_)
        | DataType::Varchar(_)
        | DataType::CharVarying(_)
        | DataType::CharacterVarying(_) => true,
        DataType::Custom(..) => false,
        DataType::Array(..) => pg_type::array_element(data_type)
            .is_some_and(|element| proven(state, element, known_path)),
        _ => type_label(data_type).is_some_and(|name| {
            let temp_type = ("pg_temp".into(), name);
            known_path
                && super::super::aggregates::catalog_is_first(state)
                && !state.has_unmodeled_temp_tables
                && !state.relations.contains_key(&temp_type)
                && !state.enums.contains_key(&temp_type)
        }),
    }
}
