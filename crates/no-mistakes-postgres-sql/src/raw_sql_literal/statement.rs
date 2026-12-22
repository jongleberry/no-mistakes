use super::select::is_valid_postgres_query;
use super::settings::{is_valid_postgres_reset, is_valid_postgres_show};
use super::StatementSlice;
use sqlparser::ast::{FunctionArguments, Set, Statement as S};

/// Explicitly allows only PostgreSQL `Statement` variants (no `_ =>` catch-all),
/// so a `sqlparser` upgrade adding a new variant fails to compile instead of
/// silently reporting prose as SQL.
pub(super) fn is_valid_postgres_statement(statement: &S, slice: &StatementSlice<'_>) -> bool {
    match statement {
        S::Query(query) => is_valid_postgres_query(query, slice),
        S::ShowVariable { variable } => is_valid_postgres_show(variable, slice),
        S::Reset(reset) => is_valid_postgres_reset(reset, slice),
        S::Call(function) => !matches!(function.args, FunctionArguments::None),
        S::Set(set) => !matches!(set, Set::ParenthesizedAssignments { .. }),
        S::Explain { statement, .. } => is_valid_postgres_statement(statement, slice),

        // PostgreSQL commands that admit a bare `<keyword> <ident>` two-word form
        // which can collide with ordinary UI prose (e.g. "Close dialog", "Truncate users").
        S::Truncate(_)
        | S::Close { .. }
        | S::ReleaseSavepoint { .. }
        | S::Lock(_)
        | S::LISTEN { .. }
        | S::UNLISTEN { .. }
        | S::NOTIFY { .. }
        | S::Execute { .. }
        | S::Discard { .. }
        | S::Analyze(_)
        | S::Vacuum(_)
        | S::Deallocate { .. }
        | S::Savepoint { .. } => slice.bare_two_word_has_sql_signal(),

        // Unambiguous PostgreSQL SQL statements.
        S::Insert(_)
        | S::Update(_)
        | S::Delete(_)
        | S::Merge(_)
        | S::Copy { .. }
        | S::CreateView(_)
        | S::CreateTable(_)
        | S::CreateIndex(_)
        | S::CreateRole(_)
        | S::CreateServer(_)
        | S::CreateForeignTable(_)
        | S::CreateForeignDataWrapper(_)
        | S::CreateUserMapping(_)
        | S::CreatePolicy(_)
        | S::CreateRule(_)
        | S::CreateOperator(_)
        | S::CreateOperatorFamily(_)
        | S::CreateOperatorClass(_)
        | S::CreateTextSearch(_)
        | S::CreateAggregate(_)
        | S::CreateExtension(_)
        | S::CreateCollation(_)
        | S::CreateSchema { .. }
        | S::CreateDatabase { .. }
        | S::CreateFunction(_)
        | S::CreateTrigger(_)
        | S::CreateProcedure { .. }
        | S::CreateSequence { .. }
        | S::CreateDomain(_)
        | S::CreateType { .. }
        | S::CreateUser(_)
        | S::AlterTable(_)
        | S::AlterSchema(_)
        | S::AlterIndex { .. }
        | S::AlterView(_)
        | S::AlterFunction(_)
        | S::AlterType(_)
        | S::AlterCollation(_)
        | S::AlterOperator(_)
        | S::AlterOperatorFamily(_)
        | S::AlterOperatorClass(_)
        | S::AlterTextSearch(_)
        | S::AlterRole { .. }
        | S::AlterPolicy(_)
        | S::AlterTrigger(_)
        | S::AlterDefaultPrivileges(_)
        | S::AlterUser(_)
        | S::Drop { .. }
        | S::DropFunction(_)
        | S::DropDomain(_)
        | S::DropProcedure { .. }
        | S::DropPolicy(_)
        | S::DropRule(_)
        | S::DropExtension(_)
        | S::DropOperator(_)
        | S::DropOperatorFamily(_)
        | S::DropOperatorClass(_)
        | S::DropTrigger(_)
        | S::Declare { .. }
        | S::Fetch { .. }
        | S::StartTransaction { .. }
        | S::Comment { .. }
        | S::Commit { .. }
        | S::Rollback { .. }
        | S::Grant(_)
        | S::GrantRole(_)
        | S::Revoke(_)
        | S::RevokeRole(_)
        | S::Prepare { .. }
        | S::RefreshMaterializedView(_) => true,

        // Non-PostgreSQL or procedural-only `sqlparser` variants.
        S::Msck(_)
        | S::Install { .. }
        | S::Load { .. }
        | S::Directory { .. }
        | S::Case(_)
        | S::If(_)
        | S::While(_)
        | S::Raise(_)
        | S::CopyIntoSnowflake { .. }
        | S::Open(_)
        | S::CreateVirtualTable { .. }
        | S::CreateSecret { .. }
        | S::CreateConnector(_)
        | S::AlterConnector { .. }
        | S::AlterSession { .. }
        | S::AttachDatabase { .. }
        | S::AttachDuckDBDatabase { .. }
        | S::DetachDuckDBDatabase { .. }
        | S::DropSecret { .. }
        | S::DropConnector { .. }
        | S::Flush { .. }
        | S::ShowFunctions { .. }
        | S::ShowStatus { .. }
        | S::ShowVariables { .. }
        | S::ShowCreate { .. }
        | S::ShowColumns { .. }
        | S::ShowCatalogs { .. }
        | S::ShowDatabases { .. }
        | S::ShowProcessList { .. }
        | S::ShowSchemas { .. }
        | S::ShowCharset(_)
        | S::ShowObjects(_)
        | S::ShowTables { .. }
        | S::ShowViews { .. }
        | S::ShowCollation { .. }
        | S::Use(_)
        | S::CreateMacro { .. }
        | S::CreateStage { .. }
        | S::CreateFileFormat { .. }
        | S::CreateWarehouse(_)
        | S::Assert { .. }
        | S::Deny(_)
        | S::Kill { .. }
        | S::ExplainTable { .. }
        | S::Cache { .. }
        | S::UNCache { .. }
        | S::Pragma { .. }
        | S::LockTables { .. }
        | S::UnlockTables
        | S::Unload { .. }
        | S::OptimizeTable { .. }
        | S::LoadData { .. }
        | S::RenameTable(_)
        | S::List(_)
        | S::Put { .. }
        | S::Remove(_)
        | S::RaisError { .. }
        | S::Throw(_)
        | S::Print(_)
        | S::WaitFor(_)
        | S::Return(_)
        | S::ExportData(_) => false,
    }
}
