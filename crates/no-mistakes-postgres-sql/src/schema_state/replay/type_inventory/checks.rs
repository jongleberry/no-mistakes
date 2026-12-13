use crate::idents::ident_key;
use crate::schema_state::{SchemaColumn, SchemaState, SqlQualifiedName, SqlSchemaConstraintDef};
use sqlparser::ast::{
    DataType, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName,
};
use std::ops::ControlFlow;

pub(super) fn executes(
    state: &SchemaState,
    table: &SqlQualifiedName,
    constraint: &SqlSchemaConstraintDef,
) -> bool {
    let SqlSchemaConstraintDef::Check {
        expression,
        validated: true,
        ..
    } = constraint
    else {
        return false;
    };
    let columns = super::super::resolve::relation_key(state, table)
        .and_then(|key| state.relations.get(&key))
        .filter(|relation| relation.coverage.columns.is_proven())
        .map_or(&[][..], |relation| relation.columns.as_slice());
    check_calls_routine(expression, columns)
}

pub(in crate::schema_state::replay) fn check_calls_routine(
    expr: &Expr,
    columns: &[SchemaColumn],
) -> bool {
    // Keep walking siblings and arguments. A catalog spelling alone says
    // nothing about overload selection or user-defined conversions.
    crate::erased_visit_fn::visit_expressions(expr, |node| match node {
        Expr::Function(call) if !safe_length(call, columns) => ControlFlow::Break(()),
        _ if crate::routine_syntax::overloadable_builtin_form(node) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    })
    .is_break()
}

fn catalog_name(name: &ObjectName, expected: &str) -> bool {
    matches!(name.0.as_slice(), [schema, object]
        if schema.as_ident().is_some_and(|id| ident_key(id) == "pg_catalog")
        && object.as_ident().is_some_and(|id| ident_key(id) == expected))
}

fn safe_length(call: &Function, columns: &[SchemaColumn]) -> bool {
    let FunctionArguments::List(args) = &call.args else {
        return false;
    };
    let [FunctionArg::Unnamed(FunctionArgExpr::Expr(arg))] = args.args.as_slice() else {
        return false;
    };
    if !catalog_name(&call.name, "length")
        || !matches!(call.parameters, FunctionArguments::None)
        || !args.clauses.is_empty()
        || args.duplicate_treatment.is_some()
        || call.filter.is_some()
        || call.over.is_some()
        || !call.within_group.is_empty()
    {
        return false;
    }
    // Accept an identity cast only. A cast to text from another type may
    // execute a user routine before the built-in receives its argument.
    let source = match arg {
        Expr::Cast {
            expr,
            data_type: DataType::Custom(name, modifiers),
            ..
        } if modifiers.is_empty() && catalog_name(name, "text") => expr.as_ref(),
        other => other,
    };
    let Expr::Identifier(id) = source else {
        return false;
    };
    let name = ident_key(id);
    columns.iter().any(|column| {
        column.name == name
            && matches!(column.data_type.as_str(), "text" | "pg_catalog.text")
            && column.domain_type.is_none()
            && column.enum_type.is_none()
            && column.type_uncertainty.is_none()
            && column.generated.is_none()
    })
}
