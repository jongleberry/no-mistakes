//! Classification of a parsed statement.
use super::{direct_write_kind, is_placeholder, SqlAccess};
use crate::source::{explain_execution, PostgresSqlExecution};
use sqlparser::ast::{CopySource, CopyTarget, Query, SetExpr, Statement};

pub(super) fn statement(statement: &Statement) -> SqlAccess {
    if direct_write_kind(statement).is_some() {
        return SqlAccess::Write;
    }
    match statement {
        Statement::Query(value) => query(value),
        Statement::Explain {
            analyze,
            query_plan,
            estimate,
            format,
            options,
            statement: explained,
            ..
        } => {
            let execution = explain_execution(
                *analyze,
                *query_plan,
                *estimate,
                *format,
                options.as_deref(),
            );
            match (execution, self::statement(explained)) {
                (PostgresSqlExecution::NonExecuting, _) => SqlAccess::Read,
                (PostgresSqlExecution::ExecutesForAnalysis, access) => access,
                (_, SqlAccess::Read) => SqlAccess::Read,
                _ => SqlAccess::Unknown,
            }
        }
        Statement::Copy {
            source, to, target, ..
        } => {
            if !to {
                return SqlAccess::Write;
            }
            let rows = match source {
                CopySource::Table { .. } => SqlAccess::Read,
                CopySource::Query(value) => query(value),
            };
            match target {
                CopyTarget::Stdout => rows,
                _ => rows.unresolved(),
            }
        }
        Statement::AlterIndex { .. }
        | Statement::AlterPolicy { .. }
        | Statement::AlterRole { .. }
        | Statement::AlterSchema(_)
        | Statement::AlterTable(_)
        | Statement::AlterType(_)
        | Statement::AlterView { .. }
        | Statement::Comment { .. }
        | Statement::CreateDomain(_)
        | Statement::CreateExtension(_)
        | Statement::CreateFunction(_)
        | Statement::CreateIndex(_)
        | Statement::CreatePolicy(_)
        | Statement::CreateProcedure { .. }
        | Statement::CreateRole(_)
        | Statement::CreateSchema { .. }
        | Statement::CreateSequence { .. }
        | Statement::CreateTable(_)
        | Statement::CreateTrigger(_)
        | Statement::CreateType { .. }
        | Statement::CreateView(_)
        | Statement::Drop { .. }
        | Statement::DropDomain(_)
        | Statement::DropExtension(_)
        | Statement::DropFunction(_)
        | Statement::DropPolicy(_)
        | Statement::DropProcedure { .. }
        | Statement::DropTrigger(_)
        | Statement::Grant(_)
        | Statement::Revoke(_)
        | Statement::Truncate(_) => SqlAccess::Write,
        _ => SqlAccess::Unknown,
    }
}

fn query(query: &Query) -> SqlAccess {
    let body = set_expr(&query.body);
    let Some(with) = &query.with else {
        return body;
    };
    let ctes = with.cte_tables.iter().map(|cte| {
        let access = self::query(&cte.query);
        // A placeholder for a name may stand for more of the CTE list.
        if is_placeholder(&cte.alias.name.value) {
            access.unresolved()
        } else {
            access
        }
    });
    SqlAccess::all(ctes.chain([body]))
}

fn set_expr(expr: &SetExpr) -> SqlAccess {
    match expr {
        SetExpr::Select(select) if select.into.is_some() => SqlAccess::Write,
        SetExpr::Select(_) | SetExpr::Values(_) | SetExpr::Table(_) => SqlAccess::Read,
        SetExpr::Query(value) => query(value),
        SetExpr::SetOperation { left, right, .. } => {
            SqlAccess::all([set_expr(left), set_expr(right)])
        }
        SetExpr::Insert(_) | SetExpr::Update(_) | SetExpr::Delete(_) | SetExpr::Merge(_) => {
            SqlAccess::Write
        }
    }
}
