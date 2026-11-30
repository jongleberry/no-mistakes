mod possible;

use self::possible::possible_default_isolation;
use super::{settings::named_level, SqlIsolation};
use crate::idents::{function_arg_expr, unwrap_expr};
use crate::source::{explain_execution, PostgresSqlExecution};
use sqlparser::ast::{
    AlterColumnOperation, AlterTableOperation, ColumnOption, CopySource, Distinct, Expr, Function,
    FunctionArg, FunctionArguments, GroupByExpr, ObjectName, ObjectNamePart, Query, SelectItem,
    Statement, Value,
};

pub(super) fn statement_default_isolation(statement: &Statement) -> Option<SqlIsolation> {
    match statement {
        Statement::Explain {
            analyze,
            query_plan,
            estimate,
            format,
            options,
            statement,
            ..
        } if matches!(statement.as_ref(), Statement::Execute { .. })
            || explain_execution(
                *analyze,
                *query_plan,
                *estimate,
                *format,
                options.as_deref(),
            ) == PostgresSqlExecution::ExecutesForAnalysis =>
        {
            statement_default_isolation(statement)
        }
        Statement::Query(query)
        | Statement::Copy {
            source: CopySource::Query(query),
            ..
        } => default_isolation(query),
        Statement::CreateTable(table) if table.with_data.is_none_or(|clause| clause.data) => {
            let query = table.query.as_deref()?;
            if table.if_not_exists {
                possible_default_isolation(query)
            } else {
                default_isolation(query)
            }
        }
        Statement::Update(update) if super::settings_table::may_change_default(update) => {
            Some(SqlIsolation::Unknown)
        }
        Statement::AlterTable(table) => table.operations.iter().find_map(alter_default_isolation),
        Statement::Execute { parameters, .. } => possible_default_isolation(parameters),
        Statement::Call(function) => possible_default_isolation(&function.args),
        Statement::Insert(_)
        | Statement::Update(_)
        | Statement::Delete(_)
        | Statement::Merge(_) => possible_default_isolation(statement),
        _ => None,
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

enum IsolationSetting<'a> {
    Default(&'a [FunctionArg]),
    Unknown,
}

fn isolation_setting(function: &Function) -> Option<IsolationSetting<'_>> {
    let FunctionArguments::List(list) = &function.args else {
        return None;
    };
    classify_call(&function.name, &list.args)
}

fn classify_call<'a>(name: &ObjectName, args: &'a [FunctionArg]) -> Option<IsolationSetting<'a>> {
    let qualified = match name.0.as_slice() {
        [schema, name] if identifies(schema, "pg_catalog") && identifies(name, "set_config") => {
            true
        }
        [_, schema, name] if identifies(schema, "pg_catalog") && identifies(name, "set_config") => {
            false
        }
        [name] if identifies(name, "set_config") => false,
        _ => return None,
    };
    let (name, arguments) = args.split_first()?;
    if let Some(Expr::Value(name)) = function_arg_expr(name).map(unwrap_expr) {
        if let Value::SingleQuotedString(name) = &name.value {
            if !name.eq_ignore_ascii_case("default_transaction_isolation") {
                return None;
            }
            return Some(if qualified {
                IsolationSetting::Default(arguments)
            } else {
                IsolationSetting::Unknown
            });
        }
    }
    Some(IsolationSetting::Unknown)
}

fn identifies(part: &ObjectNamePart, expected: &str) -> bool {
    part.as_ident().is_some_and(|name| {
        if name.quote_style.is_some() {
            name.value == expected
        } else {
            name.value.eq_ignore_ascii_case(expected)
        }
    })
}
