use crate::idents::ident_key;
use crate::schema_state::pg_type::{format_function_type, format_type_reference};
use sqlparser::ast::{ArgMode, FunctionReturnType, OperateFunctionArg};

pub(super) fn argument_types(args: &[OperateFunctionArg]) -> Vec<String> {
    args.iter()
        .filter(|argument| argument.mode != Some(ArgMode::Out))
        .map(|argument| format_type_reference(&argument.data_type))
        .collect()
}

pub(super) fn defaulted_inputs(function: &sqlparser::ast::CreateFunction) -> usize {
    function
        .args
        .iter()
        .flatten()
        .filter(|arg| arg.mode != Some(ArgMode::Out))
        .rev()
        .take_while(|arg| arg.default_expr.is_some())
        .count()
}

pub(super) fn function_types(
    function: &sqlparser::ast::CreateFunction,
) -> (
    Vec<String>,
    Vec<Option<crate::schema_state::SqlQualifiedName>>,
) {
    use sqlparser::ast::DataType;
    let mut types: Vec<_> = function
        .args
        .iter()
        .flatten()
        .map(|arg| &arg.data_type)
        .collect();
    match &function.return_type {
        Some(FunctionReturnType::DataType(DataType::Table(Some(columns)))) => {
            types.extend(columns.iter().map(|column| &column.data_type));
        }
        Some(FunctionReturnType::SetOf(data_type) | FunctionReturnType::DataType(data_type)) => {
            types.push(data_type);
        }
        None => (),
    }
    types
        .into_iter()
        .map(|ty| {
            (
                format_function_type(ty),
                crate::schema_state::pg_type::lookup_name(ty),
            )
        })
        .unzip()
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
use crate::source::ddl::DdlDependencies;
use crate::statements::TableTokenIndex;
use std::collections::BTreeMap;

pub(super) fn body_dependencies(
    function: &sqlparser::ast::CreateFunction,
    tokens: &TableTokenIndex,
) -> DdlDependencies {
    use sqlparser::ast::CreateFunctionBody;
    let mut dependencies = DdlDependencies {
        relations: Vec::new(),
        functions: Vec::new(),
        complete: true,
    };
    if let Some(body @ (CreateFunctionBody::Return(_) | CreateFunctionBody::BeginAtomic(_))) =
        function.function_body.as_ref()
    {
        let arguments = argument_bindings(function.args.as_deref().unwrap_or(&[]), body);
        dependencies = crate::source::ddl::schema_dependencies(body, tokens, Some(&arguments));
    }
    if function
        .args
        .iter()
        .flatten()
        .any(|argument| argument.default_expr.is_some())
    {
        let defaults = crate::source::ddl::schema_dependencies(
            &function.args,
            tokens,
            Some(&Default::default()),
        );
        dependencies.relations.extend(defaults.relations);
        dependencies.functions.extend(defaults.functions);
        dependencies.complete &= defaults.complete;
    }
    dependencies
}

fn argument_bindings(
    arguments: &[OperateFunctionArg],
    body: &sqlparser::ast::CreateFunctionBody,
) -> BTreeMap<String, String> {
    use sqlparser::ast::{CreateFunctionBody, Statement};
    let may_bind_columns = matches!(
        body,
        CreateFunctionBody::BeginAtomic(block) if block.statements.iter().any(|statement| {
            matches!(statement, Statement::Delete(_) | Statement::Insert(_) | Statement::Merge(_) | Statement::Update(_))
        })
    );
    let mut types = BTreeMap::new();
    for (position, arg) in arguments
        .iter()
        .filter(|arg| arg.mode != Some(ArgMode::Out))
        .enumerate()
    {
        let ty = format_type_reference(&arg.data_type);
        if let Some(name) = arg.name.as_ref().filter(|_| !may_bind_columns) {
            types.insert(ident_key(name), ty.clone());
        }
        types.insert(format!("${}", position + 1), ty);
    }
    types
}

mod expressions;
pub(super) use expressions::dependencies as expression_dependencies;

pub(super) fn rename(
    alter: &sqlparser::ast::AlterFunction,
) -> Option<crate::schema_state::SqlSchemaAuxiliaryEvent> {
    use crate::schema_state::{
        SqlQualifiedName, SqlSchemaAuxiliaryEvent as Event, SqlSchemaFunctionRef,
    };
    use sqlparser::ast::{AlterFunctionKind, AlterFunctionOperation};
    if alter.kind != AlterFunctionKind::Function {
        return None;
    }
    let target = SqlSchemaFunctionRef {
        name: super::qualified_name(&alter.function.name)?,
        argument_types: alter.function.args.as_deref().map(argument_types),
        count_star: false,
        argument_count: None,
        unsupported_count_syntax: false,
    };
    let new = match &alter.operation {
        AlterFunctionOperation::RenameTo { new_name } => SqlQualifiedName {
            schema: None,
            name: ident_key(new_name),
        },
        AlterFunctionOperation::SetSchema { schema_name } => SqlQualifiedName {
            schema: Some(ident_key(crate::idents::object_name_ident(schema_name)?)),
            name: target.name.name.clone(),
        },
        _ => return None,
    };
    Some(Event::RenameFunction {
        target,
        new,
        conditional: false,
    })
}

pub(super) fn function_refs(
    functions: Vec<crate::source::ddl::DdlFunctionReference>,
) -> Vec<crate::schema_state::SqlSchemaFunctionRef> {
    use crate::schema_state::SqlSchemaFunctionRef;
    functions
        .into_iter()
        .filter_map(|function| {
            Some(SqlSchemaFunctionRef {
                name: super::qualified_fact(function.reference.name)?,
                argument_types: function.argument_types,
                count_star: function.count_star,
                argument_count: function.argument_count,
                unsupported_count_syntax: function.unsupported_count_syntax,
            })
        })
        .collect()
}

pub(super) fn volatile(function: &sqlparser::ast::CreateFunction) -> bool {
    matches!(
        function.behavior,
        None | Some(sqlparser::ast::FunctionBehavior::Volatile)
    )
}
