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
        // Every schema and privilege statement. `ALTER SESSION` only sets the session.
        Statement::AlterCollation { .. }
        | Statement::AlterConnector { .. }
        | Statement::AlterDefaultPrivileges { .. }
        | Statement::AlterFunction { .. }
        | Statement::AlterIndex { .. }
        | Statement::AlterOperator { .. }
        | Statement::AlterOperatorClass { .. }
        | Statement::AlterOperatorFamily { .. }
        | Statement::AlterPolicy { .. }
        | Statement::AlterRole { .. }
        | Statement::AlterSchema { .. }
        | Statement::AlterTable { .. }
        | Statement::AlterTextSearch { .. }
        | Statement::AlterTrigger { .. }
        | Statement::AlterType { .. }
        | Statement::AlterUser { .. }
        | Statement::AlterView { .. }
        | Statement::Comment { .. }
        | Statement::CreateAggregate { .. }
        | Statement::CreateCollation { .. }
        | Statement::CreateConnector { .. }
        | Statement::CreateDatabase { .. }
        | Statement::CreateDomain { .. }
        | Statement::CreateExtension { .. }
        | Statement::CreateFileFormat { .. }
        | Statement::CreateForeignDataWrapper { .. }
        | Statement::CreateForeignTable { .. }
        | Statement::CreateFunction { .. }
        | Statement::CreateIndex { .. }
        | Statement::CreateMacro { .. }
        | Statement::CreateOperator { .. }
        | Statement::CreateOperatorClass { .. }
        | Statement::CreateOperatorFamily { .. }
        | Statement::CreatePolicy { .. }
        | Statement::CreateProcedure { .. }
        | Statement::CreateRole { .. }
        | Statement::CreateRule { .. }
        | Statement::CreateSchema { .. }
        | Statement::CreateSecret { .. }
        | Statement::CreateSequence { .. }
        | Statement::CreateServer { .. }
        | Statement::CreateStage { .. }
        | Statement::CreateTable { .. }
        | Statement::CreateTextSearch { .. }
        | Statement::CreateTrigger { .. }
        | Statement::CreateType { .. }
        | Statement::CreateUser { .. }
        | Statement::CreateUserMapping { .. }
        | Statement::CreateView { .. }
        | Statement::CreateVirtualTable { .. }
        | Statement::CreateWarehouse { .. }
        | Statement::Deny { .. }
        | Statement::Drop { .. }
        | Statement::DropConnector { .. }
        | Statement::DropDomain { .. }
        | Statement::DropExtension { .. }
        | Statement::DropFunction { .. }
        | Statement::DropOperator { .. }
        | Statement::DropOperatorClass { .. }
        | Statement::DropOperatorFamily { .. }
        | Statement::DropPolicy { .. }
        | Statement::DropProcedure { .. }
        | Statement::DropRule { .. }
        | Statement::DropSecret { .. }
        | Statement::DropTrigger { .. }
        | Statement::Grant { .. }
        | Statement::GrantRole { .. }
        | Statement::RenameTable { .. }
        | Statement::Revoke { .. }
        | Statement::RevokeRole { .. }
        | Statement::Truncate { .. } => SqlAccess::Write,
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
