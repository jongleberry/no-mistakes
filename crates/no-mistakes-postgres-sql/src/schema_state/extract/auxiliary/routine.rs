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
        dependencies = crate::source::ddl::schema_dependencies(body, tokens, &arguments);
    }
    if function
        .args
        .iter()
        .flatten()
        .any(|argument| argument.default_expr.is_some())
    {
        let defaults =
            crate::source::ddl::schema_dependencies(&function.args, tokens, &Default::default());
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
        let ty = format_function_type(&arg.data_type);
        if let Some(name) = arg.name.as_ref().filter(|_| !may_bind_columns) {
            types.insert(ident_key(name), ty.clone());
        }
        types.insert(format!("${}", position + 1), ty);
    }
    types
}

pub(super) fn expression_dependencies(
    function: &sqlparser::ast::CreateFunction,
) -> (Vec<String>, Vec<crate::schema_state::SqlQualifiedName>) {
    use crate::erased_visit_fn::visit_expressions;
    use sqlparser::ast::{CreateFunctionBody, DataType, Expr};
    use std::ops::ControlFlow;

    let mut types = std::collections::BTreeSet::new();
    let mut relations = std::collections::BTreeSet::new();
    let mut collect = |node: &Expr| -> ControlFlow<()> {
        if let Some(reference) = crate::schema_state::regclass::reference(node) {
            if let crate::schema_state::regclass::Reference::Name(relation) = reference {
                relations.insert(relation);
            }
            return ControlFlow::Continue(());
        }
        if let Some(data_type) = crate::schema_state::oid_literals::regtype_literal(node) {
            types.insert(format_function_type(&data_type));
            return ControlFlow::Continue(());
        }
        let data_type = match node {
            Expr::Cast { data_type, .. } => data_type,
            Expr::TypedString(typed) => &typed.data_type,
            _ => return ControlFlow::Continue(()),
        };
        let mut element = data_type;
        while let Some(nested) = crate::schema_state::pg_type::array_element(element) {
            element = nested;
        }
        if matches!(element, DataType::Custom(..)) {
            types.insert(format_function_type(data_type));
        }
        ControlFlow::Continue(())
    };
    if let Some(body @ (CreateFunctionBody::Return(_) | CreateFunctionBody::BeginAtomic(_))) =
        function.function_body.as_ref()
    {
        let _ = visit_expressions(body, &mut collect);
    }
    for default in function
        .args
        .iter()
        .flatten()
        .filter_map(|arg| arg.default_expr.as_ref())
    {
        let _ = visit_expressions(default, &mut collect);
    }
    (types.into_iter().collect(), relations.into_iter().collect())
}

pub(super) fn rename(
    alter: &sqlparser::ast::AlterFunction,
) -> Option<crate::schema_state::SqlSchemaAuxiliaryEvent> {
    use crate::schema_state::{SqlSchemaAuxiliaryEvent as Event, SqlSchemaFunctionRef};
    use sqlparser::ast::{AlterFunctionKind, AlterFunctionOperation};
    let AlterFunctionOperation::RenameTo { new_name } = &alter.operation else {
        return None;
    };
    if alter.kind != AlterFunctionKind::Function {
        return None;
    }
    Some(Event::RenameFunction {
        target: SqlSchemaFunctionRef {
            name: super::qualified_name(&alter.function.name)?,
            argument_types: alter.function.args.as_deref().map(argument_types),
        },
        new: ident_key(new_name),
        conditional: false,
    })
}
