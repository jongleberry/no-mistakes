use sqlparser::ast::Statement;

pub(super) fn is_non_reading_statement(statement: &Statement) -> bool {
    use Statement as S;
    matches!(
        statement,
        S::Set(_)
            | S::Reset(_)
            | S::ShowVariable { .. }
            | S::Commit { .. }
            | S::Rollback { .. }
            | S::Savepoint { .. }
            | S::ReleaseSavepoint { .. }
            | S::Discard { .. }
            | S::Deallocate { .. }
            | S::Close { .. }
            | S::LISTEN { .. }
            | S::UNLISTEN { .. }
            | S::NOTIFY { .. }
            | S::Lock(_)
            | S::Truncate(_)
            | S::Comment { .. }
            | S::Grant { .. }
            | S::Revoke { .. }
            | S::Vacuum(_)
            | S::Analyze(_)
            | S::Copy { to: false, .. }
            | S::CreateIndex(_)
            | S::CreateSchema { .. }
            | S::CreateDatabase { .. }
            | S::CreateSequence { .. }
            | S::CreateType { .. }
            | S::CreateDomain(_)
            | S::CreateExtension(_)
            | S::CreateRole { .. }
            | S::CreatePolicy { .. }
            | S::CreateTrigger(_)
            | S::CreateFunction(_)
            | S::CreateProcedure { .. }
            | S::AlterTable(_)
            | S::AlterIndex { .. }
            | S::AlterView { .. }
            | S::AlterRole { .. }
            | S::AlterSchema(_)
            | S::AlterType(_)
            | S::AlterPolicy { .. }
            | S::AlterFunction { .. }
            | S::AlterTrigger { .. }
            | S::Drop { .. }
            | S::DropFunction(_)
            | S::DropProcedure { .. }
            | S::DropTrigger(_)
            | S::DropExtension(_)
            | S::DropDomain(_)
            | S::DropPolicy { .. }
    ) || matches!(statement, S::StartTransaction { statements, .. } if statements.is_empty())
        || matches!(statement, S::CreateTable(create) if create.query.is_none())
}
