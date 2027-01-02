//! A representative row suffices only when the number of rows cannot
//! affect the expressions that put keys in a JSON column.
use sqlparser::ast::{
    Expr, OnConflictAction, OnInsert, SelectItem, SetExpr, Statement, TableFactor, Value,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

pub(super) fn simple(sql: &str) -> bool {
    let Ok(statements) = Parser::parse_sql(&PostgreSqlDialect {}, sql) else {
        return false;
    };
    let [Statement::Insert(insert)] = statements.as_slice() else {
        return false;
    };
    if let Some(on) = &insert.on {
        if !matches!(on, OnInsert::OnConflict(conflict) if matches!(conflict.action, OnConflictAction::DoNothing))
        {
            return false;
        }
    }
    let Some(source) = &insert.source else {
        return false;
    };
    if source.with.is_some() || !insert.assignments.is_empty() {
        return false;
    }
    match source.body.as_ref() {
        SetExpr::Values(_) => rows(&source.body),
        SetExpr::Select(select) => {
            let [from] = select.from.as_slice() else {
                return false;
            };
            // Every projected column must come from the checked VALUES row.
            from.joins.is_empty()
                && select.lateral_views.is_empty()
                && matches!(&from.relation, TableFactor::Derived {subquery, ..} if subquery.with.is_none() && rows(&subquery.body))
                && select.projection.iter().all(|item| match item {
                    SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
                        scalar(expr)
                    }
                    _ => false,
                })
        }
        _ => false,
    }
}

fn rows(body: &SetExpr) -> bool {
    matches!(body, SetExpr::Values(values) if matches!(values.rows.as_slice(), [row] if row.iter().all(scalar)))
}

fn scalar(expr: &Expr) -> bool {
    match expr {
        Expr::Identifier(_) | Expr::CompoundIdentifier(_) => true,
        Expr::Cast { expr, .. } | Expr::Nested(expr) => scalar(expr),
        Expr::Value(value) => match &value.value {
            Value::Placeholder(_) | Value::Null => true,
            Value::SingleQuotedString(text) => {
                text == "{}" || text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            }
            _ => false,
        },
        Expr::Case {
            conditions,
            else_result,
            ..
        } => {
            conditions.iter().all(|arm| scalar(&arm.result))
                && else_result.as_deref().is_none_or(scalar)
        }
        _ => false,
    }
}
