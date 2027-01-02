mod possible;

pub(super) use self::possible::possible_default_isolation;
use self::possible::{isolation_setting, IsolationSetting};
use super::{prepared::PreparedStatements, settings::named_level, SqlIsolation};
use crate::idents::{function_arg_expr, unwrap_expr};
use crate::source::{explain_execution, PostgresSqlExecution};
use sqlparser::ast::{
    AlterColumnOperation, AlterTableOperation, ColumnOption, CopySource, Distinct, Expr, Function,
    FunctionArg, GroupByExpr, Query, SelectItem, Statement, Value,
};
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn statement_default_isolation(
    statement: &Statement,
    prepared: &PreparedStatements,
    tokens: &[TokenWithSpan],
) -> Option<SqlIsolation> {
    match statement {
        Statement::Explain {
            analyze,
            query_plan,
            estimate,
            format,
            options,
            statement,
            ..
        } => match explain_execution(
            *analyze,
            *query_plan,
            *estimate,
            *format,
            options.as_deref(),
        ) {
            PostgresSqlExecution::ExecutesForAnalysis => {
                explained_isolation(statement, prepared, tokens)
            }
            PostgresSqlExecution::Unknown => {
                explained_isolation(statement, prepared, tokens).map(|_| SqlIsolation::Unknown)
            }
            PostgresSqlExecution::NonExecuting => {
                if let Statement::Execute { parameters, .. } = statement.as_ref() {
                    possible_default_isolation(parameters)
                } else {
                    None
                }
            }
        },
        Statement::Query(query)
        | Statement::Copy {
            source: CopySource::Query(query),
            ..
        } => default_isolation(query),
        Statement::CreateTable(table) if table.with_data.is_none_or(|clause| clause.data) => {
            creation_default_isolation(table.query.as_deref()?, table.if_not_exists)
        }
        Statement::Update(update) if super::settings_table::may_change_default(update) => {
            Some(SqlIsolation::Unknown)
        }
        Statement::AlterTable(table) => table.operations.iter().find_map(alter_default_isolation),
        Statement::Execute {
            name,
            parameters,
            immediate,
            ..
        } => prepared.execute_isolation(name.as_ref(), *immediate, parameters),
        Statement::Call(function) => possible_default_isolation(&function.args),
        Statement::Insert(_)
        | Statement::Update(_)
        | Statement::Delete(_)
        | Statement::Merge(_) => possible_default_isolation(statement),
        _ => None,
    }
}

fn explained_isolation(
    statement: &Statement,
    prepared: &PreparedStatements,
    tokens: &[TokenWithSpan],
) -> Option<SqlIsolation> {
    match statement {
        // EXPLAIN runs the query directly, outside materialized-view refresh.
        Statement::CreateView(view)
            if view.materialized && !crate::parse::materialized_view_without_data(view, tokens) =>
        {
            creation_default_isolation(&view.query, view.if_not_exists)
        }
        inner => statement_default_isolation(inner, prepared, tokens),
    }
}

fn creation_default_isolation(query: &Query, if_not_exists: bool) -> Option<SqlIsolation> {
    if if_not_exists {
        possible_default_isolation(query)
    } else {
        default_isolation(query)
    }
}

fn alter_default_isolation(operation: &AlterTableOperation) -> Option<SqlIsolation> {
    match operation {
        AlterTableOperation::AddColumn { column_def, .. } => {
            column_def.options.iter().find_map(|definition| {
                if let ColumnOption::Default(default) = &definition.option {
                    possible_default_isolation(default)
                } else {
                    None
                }
            })
        }
        AlterTableOperation::AlterColumn {
            op:
                AlterColumnOperation::SetDataType {
                    using: Some(expr), ..
                },
            ..
        } => possible_default_isolation(expr),
        _ => None,
    }
}

fn default_isolation(query: &Query) -> Option<SqlIsolation> {
    if let Some(function) = unconditional_call(query) {
        if let Some(setting) = isolation_setting(function) {
            return Some(match setting {
                IsolationSetting::Default(arguments) => {
                    literal_level(arguments).unwrap_or_default()
                }
                IsolationSetting::Unknown => SqlIsolation::Unknown,
            });
        }
    }
    possible_default_isolation(query)
}

fn unconditional_call(query: &Query) -> Option<&Function> {
    let select = query.body.as_select()?;
    let ungrouped = matches!(&select.group_by, GroupByExpr::Expressions(keys, modifiers)
        if keys.is_empty() && modifiers.is_empty());
    if !ungrouped
        || matches!(select.distinct, Some(Distinct::On(_)))
        || !select.from.is_empty()
        || select.selection.is_some()
        || select.prewhere.is_some()
        || select.having.is_some()
        || query.order_by.is_some()
        || query.limit_clause.is_some()
        || query.fetch.is_some()
        || query.with.is_some()
    {
        return None;
    }
    let [SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }] =
        select.projection.as_slice()
    else {
        return None;
    };
    match unwrap_expr(expr) {
        Expr::Function(function) => Some(function),
        _ => None,
    }
}

fn literal_level(arguments: &[FunctionArg]) -> Option<SqlIsolation> {
    let [value, local] = arguments else {
        return None;
    };
    let Expr::Value(value) = unwrap_expr(function_arg_expr(value)?) else {
        return None;
    };
    let Expr::Value(local) = unwrap_expr(function_arg_expr(local)?) else {
        return None;
    };
    match (&value.value, &local.value) {
        (Value::SingleQuotedString(level), Value::Boolean(false)) => Some(named_level(level)),
        _ => None,
    }
}
