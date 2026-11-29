use super::SqlCatalogUsage;
use crate::idents::{ident_key, object_name_identity, unwrap_expr};
use sqlparser::ast::{
    ArrayElemTypeDef, CreateFunction, CreateFunctionBody, DataType, Expr, FunctionArg,
    FunctionArgExpr, JoinConstraint, JoinOperator, TableFactor, TableWithJoins, Value, Visit,
};
use std::collections::BTreeSet;

pub(super) fn type_reference(kind: &DataType) -> Option<String> {
    match kind {
        DataType::Custom(name, _) => Some(object_name_identity(name)),
        DataType::Array(
            ArrayElemTypeDef::AngleBracket(element)
            | ArrayElemTypeDef::SquareBracket(element, _)
            | ArrayElemTypeDef::Parenthesis(element)
            | ArrayElemTypeDef::ParenthesisNotNull(element)
            | ArrayElemTypeDef::Qualified(element, _),
        ) => type_reference(element),
        _ => None,
    }
}

pub(super) fn join_reads(
    table: &TableWithJoins,
    columns: &mut BTreeSet<String>,
    whole_row: &mut bool,
) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = &table.relation
    {
        join_reads(table_with_joins, columns, whole_row);
    }
    for join in &table.joins {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = &join.relation
        {
            join_reads(table_with_joins, columns, whole_row);
        }
        use JoinOperator::*;
        let constraint = match &join.join_operator {
            Join(value)
            | Inner(value)
            | Left(value)
            | LeftOuter(value)
            | Right(value)
            | RightOuter(value)
            | FullOuter(value)
            | Semi(value)
            | LeftSemi(value)
            | RightSemi(value)
            | Anti(value)
            | LeftAnti(value)
            | RightAnti(value)
            | CrossJoin(value)
            | StraightJoin(value)
            | AsOf {
                constraint: value, ..
            } => value,
            _ => continue,
        };
        *whole_row |= matches!(constraint, JoinConstraint::Natural);
        if let JoinConstraint::Using(names) | JoinConstraint::UsingAlias(names, _) = constraint {
            columns.extend(
                names
                    .iter()
                    .filter_map(|name| name.0.last()?.as_ident())
                    .map(ident_key),
            );
        }
    }
}

pub(super) fn has_qualified_star(args: &[FunctionArg]) -> bool {
    args.iter().any(|argument| {
        let value = match argument {
            FunctionArg::Named { arg, .. }
            | FunctionArg::ExprNamed { arg, .. }
            | FunctionArg::Unnamed(arg) => arg,
        };
        matches!(value, FunctionArgExpr::QualifiedWildcard(_))
    })
}

pub(super) fn routine(function: &CreateFunction) -> Option<SqlCatalogUsage> {
    let mut usage = SqlCatalogUsage::default();
    let Some(body) = &function.function_body else {
        return Some(usage);
    };
    let language = function.language.as_ref().map(ident_key);
    if !matches!(language.as_deref(), None | Some("sql" | "plpgsql")) {
        return Some(usage);
    }
    if let CreateFunctionBody::AsBeforeOptions {
        body,
        link_symbol: None,
    }
    | CreateFunctionBody::AsAfterOptions(body) = body
    {
        if let Expr::Value(value) = unwrap_expr(body) {
            let raw = match &value.value {
                Value::SingleQuotedString(body) | Value::EscapedStringLiteral(body) => body,
                Value::DollarQuotedString(body) => &body.value,
                _ => return None,
            };
            return SqlCatalogUsage::body_reads(raw, language.as_deref() == Some("plpgsql"));
        }
    }
    let _ = body.visit(&mut usage);
    Some(usage.finish())
}
