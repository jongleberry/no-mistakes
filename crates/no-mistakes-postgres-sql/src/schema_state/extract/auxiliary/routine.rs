use crate::idents::ident_key;
use crate::schema_state::pg_type::format_function_type;
use sqlparser::ast::{ArgMode, FunctionReturnType, OperateFunctionArg};

pub(super) fn argument_types(args: &[OperateFunctionArg]) -> Vec<String> {
    args.iter()
        .filter(|argument| argument.mode != Some(ArgMode::Out))
        .map(|argument| format_function_type(&argument.data_type))
        .collect()
}

pub(super) fn function_types(function: &sqlparser::ast::CreateFunction) -> Vec<String> {
    use sqlparser::ast::DataType;
    let mut types: Vec<_> = function
        .args
        .iter()
        .flatten()
        .map(|arg| format_function_type(&arg.data_type))
        .collect();
    match &function.return_type {
        Some(FunctionReturnType::DataType(DataType::Table(Some(columns)))) => {
            types.extend(
                columns
                    .iter()
                    .map(|column| format_function_type(&column.data_type)),
            );
        }
        Some(FunctionReturnType::SetOf(data_type) | FunctionReturnType::DataType(data_type)) => {
            types.push(format_function_type(data_type));
        }
        None => (),
    }
    types
}

pub(super) fn project_arguments(
    args: &[OperateFunctionArg],
) -> Vec<crate::schema_state::SchemaFunctionArgument> {
    args.iter()
        .map(|arg| crate::schema_state::SchemaFunctionArgument {
            name: arg.name.as_ref().map(ident_key),
            mode: arg
                .mode
                .as_ref()
                .filter(|mode| **mode != ArgMode::In)
                .map(ToString::to_string),
            data_type: format_function_type(&arg.data_type),
            enum_type: None,
        })
        .collect()
}
