use super::reconcile::SearchPathOpKind;
use crate::erased_visit_fn::visit_expressions;
use crate::idents::{ident_key, relation_part_key};
use crate::schema_state::extract::search_path::{
    bool_arg, extract_set_config_search_path, is_provably_unevaluated_select,
};
use crate::types::SqlCreationNamespace;
use crate::SqlSchemaEventKind;
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectNamePart, SetExpr, Statement,
    Value,
};
use std::ops::ControlFlow;

pub(super) fn extract_ops(statement: &Statement) -> Vec<SearchPathOpKind> {
    if let Statement::Explain {
        analyze,
        query_plan,
        estimate,
        format,
        options,
        statement: inner,
        ..
    } = statement
    {
        return match crate::source::explain_execution(
            *analyze,
            *query_plan,
            *estimate,
            *format,
            options.as_deref(),
        ) {
            crate::source::PostgresSqlExecution::ExecutesForAnalysis => extract_ops(inner),
            crate::source::PostgresSqlExecution::NonExecuting => Vec::new(),
            crate::source::PostgresSqlExecution::Unknown => extract_ops(inner)
                .into_iter()
                .map(|op| match op {
                    SearchPathOpKind::Assign { local, .. } => SearchPathOpKind::Assign {
                        schema: SqlCreationNamespace::Unresolved,
                        local,
                    },
                    other => other,
                })
                .collect(),
        };
    }
    if let Statement::Query(query) = statement {
        if let Some(event) = extract_set_config_search_path(query) {
            return match event {
                SqlSchemaEventKind::SearchPath {
                    schemas,
                    default,
                    local,
                } => vec![SearchPathOpKind::Assign {
                    schema: from_event(schemas, default),
                    local,
                }],
                SqlSchemaEventKind::UnknownSearchPath { local } => vec![SearchPathOpKind::Assign {
                    schema: SqlCreationNamespace::Unresolved,
                    local: local.unwrap_or(false),
                }],
                _ => Vec::new(),
            };
        }
        if matches!(
            query.body.as_ref(),
            SetExpr::Select(select) if is_provably_unevaluated_select(select)
        ) {
            return query
                .with
                .as_ref()
                .map_or_else(Vec::new, visit_set_config_exprs);
        }
    }
    extract_nested_set_config(statement)
}

fn from_event(schemas: Vec<String>, default: bool) -> SqlCreationNamespace {
    if default {
        return SqlCreationNamespace::Ambient;
    }
    if schemas.is_empty() || schemas.iter().any(|s| s.is_empty() || s.contains('$')) {
        return SqlCreationNamespace::Unresolved;
    }
    if schemas.len() == 1 {
        SqlCreationNamespace::Single(relation_part_key(&schemas[0]))
    } else {
        SqlCreationNamespace::Ordered(schemas.iter().map(|s| relation_part_key(s)).collect())
    }
}

fn extract_nested_set_config(statement: &Statement) -> Vec<SearchPathOpKind> {
    if matches!(
        statement,
        Statement::CreateView(_)
            | Statement::Prepare { .. }
            | Statement::CreateFunction(_)
            | Statement::CreateProcedure { .. }
    ) {
        return Vec::new();
    }
    if let Statement::CreateTable(table) = statement {
        return table
            .query
            .as_deref()
            .map_or_else(Vec::new, visit_set_config_exprs);
    }
    visit_set_config_exprs(statement)
}

fn visit_set_config_exprs(node: &impl sqlparser::ast::Visit) -> Vec<SearchPathOpKind> {
    let mut session_unknown = false;
    let mut local_unknown = false;
    let _: ControlFlow<()> = visit_expressions(node, |expr| {
        let Expr::Function(func) = expr else {
            return ControlFlow::Continue(());
        };
        let parts: Vec<_> = func
            .name
            .0
            .iter()
            .filter_map(|part| match part {
                ObjectNamePart::Identifier(ident) => Some(ident_key(ident)),
                _ => None,
            })
            .collect();
        let is_set_config = match parts.as_slice() {
            [name] => name == "set_config",
            [schema, name] => schema == "pg_catalog" && name == "set_config",
            _ => false,
        };
        if !is_set_config {
            return ControlFlow::Continue(());
        }
        let FunctionArguments::List(list) = &func.args else {
            return ControlFlow::Continue(());
        };
        if list
            .args
            .first()
            .and_then(string_arg)
            .is_some_and(|setting| !setting.eq_ignore_ascii_case("search_path"))
        {
            return ControlFlow::Continue(());
        }
        if list.args.get(2).and_then(bool_arg) == Some(true) {
            local_unknown = true;
        } else {
            session_unknown = true;
        }
        ControlFlow::Continue(())
    });
    let mut ops = Vec::new();
    if session_unknown {
        ops.push(SearchPathOpKind::Assign {
            schema: SqlCreationNamespace::Unresolved,
            local: false,
        });
    }
    if local_unknown {
        ops.push(SearchPathOpKind::Assign {
            schema: SqlCreationNamespace::Unresolved,
            local: true,
        });
    }
    ops
}

fn string_arg(arg: &FunctionArg) -> Option<String> {
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
        return None;
    };
    match crate::idents::unwrap_expr(expr) {
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(s)
            | Value::EscapedStringLiteral(s)
            | Value::DollarQuotedString(sqlparser::ast::DollarQuotedString { value: s, .. }) => {
                Some(s.clone())
            }
            _ => None,
        },
        _ => None,
    }
}
