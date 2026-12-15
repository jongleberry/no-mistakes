use crate::idents::{ident_key, unwrap_expr};
use crate::schema_state::{SchemaColumn, SchemaState, SqlQualifiedName, SqlSchemaConstraintDef};
use sqlparser::ast::{
    DataType, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName,
};
use std::ops::ControlFlow;

pub(super) fn executes(
    state: &SchemaState,
    table: &SqlQualifiedName,
    constraint: &SqlSchemaConstraintDef,
    catalog_first: bool,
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
        .filter(|relation| catalog_first && relation.coverage.columns.is_proven())
        .map_or(&[][..], |relation| relation.columns.as_slice());
    check_calls_routine(expression, columns, false)
}

pub(in crate::schema_state::replay) fn check_calls_routine(
    expr: &Expr,
    columns: &[SchemaColumn],
    deferred: bool,
) -> bool {
    // Prove the complete comparison. Even a sibling domain cast can execute
    // routines that are absent from the CHECK expression itself.
    if !columns.is_empty() && safe_comparison(expr, columns) {
        return false;
    }
    crate::erased_visit_fn::visit_expressions(expr, |node| match node {
        Expr::Function(_) => ControlFlow::Break(()),
        // A stored operator or cast can invoke a routine without a function node.
        Expr::Cast { .. } | Expr::BinaryOp { .. } | Expr::UnaryOp { .. } if deferred => {
            ControlFlow::Break(())
        }
        _ if crate::routine_syntax::overloadable_builtin_form(node) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    })
    .is_break()
}

fn safe_comparison(expr: &Expr, columns: &[SchemaColumn]) -> bool {
    use sqlparser::ast::{BinaryOperator as Op, Value};
    let Expr::BinaryOp { left, op, right } = unwrap_expr(expr) else {
        return false;
    };
    if !matches!(
        op,
        Op::Gt | Op::GtEq | Op::Lt | Op::LtEq | Op::Eq | Op::NotEq
    ) {
        return false;
    }
    let (operand, bound) = match (unwrap_expr(left), unwrap_expr(right)) {
        (operand, Expr::Value(bound)) | (Expr::Value(bound), operand) => (operand, bound),
        _ => return false,
    };
    if !matches!(&bound.value, Value::Number(number, _) if number.parse::<i32>().is_ok()) {
        return false;
    }
    match operand {
        Expr::Function(call) => safe_length(call, columns),
        Expr::Identifier(id) => {
            let name = ident_key(id);
            columns.iter().any(|column| {
                column.name == name
                    && column.catalog_builtin
                    && matches!(
                        column.data_type.as_str(),
                        "integer" | "int" | "int4" | "pg_catalog.int4"
                    )
                    && column.type_uncertainty.is_none()
                    && column.generated.is_none()
                    && column.domain_type.is_none()
                    && column.enum_type.is_none()
            })
        }
        _ => false,
    }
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
    let source = match unwrap_expr(arg) {
        Expr::Cast {
            expr,
            data_type: DataType::Custom(name, modifiers),
            ..
        } if modifiers.is_empty() && catalog_name(name, "text") => unwrap_expr(expr),
        other => other,
    };
    let Expr::Identifier(id) = source else {
        return false;
    };
    let name = ident_key(id);
    columns.iter().any(|column| {
        column.name == name
            && column.catalog_text
            && column.domain_type.is_none()
            && column.enum_type.is_none()
            && column.type_uncertainty.is_none()
            && column.generated.is_none()
    })
}
