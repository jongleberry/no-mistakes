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
use crate::schema_state::{call_arguments::known_signature, SqlSchemaFunctionRef};
use std::collections::BTreeMap;
use std::ops::ControlFlow;

pub(super) fn body_calls(function: &sqlparser::ast::CreateFunction) -> Vec<SqlSchemaFunctionRef> {
    use sqlparser::ast::{CreateFunctionBody, Expr};
    let Some(body @ (CreateFunctionBody::Return(_) | CreateFunctionBody::BeginAtomic(_))) =
        function.function_body.as_ref()
    else {
        return Vec::new();
    };
    let arguments: BTreeMap<_, _> = project_arguments(function.args.as_deref().unwrap_or(&[]))
        .into_iter()
        .filter_map(|arg| arg.name.map(|name| (name, arg.data_type)))
        .collect();
    let mut calls = Vec::new();
    let _: ControlFlow<()> = crate::erased_visit_fn::visit_expressions(body, |expr| {
        if let Expr::Function(call) = expr {
            if let Some(name) = super::qualified_name(&call.name) {
                calls.push(SqlSchemaFunctionRef {
                    name,
                    argument_types: known_signature(call, &arguments),
                });
            }
        }
        ControlFlow::Continue(())
    });
    calls
}
